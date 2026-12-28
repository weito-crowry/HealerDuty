extends SceneTree

const FIXED_DELTA := 1.0 / 60.0
const MAX_WATCHDOG_FRAMES := 1800
const MAX_NAV_WAIT_FRAMES := 360
const MAX_FIELD_SETUP_TICKS := 36
const APPROACH_TICKS_TO_OBSERVE := 24
const COMBAT_TICKS_TO_OBSERVE := 120
const EXPECTED_ACTIVE_ROUTINE_COUNT := 5 + 4 + 4 + 2

var _finished := false
var _failures: Array[String] = []
var _main_scene: Node


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(MAX_WATCHDOG_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-C main-scene verification exceeded its physics-frame limit")


func _run() -> void:
	print("PHASE8NC_VERIFY_BEGIN")
	(root as Window).size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "normal main scene could not be loaded")
		return
	var main := packed_scene.instantiate()
	_main_scene = main
	root.add_child(main)
	var pause_coordinator := main.get_node_or_null("PauseCoordinator")
	if pause_coordinator != null:
		pause_coordinator.set_process(false)
		pause_coordinator.set_physics_process(false)
	var core: Object = main.get("core")
	if core == null or not bool(main.get("field_mode")) or bool(main.get("training_fixture_mode")):
		_finish(1, "verification requires the ordinary field and cannot use a training fixture")
		return
	if bool(core.call("is_practice_fixture_mode")):
		_finish(1, "ordinary field initialized with practice-fixture access")
		return

	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		_finish(1, "ordinary field NavigationRegion is missing")
		return
	var nav_ready := false
	for _frame in range(MAX_NAV_WAIT_FRAMES):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			nav_ready = true
			break
	if not nav_ready:
		_finish(1, "ordinary field NavigationServer map did not become ready")
		return

	var ordinary_monsters := 0
	for _tick in range(MAX_FIELD_SETUP_TICKS):
		for _frame in range(3):
			await _step(main)
		ordinary_monsters = _ordinary_monster_count(main)
		if ordinary_monsters >= 8:
			break
	if ordinary_monsters < 8:
		_finish(1, "ordinary field did not spawn its eight normal monsters")
		return

	var status: Dictionary = core.call("monster_routine_status")
	var active_revision := str(status.get("active_revision", ""))
	var source_revision := str(status.get("source_revision", ""))
	if not bool(status.get("configured", false)) or not bool(status.get("ready", false)):
		_finish(1, "repository default monster routines were not activated: %s" % str(status.get("last_error", "")))
		return
	if active_revision.is_empty() or active_revision != source_revision:
		_fail("startup should activate the validated source revision")
	if int(status.get("active_routine_count", 0)) != EXPECTED_ACTIVE_ROUTINE_COUNT:
		_fail("five monster routes, four player behavior slots, four player growth slots, and two party modes should be active; got %d" % int(status.get("active_routine_count", 0)))
	var target := _find_monster(core, main, "slime")
	if target.is_empty():
		target = _find_any_routable_monster(core, main)
	if target.is_empty():
		_finish(1, "normal core projections contain no routed monster actor")
		return
	var target_id := int(target.get("id", -1))
	var definition_id := str(target.get("definition_id", ""))
	var body := (main.get("actor_nodes_by_id") as Dictionary).get(target_id) as CharacterBody3D
	if target_id < 0 or definition_id.is_empty() or body == null:
		_finish(1, "projected monster definition_id did not map to its ordinary field body")
		return

	_place_party_at_offset(main, body.global_position, Vector3(0.0, 0.0, 7.5))
	if not bool(main.call("_commit_demo_positions")):
		_finish(1, "could not synchronize ordinary actor positions: %s" % str(core.call("last_error")))
		return
	main.call("_select_entity", target_id)
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		_finish(1, "normal selected-monster combat session did not start: %s" % str(core.call("last_error")))
		return

	var initial_calls := int(status.get("calls", 0))
	var max_routed_instances := 0
	var actor_reason := ""
	var actor_reasons := {}
	var provider_failures := {}
	var executed_skills := {}
	var last_diagnostic := {}
	var reachable_candidate_seen := false
	var approach_action_found := false
	var approach_destination_found := false
	var approach_destination := Vector3.ZERO
	var spatial_queries: Array = core.call("npc_spatial_queries")
	var combat_los: PackedInt64Array = main.call("_collect_combat_los", spatial_queries)
	spatial_queries = core.call("npc_spatial_queries_with_los", combat_los)
	var spatial_result: Dictionary = main.call("_collect_npc_spatial_results", spatial_queries)
	var candidate_ids: PackedInt64Array = spatial_result.get("ids", PackedInt64Array())
	for candidate_index in range(0, candidate_ids.size(), 4):
		if int(candidate_ids[candidate_index]) == target_id and int(candidate_ids[candidate_index + 2]) == 1:
			reachable_candidate_seen = true
			break
	for _tick in range(APPROACH_TICKS_TO_OBSERVE):
		for _frame in range(3):
			await _step(main)
		status = _capture_routine_evidence(
			core, target_id, actor_reasons, provider_failures, executed_skills, last_diagnostic
		)
		max_routed_instances = maxi(max_routed_instances, int(status.get("routed_monster_instances", 0)))
		for action_value in core.call("npc_actions"):
			if action_value is Dictionary and int(action_value.get("actor_id", -1)) == target_id:
				var movement_kind := str(action_value.get("movement_kind", "stop"))
				var reason := str(action_value.get("reason", ""))
				if movement_kind in ["approach", "reposition"] and reason.find(definition_id + ":lua_combat_policy") >= 0:
					approach_action_found = true
					var destination_value: Variant = action_value.get("destination", null)
					if destination_value is Vector3:
						approach_destination = destination_value
						approach_destination_found = true
				if reason.find(definition_id + ":lua_combat_policy") >= 0:
					actor_reason = reason
		if approach_action_found and reachable_candidate_seen:
			break
	if not reachable_candidate_seen:
		_fail("ordinary Godot spatial adapter did not return a reachable candidate for the distant routed monster")
	if not approach_action_found or not approach_destination_found:
		_fail("ordinary Lua monster routine did not select a reachable approach/reposition destination")
	_place_party_near_target(main, body.global_position)
	if not bool(main.call("_commit_demo_positions")):
		_finish(1, "could not synchronize nearby party positions: %s" % str(core.call("last_error")))
		return
	for _tick in range(COMBAT_TICKS_TO_OBSERVE):
		for _frame in range(3):
			await _step(main)
		status = _capture_routine_evidence(
			core, target_id, actor_reasons, provider_failures, executed_skills, last_diagnostic
		)
		max_routed_instances = maxi(max_routed_instances, int(status.get("routed_monster_instances", 0)))
		var current_calls := int(status.get("calls", 0))
		if current_calls > initial_calls and not executed_skills.is_empty():
			break

	status = core.call("monster_routine_status")
	var calls := int(status.get("calls", 0))
	if calls <= initial_calls:
		_fail("normal GDExtension field tick did not call the active Lua provider")
	if max_routed_instances <= 0:
		_fail("normal field session never allocated an EntityId-local routed VM")
	if actor_reason.find(definition_id + ":lua_combat_policy") < 0:
		_fail("projected %s actor did not expose its Lua policy action reason; seen=%s" % [definition_id, ",".join(PackedStringArray(actor_reasons.keys()))])
	if executed_skills.is_empty():
		_fail("normal core combat did not execute a routed monster skill or ordinary attack")
	for reason_value in actor_reasons.keys():
		if str(reason_value).find(definition_id + ":lua_combat_policy") >= 0:
			actor_reason = str(reason_value)
			break
	if not provider_failures.is_empty():
		_fail("default normal-field routines reported provider failures: %s" % str(provider_failures.keys()))
	if not last_diagnostic.is_empty():
		_fail("default normal-field routines recorded a runtime diagnostic: %s" % str(last_diagnostic))
	var skill_names := PackedStringArray(executed_skills.keys())
	skill_names.sort()
	var failure_names := PackedStringArray(provider_failures.keys())
	failure_names.sort()
	print("PHASE8NC_NORMAL_FIELD_OK training=false session=true target_id=%d definition_id=%s active_revision=%s calls_delta=%d routed_instances_peak=%d actor_reason=%s reachable_candidate=%s approach_destination=%s executed_skills=%s provider_failures=%s last_diagnostic=%s ordinary_monsters=%d renderer_fps=NOT_RUN" % [
		target_id,
		definition_id,
		active_revision,
		calls - initial_calls,
		max_routed_instances,
		actor_reason,
		str(reachable_candidate_seen),
		str(approach_destination),
		",".join(skill_names),
		",".join(failure_names),
		str(last_diagnostic),
		ordinary_monsters,
	])
	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	print("PHASE8NC_VERIFY_OK default_root=routines routes=5 definition_id_routing=true normal_scene_lua_calls=true actual_core_skill_execution=true gui=NOT_RUN os_input=NOT_RUN")
	_finish(0, "")


func _find_monster(core: Object, main: Node, wanted_definition: String) -> Dictionary:
	for projection_value in core.call("field_actor_projections"):
		if not projection_value is Dictionary:
			continue
		if str(projection_value.get("kind", "")) != "monster" or str(projection_value.get("definition_id", "")) != wanted_definition:
			continue
		var actor_id := int(projection_value.get("id", -1))
		if (main.get("actor_nodes_by_id") as Dictionary).has(actor_id):
			return projection_value
	return {}


func _find_any_routable_monster(core: Object, main: Node) -> Dictionary:
	for projection_value in core.call("field_actor_projections"):
		if not projection_value is Dictionary or str(projection_value.get("kind", "")) != "monster":
			continue
		var definition_id := str(projection_value.get("definition_id", ""))
		if definition_id not in ["slime", "forest_wolf", "poison_spider", "forest_caster", "forest_guardian"]:
			continue
		if (main.get("actor_nodes_by_id") as Dictionary).has(int(projection_value.get("id", -1))):
			return projection_value
	return {}


func _place_party_near_target(main: Node, center: Vector3) -> void:
	var party_nodes: Dictionary = main.get("party_nodes")
	party_nodes["player"].global_position = center + Vector3(0.0, 0.0, 2.3)
	party_nodes["tank"].global_position = center + Vector3(0.0, 0.0, 1.1)
	party_nodes["melee_dps"].global_position = center + Vector3(-1.1, 0.0, 0.0)
	party_nodes["magic_dps"].global_position = center + Vector3(1.1, 0.0, 0.0)


func _place_party_at_offset(main: Node, center: Vector3, offset: Vector3) -> void:
	var party_nodes: Dictionary = main.get("party_nodes")
	party_nodes["player"].global_position = center + offset + Vector3(0.0, 0.0, 2.3)
	party_nodes["tank"].global_position = center + offset + Vector3(0.0, 0.0, 1.1)
	party_nodes["melee_dps"].global_position = center + offset + Vector3(-1.1, 0.0, 0.0)
	party_nodes["magic_dps"].global_position = center + offset + Vector3(1.1, 0.0, 0.0)


func _capture_routine_evidence(
	core: Object,
	target_id: int,
	actor_reasons: Dictionary,
	provider_failures: Dictionary,
	executed_skills: Dictionary,
	last_diagnostic: Dictionary
) -> Dictionary:
	var status: Dictionary = core.call("monster_routine_status")
	if not str(status.get("last_diagnostic_error", "")).is_empty():
		last_diagnostic["actor"] = str(status.get("last_diagnostic_actor_id", ""))
		last_diagnostic["routine"] = str(status.get("last_diagnostic_routine", ""))
		last_diagnostic["kind"] = str(status.get("last_diagnostic_kind", ""))
		last_diagnostic["error"] = str(status.get("last_diagnostic_error", ""))
		last_diagnostic["tick"] = str(status.get("last_diagnostic_tick", ""))
	for failure_value in status.get("last_tick_failures", []):
		if failure_value is Dictionary:
			provider_failures["%s:%s:%s" % [str(failure_value.get("actor_id", "?")), str(failure_value.get("domain", "?")), str(failure_value.get("kind", "?"))]] = true
	for action_value in core.call("npc_actions"):
		if action_value is Dictionary and int(action_value.get("actor_id", -1)) == target_id:
			var reason := str(action_value.get("reason", ""))
			actor_reasons[reason] = true
	for event_value in core.call("diagnostic_combat_events"):
		if not event_value is Dictionary or int(event_value.get("actor", -1)) != target_id:
			continue
		if str(event_value.get("kind", "")) in ["cast_started", "cast_completed"]:
			var skill_id := str(event_value.get("skill_id", ""))
			if not skill_id.is_empty():
				executed_skills[skill_id] = true
		elif str(event_value.get("kind", "")) == "normal_attack":
			executed_skills["normal_attack:" + str(event_value.get("attack_kind", "unknown"))] = true
	return status


func _ordinary_monster_count(main: Node) -> int:
	var count := 0
	var roles: Dictionary = main.get("actor_roles_by_id")
	var bodies: Dictionary = main.get("actor_nodes_by_id")
	for actor_id_value in roles:
		var actor_id := int(actor_id_value)
		var body := bodies.get(actor_id) as Node3D
		if str(roles[actor_id_value]) == "enemy" and body != null and str(body.get_meta("appearance_key", "")) not in ["training_enemy", "forest_guardian"]:
			count += 1
	return count


func _step(main: Node) -> void:
	await physics_frame
	main.call("_physics_process", FIXED_DELTA)
	main.call("_process", FIXED_DELTA)


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8NC_FAIL: " + message)


func _finish(exit_code: int, message: String) -> void:
	if _finished:
		return
	_finished = true
	if not message.is_empty():
		push_error("PHASE8NC_ERROR: " + message)
	if _main_scene != null and is_instance_valid(_main_scene):
		_main_scene.queue_free()
		_main_scene = null
		await process_frame
	quit(exit_code)
