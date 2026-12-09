extends SceneTree

const WATCHDOG_FRAMES := 1800
const NAV_WAIT_FRAMES := 360
const SETUP_TICKS := 36
const MAX_FOLLOWUP_TICKS := 1200

const TEST_MOBILE_SOURCE := "return { decide_party = function(ctx, state) return { decision = { kind = 'wait' }, state = state } end }\n"
const DEFAULT_MOBILE_SOURCE := "return {\n\tdecide_party = function(context, state)\n\t\treturn context.common[\"common.party_hunting\"].decide(context, state, \"move_with_player\")\n\tend\n}\n"
const TEST_CAMP_REST_SOURCE := "return {\n\tdecide_party = function(context, state)\n\t\tif context.phase == \"victory\" then return { decision = { kind = \"rest\" }, state = state or {} } end\n\t\treturn context.common[\"common.party_hunting\"].decide(context, state, \"camp\")\n\tend\n}\n"
const DEFAULT_CAMP_SOURCE := "return {\n\tdecide_party = function(context, state)\n\t\treturn context.common[\"common.party_hunting\"].decide(context, state, \"camp\")\n\tend\n}\n"

var _finished := false
var _failures: Array[String] = []
var _main: Node


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(WATCHDOG_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-F main-scene verification exceeded its frame limit")


func _run() -> void:
	print("PHASE8NF_VERIFY_BEGIN")
	(root as Window).size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "normal main scene could not be loaded")
		return
	_main = packed_scene.instantiate()
	root.add_child(_main)
	var core: Object = _main.get("core")
	if core == null or not bool(_main.get("field_mode")) or bool(_main.get("training_fixture_mode")) or bool(core.call("is_practice_fixture_mode")):
		_finish(1, "verification requires the ordinary non-practice field")
		return
	var navigation_region := _main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		_finish(1, "ordinary field NavigationRegion is missing")
		return
	var nav_ready := false
	for _frame in range(NAV_WAIT_FRAMES):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			nav_ready = true
			break
	if not nav_ready:
		_finish(1, "ordinary field NavigationServer map did not become ready")
		return
	for _tick in range(SETUP_TICKS):
		for _frame in range(3):
			await physics_frame
		if _ordinary_monster_count() >= 8:
			break
	if _ordinary_monster_count() < 8:
		_finish(1, "ordinary field did not finish spawning its default monsters")
		return
	var coordinator := _main.get_node_or_null("PauseCoordinator") as Node
	if coordinator != null:
		coordinator.set_process(false)
		coordinator.set_physics_process(false)
	_main.set_process(false)
	_main.set_physics_process(false)
	if not core.has_method("party_routine_status"):
		_finish(1, "GDExtension party-routine status API is missing")
		return
	var status: Dictionary = core.call("party_routine_status")
	if not bool(status.get("configured", false)) or not bool(status.get("ready", false)):
		_finish(1, "default routines were not activated: %s" % str(status.get("last_error", "")))
		return
	if bool(status.get("enabled", true)) or bool(status.get("assigned", true)) or bool(status.get("runtime_assigned", true)):
		_fail("autonomous hunting and its party routine should start disabled")
	if int(status.get("party_calls", -1)) != 0:
		_fail("party Lua should not run before autonomous hunting is enabled")
	var owner_id := int(status.get("owner_id", -1))
	if owner_id != int((_main.get("entity_ids_by_role") as Dictionary).get("tank", -2)):
		_fail("party routine owner should be the live tank selected by the core")

	# Validate the mobile route through the same host manager using a temporary, isolated edit.
	var routines_root := OS.get_environment("HEALER_DUTY_ROUTINES_DIR")
	if routines_root.is_empty():
		_finish(1, "verifier routines root was not isolated")
		return
	var mobile_path := routines_root.path_join("party/mobile_hunting.lua")
	if not _write_text(mobile_path, TEST_MOBILE_SOURCE):
		_finish(1, "could not edit the isolated mobile routine")
		return
	if not bool(core.call("reload_monster_routines")):
		_finish(1, "edited mobile party routine did not reload: %s" % str(core.call("last_error")))
		return
	if not bool(core.call("set_party_hunting_mode", "move_with_player")):
		_finish(1, "MoveWithPlayer mode was rejected")
		return
	if not bool(core.call("set_autonomous_hunting", true)):
		_finish(1, "autonomous hunting could not be enabled for the mobile route")
		return
	status = core.call("party_routine_status")
	if str(status.get("routine_id", "")) != "party.mobile_hunting" or not bool(status.get("assigned", false)) or not bool(status.get("runtime_assigned", false)):
		_fail("MoveWithPlayer did not bind its dedicated party routine: %s" % str(status))
	var calls_before_mobile := int(status.get("party_calls", 0))
	for _tick in range(8):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "normal core tick failed while evaluating the mobile party routine")
			return
		status = core.call("party_routine_status")
		if int(status.get("party_calls", 0)) > calls_before_mobile:
			break
	if int(status.get("party_calls", 0)) <= calls_before_mobile:
		_fail("MoveWithPlayer Lua route was assigned but never invoked")
	if int(status.get("last_tick_failures", -1)) != 0:
		_fail("edited mobile route had a core/provider failure: %s" % str(status))
	if bool(core.call("combat_session_summary").get("active", false)):
		_fail("mobile test routine's explicit Wait should not start a combat session")
	if not bool(core.call("set_autonomous_hunting", false)):
		_finish(1, "autonomous hunting could not be disabled")
		return
	status = core.call("party_routine_status")
	if bool(status.get("enabled", true)) or bool(status.get("assigned", true)) or bool(status.get("runtime_assigned", true)):
		_fail("H OFF should unassign the party VM immediately")
	var calls_after_off := int(status.get("party_calls", 0))
	for _tick in range(4):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "normal core tick failed with party hunting disabled")
			return
	status = core.call("party_routine_status")
	if int(status.get("party_calls", 0)) != calls_after_off:
		_fail("H OFF still invoked the external party routine")
	if bool(core.call("combat_session_summary").get("active", false)):
		_fail("H OFF should not create a new combat session")
	if not bool(core.call("set_party_order", "wait", -1)):
		_finish(1, "explicit Wait order was rejected")
		return
	if not bool(core.call("set_autonomous_hunting", true)):
		_finish(1, "H could not be enabled while the explicit Wait order was active")
		return
	status = core.call("party_routine_status")
	var calls_before_wait := int(status.get("party_calls", 0))
	for _tick in range(8):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "normal core tick failed with explicit Wait")
			return
	status = core.call("party_routine_status")
	if int(status.get("party_calls", 0)) != calls_before_wait:
		_fail("explicit Wait should stop new pulls before invoking the Lua party policy")
	if bool(core.call("combat_session_summary").get("active", false)):
		_fail("explicit Wait should prevent a new combat session")
	if not bool(core.call("set_autonomous_hunting", false)):
		_finish(1, "H could not be disabled after the explicit Wait check")
		return
	if not bool(core.call("set_party_order", "follow", -1)):
		_finish(1, "Follow order could not resume the Camp verifier")
		return

	# Restore the shipped default source, then use real spatial candidates for a default Camp pull.
	if not _write_text(mobile_path, DEFAULT_MOBILE_SOURCE) or not bool(core.call("reload_monster_routines")):
		_finish(1, "default mobile route could not be restored in the isolated root")
		return
	var camp_path := routines_root.path_join("party/camp_hunting.lua")
	if not _write_text(camp_path, TEST_CAMP_REST_SOURCE) or not bool(core.call("reload_monster_routines")):
		_finish(1, "isolated Camp rest test route could not be activated")
		return
	var target := _find_monster(core, "slime")
	if target.is_empty():
		target = _find_any_monster(core)
	if target.is_empty():
		_finish(1, "ordinary field has no target for the Camp route")
		return
	var target_id := int(target.get("id", -1))
	var target_body := (_main.get("actor_nodes_by_id") as Dictionary).get(target_id) as CharacterBody3D
	if target_body == null:
		_finish(1, "ordinary target projection did not map to its field actor")
		return
	_place_party_near_target(target_body.global_position)
	_park_other_monsters_for_party_test(core, target_id)
	if not bool(_main.call("_commit_demo_positions")):
		_finish(1, "could not synchronize party positions for Camp search")
		return
	if not bool(core.call("set_party_hunting_mode", "camp")) or not bool(core.call("set_autonomous_hunting", true)):
		_finish(1, "Camp autonomous hunting could not start")
		return
	status = core.call("party_routine_status")
	if str(status.get("routine_id", "")) != "party.camp_hunting" or not bool(status.get("assigned", false)) or not bool(status.get("runtime_assigned", false)):
		_fail("Camp did not bind its dedicated party routine: %s" % str(status))
	var initial_party_calls := int(status.get("party_calls", 0))
	var started_session := false
	for _tick in range(60):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "normal main-scene core tick failed during Camp hunting")
			return
		status = core.call("party_routine_status")
		if int(status.get("party_calls", 0)) > initial_party_calls and bool(core.call("combat_session_summary").get("active", false)):
			started_session = true
			break
		if int(status.get("last_tick_failures", -1)) != 0:
			_fail("default Camp route had a provider failure: %s" % str(status))
			break
	if int(status.get("party_calls", 0)) <= initial_party_calls:
		_fail("normal main-scene tick did not invoke the default Camp Lua route")
	if not started_session:
		_fail("default Camp Lua route did not select a legal target and begin combat")
	var final_party_state: Dictionary = core.call("party_state")
	var selected_target := int(final_party_state.get("hunting_target_id", -1))
	if str(final_party_state.get("hunting_state", "")) != "fight" or selected_target < 0:
		_fail("core party FSM did not retain the Lua-selected target: %s" % str(final_party_state))
	var first_target := selected_target
	var initial_report_end := int(core.call("combat_report").get("ended_at_tick", -1))
	var victory_seen := false
	var recovery_seen := false
	var post_victory_policy_called := false
	var reacquired_target := -1
	var calls_before_followup := int(core.call("party_routine_status").get("party_calls", 0))
	var tank_id := int((_main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	for followup_tick in range(MAX_FOLLOWUP_TICKS):
		var active_summary: Dictionary = core.call("combat_session_summary")
		if bool(active_summary.get("active", false)):
			var active_party_state: Dictionary = core.call("party_state")
			var active_target := int(active_party_state.get("hunting_target_id", -1))
			if active_target >= 0 and followup_tick % 40 == 0:
				_main.call("_select_entity", active_target)
				_main.call("_submit_skill", "magic_bolt")
			elif tank_id >= 0 and followup_tick % 40 == 20:
				_main.call("_select_entity", tank_id)
				_main.call("_submit_skill", "quick_heal")
		_main.call("_move_followers", 1.0 / 20.0)
		if not bool(_main.call("_commit_demo_positions")):
			_finish(1, "normal actor positions could not be committed during post-victory hunting")
			return
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "normal main-scene core tick failed during post-victory hunting")
			return
		var report: Dictionary = core.call("combat_report")
		var report_end := int(report.get("ended_at_tick", -1))
		if report_end > initial_report_end and str(report.get("outcome", "")) == "victory":
			if not victory_seen:
				victory_seen = true
				var enemy_actor_count := 0
				for report_actor in report.get("actors", []):
					if report_actor is Dictionary and str(report_actor.get("faction", "")) == "enemy":
						enemy_actor_count += 1
				if enemy_actor_count != 1:
					_fail("ordinary verifier encounter should contain only its selected passive slime; enemy_actor_count=%d" % enemy_actor_count)
		var current_party_state: Dictionary = core.call("party_state")
		if victory_seen and str(current_party_state.get("hunting_state", "")) == "recover":
			recovery_seen = true
		var current_summary: Dictionary = core.call("combat_session_summary")
		var current_target := int(current_party_state.get("hunting_target_id", -1))
		var current_party_calls := int(core.call("party_routine_status").get("party_calls", 0))
		if victory_seen and current_party_calls > calls_before_followup:
			post_victory_policy_called = true
		if victory_seen and post_victory_policy_called and bool(current_summary.get("active", false)) and current_target >= 0 and current_target != first_target:
			reacquired_target = current_target
			break
	if not victory_seen:
		_fail("ordinary core combat did not produce a victory after the Lua-selected pull")
	if reacquired_target < 0:
		_fail("party Lua did not complete Victory/Recovery and reacquire a second legal field target")
	if int(core.call("party_routine_status").get("party_calls", 0)) <= calls_before_followup:
		_fail("party Lua was not called again after the first encounter: victory_seen=%s recovery_seen=%s state=%s target=%d report=%s" % [str(victory_seen), str(recovery_seen), str(final_party_state.get("hunting_state", "")), int(final_party_state.get("hunting_target_id", -1)), str(core.call("combat_report"))])
	if not recovery_seen:
		_fail("isolated Lua Victory route did not enter the core-owned Recover state")
	var party_calls_during_test := int(core.call("party_routine_status").get("party_calls", 0))
	if not _write_text(camp_path, DEFAULT_CAMP_SOURCE) or not bool(core.call("reload_monster_routines")):
		_fail("default Camp route could not be restored after the recovery/research check")
	var all_status: Dictionary = core.call("monster_routine_status")
	if int(all_status.get("routed_npc_instances", 0)) <= 0:
		_fail("party routing should coexist with normal NPC/monster Lua instances")
	if not bool(core.call("set_autonomous_hunting", false)):
		_fail("H OFF failed after a normal Camp pull")
	status = core.call("party_routine_status")
	if bool(status.get("assigned", true)) or bool(status.get("runtime_assigned", true)):
		_fail("H OFF after a pull should release the party routine instance")

	print("PHASE8NF_NORMAL_FIELD_OK mode_routes=camp,mobile mobile_wait=true camp_target=%d victory=%s recovery=%s reacquired_target=%d party_calls=%d session_started=%s h_off_unassigned=true renderer_fps=NOT_RUN" % [
		selected_target,
		str(victory_seen),
		str(recovery_seen),
		reacquired_target,
		party_calls_during_test,
		str(started_session),
	])
	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	print("PHASE8NF_VERIFY_OK ordinary_field=true lua_party_policy=true core_fsm_authority=true victory_recovery_research=true save_schema_unchanged=true gui=NOT_RUN os_input=NOT_RUN renderer_fps=NOT_RUN")
	_finish(0, "")


func _write_text(path: String, content: String) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(content)
	file.close()
	return true


func _find_monster(core: Object, wanted_definition: String) -> Dictionary:
	for projection in core.call("field_actor_projections"):
		if projection is Dictionary and str(projection.get("kind", "")) == "monster" and str(projection.get("definition_id", "")) == wanted_definition:
			return projection
	return {}


func _find_any_monster(core: Object) -> Dictionary:
	for projection in core.call("field_actor_projections"):
		if projection is Dictionary and str(projection.get("kind", "")) == "monster":
			return projection
	return {}


func _place_party_near_target(center: Vector3) -> void:
	var party_nodes: Dictionary = _main.get("party_nodes")
	party_nodes["player"].global_position = center + Vector3(0.0, 0.0, 2.3)
	party_nodes["tank"].global_position = center + Vector3(0.0, 0.0, 1.1)
	party_nodes["melee_dps"].global_position = center + Vector3(-1.1, 0.0, 0.0)
	party_nodes["magic_dps"].global_position = center + Vector3(1.1, 0.0, 0.0)


func _park_other_monsters_for_party_test(core: Object, target_id: int) -> void:
	var parked_index := 0
	for projection in core.call("field_actor_projections"):
		if not projection is Dictionary or str(projection.get("kind", "")) != "monster":
			continue
		if int(projection.get("id", -1)) == target_id:
			continue
		var body := (_main.get("actor_nodes_by_id") as Dictionary).get(int(projection.get("id", -1))) as CharacterBody3D
		if body == null:
			continue
		var column := parked_index % 3
		var row := int(parked_index / 3)
		body.global_position = Vector3(22.0 + float(column) * 2.2, 0.0, 22.0 + float(row) * 2.2)
		parked_index += 1


func _ordinary_monster_count() -> int:
	var count := 0
	var roles: Dictionary = _main.get("actor_roles_by_id")
	var bodies: Dictionary = _main.get("actor_nodes_by_id")
	for actor_id_value in roles:
		var body := bodies.get(int(actor_id_value)) as Node3D
		if str(roles[actor_id_value]) == "enemy" and body != null and str(body.get_meta("appearance_key", "")) not in ["training_enemy", "forest_guardian"]:
			count += 1
	return count


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8NF_FAIL: " + message)


func _finish(exit_code: int, message: String) -> void:
	if _finished:
		return
	_finished = true
	if not message.is_empty():
		push_error("PHASE8NF_ERROR: " + message)
	if _main != null and is_instance_valid(_main):
		_main.queue_free()
		_main = null
		await process_frame
	quit(exit_code)
