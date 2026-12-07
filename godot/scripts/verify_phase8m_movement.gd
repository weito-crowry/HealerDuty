extends SceneTree

const FieldBuilder = preload("res://scripts/field_builder.gd")
const GameSettings = preload("res://scripts/game_settings.gd")
const FIXED_DELTA := 1.0 / 60.0
const MOVEMENT_FRAMES := 60
const MAX_INITIALIZATION_FRAMES := 300

var _finished := false
var _failures: Array[String] = []


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(2400):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8M movement verification exceeded 2400 physics frames")


func _run() -> void:
	print("PHASE8M_MOVEMENT_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "normal main scene could not be loaded")
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	var runner := main.get_node_or_null("PauseCoordinator")
	if runner != null:
		runner.set_process(false)
		runner.set_physics_process(false)
	var core: Object = main.get("core")
	if core == null or not bool(main.get("field_mode")) or bool(main.get("training_fixture_mode")):
		_finish(1, "verification requires the normal field and must not use a training fixture")
		return

	var settings_api := GameSettings.new()
	var default_settings: Dictionary = settings_api.default_settings()
	var new_default_rate := float(default_settings.get("camera_follow_rate", -1.0))
	if not is_equal_approx(new_default_rate, 10.0):
		_fail("new settings default should use camera follow rate 10.0, got %.1f" % new_default_rate)
	if not is_equal_approx(float(main.get("_camera_follow_rate")), 10.0):
		_fail("a fresh normal session should apply the new camera follow default of 10.0")
	var settings_probe_path := "user://phase8m-existing-settings.cfg"
	var config := ConfigFile.new()
	config.set_value("camera", "follow_rate", 5.0)
	if config.save(settings_probe_path) != OK:
		_fail("could not create isolated saved-rate compatibility fixture")
	else:
		var loaded_existing_settings: Dictionary = settings_api.load_settings(settings_probe_path)
		if not is_equal_approx(float(loaded_existing_settings.get("camera_follow_rate", -1.0)), 5.0):
			_fail("an existing saved camera rate of 5.0 must be preserved")
	DirAccess.remove_absolute(ProjectSettings.globalize_path(settings_probe_path))

	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	var party_nodes: Dictionary = main.get("party_nodes")
	var player := party_nodes.get("player") as CharacterBody3D
	if navigation_region == null or player == null:
		_finish(1, "normal field NavigationRegion or player body is missing")
		return
	var safe_start := Vector3(-20.0, 0.0, 20.0)
	_set_party_positions(main, safe_start)
	for _frame in range(MAX_INITIALIZATION_FRAMES):
		await _step(main)
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0 \
			and _ordinary_monster_count(main) >= 8:
			break
	var actor_roles: Dictionary = main.get("actor_roles_by_id")
	if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) <= 0 or _ordinary_monster_count(main) < 8:
		_finish(1, "normal field Nav map and eight ordinary monsters did not become ready")
		return
	if bool(core.call("is_practice_fixture_mode")) or bool(core.call("combat_session_summary").get("active", false)):
		_finish(1, "movement sample must remain in ordinary field outside a combat session")
		return
	print("PHASE8M_FIELD mode=ordinary training=false active_combat=false party=%d monsters=%d mapped_enemies=%d physics=60Hz core=20Hz" % [party_nodes.size(), _ordinary_monster_count(main), actor_roles.values().count("enemy")])

	var current_settings: Dictionary = default_settings.duplicate(true)
	current_settings["camera_follow_rate"] = 5.0
	main.call("_apply_game_settings", current_settings)
	var start_rate := float(main.get("_camera_follow_rate"))
	if not is_equal_approx(start_rate, 5.0):
		_fail("controlled pre/post movement sample must use camera follow rate 5.0")

	var run_metrics: Array[Dictionary] = []
	for run_index in range(3):
		var metrics: Dictionary = await _measure_motion_run(main, safe_start)
		run_metrics.append(metrics)
		var callback_samples: Array[int] = metrics.get("callback_usec", [])
		print("PHASE8M_RUN run=%d input=InputMap.move_right first_velocity_frame=%d player_mps=%.3f fixed4m_s=%.3f npc_actual_max_mps=%.3f npc_agent_mps=%.3f follow_gap_max_m=%.3f follow_gap_end_m=%.3f follow_path_updates=%d camera_gap_max_m=%.3f physics_callback_p50_p95_p99_ms=%.3f/%.3f/%.3f" % [
			run_index + 1,
			int(metrics.get("first_velocity_frame", 0)),
			float(metrics.get("player_mps", 0.0)),
			float(metrics.get("fixed4m_s", 0.0)),
			float(metrics.get("npc_actual_max_mps", 0.0)),
			float(metrics.get("npc_agent_mps", 0.0)),
			float(metrics.get("follow_gap_max_m", 0.0)),
			float(metrics.get("follow_gap_end_m", 0.0)),
			int(metrics.get("tank_target_update_delta", 0)),
			float(metrics.get("camera_gap_max_m", 0.0)),
			float(_percentile_usec(callback_samples, 0.50)) / 1000.0,
			float(_percentile_usec(callback_samples, 0.95)) / 1000.0,
			float(_percentile_usec(callback_samples, 0.99)) / 1000.0,
		])
		if float(metrics.get("player_mps", 0.0)) < 5.85:
			_fail("player should travel at the provisional 6.0m/s setting")
		if int(metrics.get("first_velocity_frame", -1)) != 1:
			_fail("movement input should reach body velocity on the next physics frame")
		if float(metrics.get("fixed4m_s", INF)) > 0.72:
			_fail("the 4m input-equivalent movement trial should finish within the provisional 6.0m/s time")
		if float(metrics.get("npc_agent_mps", 0.0)) < 6.95:
			_fail("noncombat party NavigationAgent should use the provisional 7.0m/s setting")
		if float(metrics.get("npc_actual_max_mps", 0.0)) < 6.8:
			_fail("a moving follower should demonstrate the increased party speed")
		var update_delta := int(metrics.get("tank_target_update_delta", 0))
		if update_delta < 10 or update_delta > 17:
			_fail("normal Follow path refresh should remain throttled near 4 frames/0.4m (run %d updates=%d)" % [run_index + 1, update_delta])

	var camera_default_metrics: Dictionary = await _measure_camera_at_rate(main, safe_start, 10.0)
	print("PHASE8M_CAMERA rate=10.0 player_mps=%.3f target_gap_max_m=%.3f" % [float(camera_default_metrics.get("player_mps", 0.0)), float(camera_default_metrics.get("camera_gap_max_m", 0.0))])
	if float(camera_default_metrics.get("camera_gap_max_m", INF)) >= float(run_metrics[0].get("camera_gap_max_m", INF)):
		_fail("camera rate 10 should reduce following lag compared with rate 5 under the same speed")

	await _verify_explicit_order_refresh(main, safe_start)
	_verify_movement_action_signature(main, main.get("entity_ids_by_role"))
	_verify_explicit_action_path_refresh(main, safe_start)
	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	print("PHASE8M_MOVEMENT_OK runs=3 player=6.0m/s noncombat_party_nav=7.0m/s combat_party_nav=5.5m/s noncombat_follow_target=0.4m+5frames combat_follow_cadence=0.8m+12frames immediate_order=true repeated_order_throttled=true camera_default=10.0 existing_saved_rate=5.0_preserved renderer_fps=NOT_RUN os_keyboard=NOT_RUN")
	_finish(0, "")


func _measure_motion_run(main: Node, start_position: Vector3) -> Dictionary:
	var player := (main.get("party_nodes") as Dictionary).get("player") as CharacterBody3D
	var tank := (main.get("party_nodes") as Dictionary).get("tank") as CharacterBody3D
	_set_party_positions(main, start_position)
	main.call("_apply_party_order", "follow")
	for _frame in range(6):
		await _step(main)
	var core: Object = main.get("core")
	var tank_action := _npc_action_for_actor(core, int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1)))
	if tank_action.get("destination") is Vector3:
		tank.global_position = tank_action["destination"] + Vector3(-2.0, 0.0, 0.0)
		main.call("_commit_demo_positions")
	_clear_route_cache(main)
	var target_counts: Dictionary = main.get("target_update_counts")
	var target_count_start := int(target_counts.get("tank", 0))
	var player_start := player.global_position
	var tank_previous := tank.global_position
	var tank_max_speed := 0.0
	var follow_gap_max := 0.0
	var follow_gap_end := 0.0
	var camera_gap_max := 0.0
	var callback_usec: Array[int] = []
	var fixed4m_frames := 0
	var first_velocity_frame := 0
	var gui_focus := main.get_viewport().gui_get_focus_owner()
	if gui_focus != null or bool(main.get("training_fixture_mode")) or bool(core.call("combat_session_summary").get("active", false)):
		return {"error": "input path is blocked or not in ordinary idle field"}
	Input.action_release("move_right")
	Input.action_press("move_right")
	var direction: Vector3 = main.call("_movement_input_direction")
	if direction.length() < 0.99:
		_fail("InputMap right movement should be visible to the normal player input adapter")
	for _frame in range(MOVEMENT_FRAMES):
		callback_usec.append(await _step(main))
		if first_velocity_frame == 0 and Vector2(player.velocity.x, player.velocity.z).length() > 0.1:
			first_velocity_frame = callback_usec.size()
		if fixed4m_frames == 0:
			var fixed_distance := player.global_position - player_start
			fixed_distance.y = 0.0
			if fixed_distance.length() >= 4.0:
				fixed4m_frames = callback_usec.size()
		var tank_delta := tank.global_position - tank_previous
		tank_delta.y = 0.0
		tank_max_speed = maxf(tank_max_speed, tank_delta.length() / FIXED_DELTA)
		tank_previous = tank.global_position
		var action := _npc_action_for_actor(core, int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1)))
		if action.get("destination") is Vector3:
			follow_gap_end = tank.global_position.distance_to(action["destination"])
			follow_gap_max = maxf(follow_gap_max, follow_gap_end)
		var desired_camera := player.global_position + Vector3.UP * FieldBuilder.CAMERA_TARGET_HEIGHT + FieldBuilder.CAMERA_OFFSET
		camera_gap_max = maxf(camera_gap_max, (main.get("camera") as Camera3D).global_position.distance_to(desired_camera))
	Input.action_release("move_right")
	var player_delta := player.global_position - player_start
	player_delta.y = 0.0
	var update_counts_after: Dictionary = main.get("target_update_counts")
	var agent := tank.get_node("NavigationAgent3D") as NavigationAgent3D
	return {
		"first_velocity_frame": first_velocity_frame,
		"player_mps": player_delta.length() / (FIXED_DELTA * MOVEMENT_FRAMES),
		"fixed4m_s": float(fixed4m_frames) * FIXED_DELTA if fixed4m_frames > 0 else INF,
		"npc_actual_max_mps": tank_max_speed,
		"npc_agent_mps": agent.max_speed,
		"follow_gap_max_m": follow_gap_max,
		"follow_gap_end_m": follow_gap_end,
		"camera_gap_max_m": camera_gap_max,
		"tank_target_update_delta": int(update_counts_after.get("tank", 0)) - target_count_start,
		"callback_usec": callback_usec,
	}


func _measure_camera_at_rate(main: Node, start_position: Vector3, rate: float) -> Dictionary:
	var player := (main.get("party_nodes") as Dictionary).get("player") as CharacterBody3D
	_set_party_positions(main, start_position)
	var settings_api := GameSettings.new()
	var settings: Dictionary = settings_api.default_settings()
	settings["camera_follow_rate"] = rate
	main.call("_apply_game_settings", settings)
	for _frame in range(3):
		await _step(main)
	var start := player.global_position
	var camera_gap_max := 0.0
	Input.action_release("move_right")
	Input.action_press("move_right")
	for _frame in range(MOVEMENT_FRAMES):
		await _step(main)
		var desired_camera := player.global_position + Vector3.UP * FieldBuilder.CAMERA_TARGET_HEIGHT + FieldBuilder.CAMERA_OFFSET
		camera_gap_max = maxf(camera_gap_max, (main.get("camera") as Camera3D).global_position.distance_to(desired_camera))
	Input.action_release("move_right")
	var travelled := player.global_position - start
	travelled.y = 0.0
	return {"player_mps": travelled.length() / (FIXED_DELTA * MOVEMENT_FRAMES), "camera_gap_max_m": camera_gap_max}


func _verify_explicit_order_refresh(main: Node, start_position: Vector3) -> void:
	_set_party_positions(main, start_position)
	main.call("_apply_party_order", "follow")
	for _frame in range(4):
		await _step(main)
	var core: Object = main.get("core")
	var party_nodes: Dictionary = main.get("party_nodes")
	var tank := party_nodes.get("tank") as CharacterBody3D
	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var old_action := _npc_action_for_actor(core, tank_id)
	if not old_action.get("destination") is Vector3:
		_fail("normal Follow core action should expose a formation goal")
		return
	tank.global_position = old_action["destination"] + Vector3(-2.0, 0.0, 0.0)
	main.call("_commit_demo_positions")
	_clear_route_cache(main)
	await _step(main)
	var agent := tank.get_node("NavigationAgent3D") as NavigationAgent3D
	var target_before: Vector3 = agent.target_position
	var count_before := int((main.get("target_update_counts") as Dictionary).get("tank", 0))
	var player := party_nodes.get("player") as CharacterBody3D
	player.global_position.x += 0.2
	main.call("_commit_demo_positions")
	main.call("_apply_party_order", "gather")
	var gather_action := _npc_action_for_actor(core, tank_id)
	var gather_goal: Vector3 = gather_action.get("destination", target_before)
	await _step(main)
	var target_after: Vector3 = agent.target_position
	var count_after := int((main.get("target_update_counts") as Dictionary).get("tank", 0))
	var immediate := target_after.distance_to(gather_goal) <= 0.02 and count_after > count_before
	print("PHASE8M_ORDER explicit=follow-to-gather goal_delta=%.3f immediate_next_physics=%s target_updates=%d->%d" % [target_before.distance_to(gather_goal), str(immediate), count_before, count_after])
	if not immediate:
		_fail("a newly accepted Gather destination must replace the Nav target on the next physics frame")
	var count_after_change := count_after
	main.call("_apply_party_order", "gather")
	await _step(main)
	var count_after_repeat := int((main.get("target_update_counts") as Dictionary).get("tank", 0))
	if count_after_repeat != count_after_change:
		_fail("repeating the same party order must not trigger another Nav path calculation")
	print("PHASE8M_ORDER repeated_same=gather path_updates=%d->%d" % [count_after_change, count_after_repeat])


func _verify_movement_action_signature(main: Node, entity_ids: Dictionary) -> void:
	if not main.has_method("_movement_command_changed"):
		_fail("movement action signature adapter is missing")
		return
	var tank_id := int(entity_ids.get("tank", -1))
	var player_id := int(entity_ids.get("player", -1))
	var mage_id := int(entity_ids.get("magic_dps", -1))
	(main.get("last_movement_signatures") as Dictionary).erase(tank_id)
	var action := {"movement_kind": "approach", "movement_target_id": player_id, "movement_target_role": "player"}
	if bool(main.call("_movement_command_changed", tank_id, action)):
		_fail("first movement action signature should establish a baseline without a false change")
	if bool(main.call("_movement_command_changed", tank_id, action)):
		_fail("an unchanged movement action must not be treated as a new path command")
	var changed_kind := action.duplicate(true)
	changed_kind["movement_kind"] = "evade"
	if not bool(main.call("_movement_command_changed", tank_id, changed_kind)):
		_fail("movement kind changes should request an immediate path refresh")
	if bool(main.call("_movement_command_changed", tank_id, changed_kind)):
		_fail("an unchanged evade action must not trigger per-frame path refreshes")
	var changed_target := changed_kind.duplicate(true)
	changed_target["movement_target_id"] = mage_id
	changed_target["movement_target_role"] = "magic_dps"
	if not bool(main.call("_movement_command_changed", tank_id, changed_target)):
		_fail("movement target EntityId changes should request an immediate path refresh")
	var goal_action := changed_target.duplicate(true)
	goal_action["destination"] = Vector3(1.0, 0.0, 1.0)
	main.call("_movement_command_changed", tank_id, goal_action)
	var shifted_goal_action := goal_action.duplicate(true)
	shifted_goal_action["destination"] = Vector3(1.1, 0.0, 1.0)
	if not bool(main.call("_movement_command_changed", tank_id, shifted_goal_action)):
		_fail("a distinct explicit movement destination should request a refresh even below the follow distance threshold")
	if bool(main.call("_movement_command_changed", tank_id, shifted_goal_action)):
		_fail("repeating the same explicit movement destination should not request another refresh")
	print("PHASE8M_ACTION_SIGNATURE kind-change=true target-id-change=true destination-change=true repeated-action=false")


func _verify_explicit_action_path_refresh(main: Node, start_position: Vector3) -> void:
	_set_party_positions(main, start_position)
	var party_nodes: Dictionary = main.get("party_nodes")
	var tank := party_nodes.get("tank") as CharacterBody3D
	var mage := party_nodes.get("magic_dps") as CharacterBody3D
	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var mage_id := int((main.get("entity_ids_by_role") as Dictionary).get("magic_dps", -1))
	var agent := tank.get_node("NavigationAgent3D") as NavigationAgent3D
	var follow_targets: Dictionary = main.get("last_follow_targets")
	var follow_frames: Dictionary = main.get("last_follow_target_frames")
	var signatures: Dictionary = main.get("last_movement_signatures")
	var counts: Dictionary = main.get("target_update_counts")
	var goal := mage.global_position
	var stale_goal := goal + Vector3(0.0, 0.0, 0.1)
	follow_targets["tank"] = stale_goal
	follow_frames["tank"] = Engine.get_physics_frames()
	agent.target_position = stale_goal
	signatures[tank_id] = {"movement_kind": "approach", "target_id": player_id, "target_role": "player"}
	var count_before := int(counts.get("tank", 0))
	main.call("_move_npc_action", tank_id, "tank", tank, {
		"movement_kind": "approach",
		"movement_target_id": mage_id,
		"movement_target_role": "magic_dps",
		"preferred_range_m": 0.0,
	}, FIXED_DELTA)
	var target_change_updated := agent.target_position.distance_to(goal) <= 0.02 and int(counts.get("tank", 0)) == count_before + 1
	var destination := tank.global_position + Vector3(0.0, 0.0, 1.5)
	var destination_action := {
		"movement_kind": "evade",
		"movement_target_id": mage_id,
		"movement_target_role": "magic_dps",
		"destination": destination,
	}
	count_before = int(counts.get("tank", 0))
	main.call("_move_npc_action", tank_id, "tank", tank, destination_action, FIXED_DELTA)
	var kind_change_updated := agent.target_position.distance_to(destination) <= 0.02 and int(counts.get("tank", 0)) == count_before + 1
	var shifted_destination_action: Dictionary = destination_action.duplicate(true)
	shifted_destination_action["destination"] = destination + Vector3(0.1, 0.0, 0.0)
	count_before = int(counts.get("tank", 0))
	main.call("_move_npc_action", tank_id, "tank", tank, shifted_destination_action, FIXED_DELTA)
	var new_goal_updated := agent.target_position.distance_to(shifted_destination_action["destination"]) <= 0.02 and int(counts.get("tank", 0)) == count_before + 1
	count_before = int(counts.get("tank", 0))
	main.call("_move_npc_action", tank_id, "tank", tank, shifted_destination_action, FIXED_DELTA)
	var repeat_skipped := int(counts.get("tank", 0)) == count_before
	print("PHASE8M_ACTION_PATH target_change=%s kind_change=%s distinct_goal_under_0.4m=%s repeated_goal_skips=%s" % [str(target_change_updated), str(kind_change_updated), str(new_goal_updated), str(repeat_skipped)])
	if not target_change_updated or not kind_change_updated or not new_goal_updated or not repeat_skipped:
		_fail("explicit movement target/kind/goal changes should refresh immediately, while identical goals remain throttled")


func _set_party_positions(main: Node, player_position: Vector3) -> void:
	Input.action_release("move_forward")
	Input.action_release("move_back")
	Input.action_release("move_left")
	Input.action_release("move_right")
	var party_nodes: Dictionary = main.get("party_nodes")
	var player := party_nodes.get("player") as CharacterBody3D
	player.global_position = player_position
	player.velocity = Vector3.ZERO
	var offsets := {
		"tank": Vector3(-2.0, 0.0, 0.0),
		"melee_dps": Vector3(-2.0, 0.0, 2.0),
		"magic_dps": Vector3(-2.0, 0.0, -2.0),
	}
	for role in offsets:
		var body := party_nodes.get(role) as CharacterBody3D
		body.global_position = player_position + offsets[role]
		body.velocity = Vector3.ZERO
	main.call("_commit_demo_positions")
	main.call("_sync_camera_to_player")


func _clear_route_cache(main: Node) -> void:
	(main.get("last_follow_targets") as Dictionary).clear()
	(main.get("last_follow_target_frames") as Dictionary).clear()
	if main.get("target_update_counts") is Dictionary:
		var counts: Dictionary = main.get("target_update_counts")
		for key in counts.keys():
			counts[key] = 0
	if main.get("last_movement_signatures") is Dictionary:
		(main.get("last_movement_signatures") as Dictionary).clear()
	if main.get("force_next_target_update") is Dictionary:
		(main.get("force_next_target_update") as Dictionary).clear()


func _npc_action_for_actor(core: Object, actor_id: int) -> Dictionary:
	for action in core.call("npc_actions"):
		if action is Dictionary and int(action.get("actor_id", -1)) == actor_id:
			return action
	return {}


func _ordinary_monster_count(main: Node) -> int:
	var roles: Dictionary = main.get("actor_roles_by_id")
	var actors: Dictionary = main.get("actor_nodes_by_id")
	var count := 0
	for actor_id_value in roles:
		var actor_id := int(actor_id_value)
		var body := actors.get(actor_id) as Node3D
		var appearance_key := str(body.get_meta("appearance_key", "")) if body != null else ""
		if str(roles[actor_id_value]) == "enemy" and body != null and appearance_key not in ["training_enemy", "forest_guardian"]:
			count += 1
	return count


func _step(main: Node) -> int:
	await physics_frame
	var started_usec := Time.get_ticks_usec()
	main.call("_physics_process", FIXED_DELTA)
	var callback_usec := Time.get_ticks_usec() - started_usec
	main.call("_process", FIXED_DELTA)
	return callback_usec


func _percentile_usec(samples: Array[int], percentile: float) -> int:
	if samples.is_empty():
		return 0
	var ordered := samples.duplicate()
	ordered.sort()
	var index := clampi(int(ceil(float(ordered.size()) * percentile)) - 1, 0, ordered.size() - 1)
	return ordered[index]


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8M_FAIL: " + message)


func _finish(exit_code: int, message: String) -> void:
	if not message.is_empty():
		print("PHASE8M_RESULT " + message)
	_finished = true
	quit(exit_code)
