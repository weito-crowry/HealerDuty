extends SceneTree

var failures: Array[String] = []
var verification_finished := false
const SkillIconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")

const MAX_VERIFICATION_FRAMES := 1800


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("verification exceeded %d fixed physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("FIELD_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return

	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(4):
		await physics_frame
	(main.get_node("HUD") as CanvasLayer).close_open_dock()
	if not main.call("_enable_training_fixture_for_verification"):
		_fail("explicit training fixture could not be activated for the legacy combat checks")
		_finish(1)
		return
	await physics_frame

	var player := main.get_node_or_null("Player") as CharacterBody3D
	if player == null or not player is CharacterBody3D:
		_fail("main scene player must be a CharacterBody3D")
		_finish(1)
		return
	var tank := main.get_node_or_null("Tank") as CharacterBody3D
	var melee := main.get_node_or_null("MeleeDPS") as CharacterBody3D
	var mage := main.get_node_or_null("MagicDPS") as CharacterBody3D
	var training_enemy := main.get_node_or_null("TrainingEnemy") as CharacterBody3D
	if tank == null or melee == null or mage == null or training_enemy == null:
		_fail("main scene must instantiate the full four-role party")
		_finish(1)
		return
	for body in [tank, melee, mage, training_enemy]:
		if body.get_node_or_null("NavigationAgent3D") == null:
			_fail("each NPC needs a NavigationAgent3D")
			_finish(1)
			return
	var training_enemy_agent := training_enemy.get_node("NavigationAgent3D") as NavigationAgent3D
	var core: Object = main.get("core")
	var training_speed := 0.0
	for projection in core.call("field_actor_projections"):
		if projection is Dictionary and str(projection.get("role", "")) == "training_enemy":
			training_speed = float(projection.get("movement_speed", 0.0))
			break
	if training_speed <= 0.0 or not is_equal_approx(training_enemy_agent.max_speed, training_speed):
		_fail("training fixture movement speed should match the core projection")
		_finish(1)
		return

	var camera := main.get_node_or_null("Camera3D") as Camera3D
	if camera == null or camera.projection != Camera3D.PROJECTION_ORTHOGONAL:
		_fail("main scene must use an orthographic Camera3D")
		_finish(1)
		return
	var camera_target := player.global_position + Vector3(0.0, 0.75, 0.0)
	var expected_camera_offset := Vector3(0.0, 24.0, 24.0)
	if camera.global_position.distance_to(camera_target + expected_camera_offset) > 0.001:
		_fail("initial camera position should use the shared target height and fixed overhead offset")
		_finish(1)
		return
	var camera_basis_before_motion := camera.global_basis
	var camera_motion_origin := player.global_position
	for offset in [Vector3(4.0, 0.0, 0.0), Vector3(0.0, 0.0, 4.0), Vector3(-4.0, 0.0, -4.0), Vector3.ZERO]:
		player.global_position = camera_motion_origin + offset
		main.call("_process", 1.0 / 60.0)
		var camera_basis := camera.global_basis
		if camera_basis.x.angle_to(camera_basis_before_motion.x) > 0.001 or camera_basis.y.angle_to(camera_basis_before_motion.y) > 0.001 or camera_basis.z.angle_to(camera_basis_before_motion.z) > 0.001:
			_fail("camera orientation should keep its fixed overhead basis while following lateral movement")
			_finish(1)
			return
	player.global_position = camera_motion_origin
	main.call("_sync_camera_to_player")

	for action in ["move_forward", "move_back", "move_left", "move_right", "zoom_in", "zoom_out"]:
		if not InputMap.has_action(action):
			_fail("InputMap action is missing: %s" % action)
			_finish(1)
			return

	var title := main.get_node_or_null("HUD/Layout/PartyPanel/Content/PartyTitle") as Label
	if title == null or not title.text.contains("パーティー"):
		_fail("party list should have a visible Japanese title")
		_finish(1)
		return

	if core == null or core.call("party_entities").size() != 4:
		_fail("main scene must bind all four Rust EntityIds")
		_finish(1)
		return
	for method in ["party_state", "set_party_order", "set_party_hunting_mode", "npc_spatial_queries", "npc_personality_labels", "telegraph_visuals", "advance_combat_tick_with_space"]:
		if not core.has_method(method):
			_fail("Phase 4C/D bridge method is missing: %s" % method)
			_finish(1)
			return
	var profile_labels: Dictionary = core.call("npc_personality_labels")
	var expected_profiles := {
		"tank": "steadfast_veteran",
		"melee_dps": "aggressive_striker",
		"magic_dps": "disciplined_mage",
		"training_enemy": "default",
	}
	for role in expected_profiles:
		if profile_labels.get(role) != expected_profiles[role]:
			_fail("main scene should attach the configured actor-level personality profile for %s" % role)
			_finish(1)
			return
	var entity_ids: Dictionary = main.get("entity_ids_by_role")
	var empty_query_ids := PackedInt64Array([
		int(entity_ids["tank"]),
		int(entity_ids["training_enemy"]),
		-1,
		-1,
	])
	var empty_query_values := PackedFloat64Array([0.0, 0.0, 0.0, 0.0])
	var tick_before_empty_query := int(core.call("current_tick"))
	var empty_query_result := int(core.call(
		"advance_combat_tick_with_space",
		main.call("_collect_combat_los"),
		empty_query_ids,
		empty_query_values
	))
	if empty_query_result < 0 or int(core.call("current_tick")) != tick_before_empty_query + 1:
		_fail("the Godot adapter should preserve an explicitly empty spatial query as a valid no-candidate result")
		_finish(1)
		return
	for node_path in ["HUD/Layout/CommandPanel/Content/MainActionRow/Orders/FollowButton", "HUD/Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton", "HUD/Layout/CommandPanel/Content/MainActionRow/Orders/GatherButton", "HUD/Layout/CommandPanel/Content/MainActionRow/Orders/RestButton", "HUD/Layout/CommandPanel/Content/HuntingRow/HuntingModes/CampButton", "HUD/Layout/CommandPanel/Content/HuntingRow/HuntingModes/MobileButton"]:
		if main.get_node_or_null(node_path) == null:
			_fail("Phase 4D HUD order control is missing: %s" % node_path)
			_finish(1)
			return
	if core.call("demo_entities").size() != 5 or core.call("current_tick") < 1:
		_fail("demo should include a core training enemy and advance at logical combat ticks")
		_finish(1)
		return
	if not _positions_match_core(main, core):
		_fail("collision-resolved party positions must be committed before the core tick")
		_finish(1)
		return
	if not player.is_on_floor():
		_fail("player should resolve onto the field floor")
		_finish(1)
		return

	var camera_position_before := camera.global_position
	Input.action_press("move_forward")
	Input.action_press("move_right")
	var diagonal_start: Vector3 = player.global_position
	await _wait_physics_frames(12)
	var camera_position_during_motion := camera.global_position
	Input.action_release("move_forward")
	Input.action_release("move_right")
	var diagonal_motion: Vector3 = player.global_position - diagonal_start
	diagonal_motion.y = 0.0
	var expected_diagonal_distance := 6.0 * 12.0 / 60.0
	if absf(diagonal_motion.length() - expected_diagonal_distance) > 0.2:
		_fail("camera-relative diagonal movement must remain normalized at 6.0m/s (distance=%0.3f expected=%0.3f)" % [diagonal_motion.length(), expected_diagonal_distance])
		_finish(1)
		return
	var camera_forward := -camera.global_basis.z
	camera_forward.y = 0.0
	var camera_right := camera.global_basis.x
	camera_right.y = 0.0
	var expected_diagonal := (camera_forward.normalized() + camera_right.normalized()).normalized()
	if diagonal_motion.normalized().dot(expected_diagonal) < 0.94:
		_fail("WASD movement must follow the camera's horizontal basis")
		_finish(1)
		return
	if camera_position_before.distance_to(camera_position_during_motion) < 0.1:
		_fail("camera position should follow the moving player while retaining its fixed basis")
		_finish(1)
		return
	await _wait_physics_frames(30)
	var settled_target := player.global_position + Vector3.UP * 0.75
	if (camera.global_position - settled_target).distance_to(expected_camera_offset) > 0.1:
		_fail("camera should settle at the shared overhead offset after the player stops")
		_finish(1)
		return

	var original_zoom := camera.size
	var wheel_event := InputEventMouseButton.new()
	wheel_event.button_index = MOUSE_BUTTON_WHEEL_UP
	wheel_event.pressed = true
	main.call("_unhandled_input", wheel_event)
	if not is_equal_approx(camera.size, original_zoom - 2.0):
		_fail("mouse wheel should adjust orthographic zoom")
		_finish(1)
		return
	main.call("_adjust_camera_zoom", -1000.0)
	if not is_equal_approx(camera.size, 12.0):
		_fail("camera zoom must clamp at its minimum")
		_finish(1)
		return
	main.call("_adjust_camera_zoom", 1000.0)
	if not is_equal_approx(camera.size, 36.0):
		_fail("camera zoom must clamp at its maximum")
		_finish(1)
		return

	player.global_position = Vector3(9.0, 0.0, -12.0)
	await _wait_physics_frames(2)
	Input.action_press("move_right")
	await _wait_physics_frames(75)
	Input.action_release("move_right")
	if player.global_position.x > 12.0 or not player.is_on_wall():
		_fail("CharacterBody3D should collide with the tree obstruction")
		_finish(1)
		return

	player.global_position = Vector3(30.0, 0.0, 0.0)
	await _wait_physics_frames(2)
	Input.action_press("move_right")
	await _wait_physics_frames(90)
	Input.action_release("move_right")
	if player.global_position.x > 31.1 or player.global_position.y < -0.1:
		_fail("collision boundary must keep the player inside and on the field")
		_finish(1)
		return

	player.global_position = Vector3(-10.0, 0.0, 10.0)
	tank.global_position = Vector3(-6.0, 0.0, 10.0)
	await _wait_physics_frames(2)
	var clear_query: Dictionary = main.call("query_line_of_sight", "player", "tank", 6.0)
	if not clear_query.get("can_target", false) or clear_query.get("line_of_sight") != "clear":
		_fail("unobstructed Godot physics ray should reach the core query as clear")
		_finish(1)
		return

	player.global_position = Vector3(-4.0, 0.0, 0.0)
	tank.global_position = Vector3(8.0, 0.0, 0.0)
	await _wait_physics_frames(2)
	var blocked_query: Dictionary = main.call("query_line_of_sight", "player", "tank", 14.0)
	if blocked_query.get("can_target", true) or blocked_query.get("line_of_sight") != "blocked":
		_fail("ruin wall must block the Godot physics ray and core target query")
		_finish(1)
		return
	var combat_los: PackedInt64Array = main.call("_collect_combat_los")
	if combat_los.size() != 60:
		_fail("each logical tick must provide 20 directed LOS pairs for the five demo entities")
		_finish(1)
		return

	player.global_position = Vector3(7.0, 0.0, 0.0)
	tank.global_position = Vector3(-7.0, 0.0, 0.0)
	await _wait_physics_frames(18)
	var tank_agent := tank.get_node("NavigationAgent3D") as NavigationAgent3D
	var path: PackedVector3Array = tank_agent.get_current_navigation_path()
	if path.size() < 3 or not tank_agent.is_target_reachable():
		_fail("tank should have a reachable navigation path around the ruin wall")
		_finish(1)
		return
	var route_length := 0.0
	var wall_detour := false
	for index in range(1, path.size()):
		route_length += path[index - 1].distance_to(path[index])
		if absf(path[index].z) > 6.0:
			wall_detour = true
	if not wall_detour or route_length < 14.0:
		_fail("NavigationAgent path must go around the baked ruin collision geometry (length=%0.2f points=%s)" % [route_length, str(path)])
		_finish(1)
		return

	var initial_target_updates: int = main.get("target_update_counts")["tank"]
	var minimum_party_separation := INF
	for _frame in range(360):
		await physics_frame
		var party_positions: Array[Vector3] = [player.global_position, tank.global_position, melee.global_position, mage.global_position]
		for first_index in range(party_positions.size()):
			for second_index in range(first_index + 1, party_positions.size()):
				minimum_party_separation = minf(minimum_party_separation, party_positions[first_index].distance_to(party_positions[second_index]))
		if absf(tank.global_position.x - 2.4) < 1.25 and absf(tank.global_position.z) < 6.0:
			_fail("tank body crossed through the ruin wall instead of following its nav path")
			_finish(1)
			return
	var follow_destinations := _npc_action_destinations(core)
	if not follow_destinations.has("tank"):
		_fail("core Follow order should expose a Tank formation destination")
		_finish(1)
		return
	var follow_target: Vector3 = follow_destinations["tank"]
	if tank.global_position.distance_to(follow_target) > 1.8:
		var collisions: Array[String] = []
		for collision_index in range(tank.get_slide_collision_count()):
			var collision := tank.get_slide_collision(collision_index)
			collisions.append("%s normal=%s" % [str(collision.get_collider()), str(collision.get_normal())])
		_fail("tank should stop within the follow distance of its distinct target offset (position=%s target=%s velocity=%s last_motion=%s status=%s reachable=%s wall=%s collisions=%s path=%s)" % [str(tank.global_position), str(follow_target), str(tank.velocity), str(tank.get_last_motion()), str(main.get("follower_status")["tank"]), str(tank_agent.is_target_reachable()), str(tank.is_on_wall()), str(collisions), str(tank_agent.get_current_navigation_path())])
		_finish(1)
		return
	var target_updates: Dictionary = main.get("target_update_counts")
	var follower_targets: Array[Vector3] = [
		follow_destinations["tank"],
		follow_destinations["melee"],
		follow_destinations["mage"],
	]
	var follower_bodies: Array[CharacterBody3D] = [tank, melee, mage]
	for index in range(follower_bodies.size()):
		if follower_bodies[index].global_position.distance_to(follower_targets[index]) > 1.8:
			var body := follower_bodies[index]
			var agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
			var collisions: Array[String] = []
			for collision_index in range(body.get_slide_collision_count()):
				var collision := body.get_slide_collision(collision_index)
				collisions.append("%s normal=%s" % [str(collision.get_collider()), str(collision.get_normal())])
			_fail("all three companions should reach their distinct formation offsets (index=%d position=%s target=%s velocity=%s status=%s reachable=%s wall=%s collisions=%s path=%s)" % [index, str(body.global_position), str(follower_targets[index]), str(body.velocity), str(main.get("follower_status")), str(agent.is_target_reachable()), str(body.is_on_wall()), str(collisions), str(agent.get_current_navigation_path())])
			_finish(1)
			return
		for other_index in range(index + 1, follower_bodies.size()):
			if follower_targets[index].distance_to(follower_targets[other_index]) < 1.0:
				_fail("companion follow offsets should remain distinct")
				_finish(1)
				return
			if follower_bodies[index].global_position.distance_to(follower_bodies[other_index].global_position) < 0.7:
				_fail("companion collision bodies should not overlap")
				_finish(1)
				return
	if minimum_party_separation < 0.7:
		_fail("moving party members should preserve personal space during nav following (min=%0.2f)" % minimum_party_separation)
		_finish(1)
		return
	var steady_target_updates: Dictionary = target_updates.duplicate()
	await _wait_physics_frames(30)
	target_updates = main.get("target_update_counts")
	for role in ["tank", "melee_dps", "magic_dps"]:
		if target_updates[role] != steady_target_updates[role]:
			_fail("stationary follow targets must not trigger a path request every tick")
			_finish(1)
			return
	if int(steady_target_updates["tank"]) - initial_target_updates > 2:
		_fail("tank path requests should be throttled while its target moves")
		_finish(1)
		return

	player.global_position = Vector3(40.0, 0.0, 40.0)
	tank.global_position = Vector3(28.0, 0.0, 28.0)
	await _wait_physics_frames(12)
	if tank_agent.is_target_reachable():
		_fail("target outside the walkable boundary must be reported unreachable")
		_finish(1)
		return
	var stopped_at: Vector3 = tank.global_position
	await _wait_physics_frames(30)
	if tank.global_position.distance_to(stopped_at) > 0.2:
		_fail("unreachable companion targets should stop movement")
		_finish(1)
		return

	if not _positions_match_core(main, core):
		_fail("all resolved party positions must match core after movement")
		_finish(1)
		return
	var view: Dictionary = core.call("perception_view")
	var tank_observation := _role_observation(view, "tank")
	if tank_observation.has("current_hp") or tank_observation.has("maximum_hp"):
		_fail("movement must not restore exact HP fields in the untrained perception view")
		_finish(1)
		return

	var sense_button := main.get_node("HUD/Layout/PracticePanel/Content/Items/SenseButton") as Button
	sense_button.pressed.emit()
	if sense_button.focus_mode != Control.FOCUS_NONE or main.get_viewport().gui_get_focus_owner() != null:
		_fail("HUD buttons must release focus so keyboard movement remains available")
		_finish(1)
		return
	var focus_start: Vector3 = player.global_position
	Input.action_press("move_forward")
	await _wait_physics_frames(10)
	Input.action_release("move_forward")
	if player.global_position.distance_to(focus_start) < 0.3:
		_fail("WASD should move after using a HUD button")
		_finish(1)
		return

	main.call("_choose_target", "training_enemy")
	if int(main.get("selected_entity_id")) != int(main.get("entity_ids_by_role")["training_enemy"]):
		_fail("enemy target selection should update the active EntityId")
		_finish(1)
		return
	player.global_position = Vector3(-12.0, 0.0, -12.0)
	tank.global_position = Vector3(-10.0, 0.0, -12.0)
	training_enemy.global_position = Vector3(-8.0, 0.0, -12.0)
	await _wait_physics_frames(3)
	main.call("_choose_target", "training_enemy")
	main.call("_submit_skill", "magic_bolt")
	var player_id: int = int(main.get("entity_ids_by_role")["player"])
	var cast_started := false
	for _frame in range(6):
		await physics_frame
		if not core.call("combat_status", player_id).get("cast", {}).is_empty():
			cast_started = true
			break
	if not cast_started:
		_fail("real scene LOS should allow a combat cast at the nearby training enemy")
		_finish(1)
		return
	var player_mp_before: int = int(core.call("combat_status", player_id).get("current_mp", -1))
	for _frame in range(66):
		await physics_frame
	if not core.call("combat_status", player_id).get("cast", {}).is_empty():
		_fail("20Hz cast should complete after its configured duration")
		_finish(1)
		return
	if int(core.call("combat_status", player_id).get("current_mp", -1)) != player_mp_before - 5:
		_fail("completed real scene cast should consume configured MP")
		_finish(1)
		return
	var training_view := _role_observation(core.call("perception_view"), "training_enemy")
	if training_view.has("current_hp") or training_view.get("health_mode") == "exact":
		_fail("training enemy exact HP should remain hidden before Precise")
		_finish(1)
		return
	for _frame in range(66):
		await physics_frame
		if int(core.call("combat_status", player_id).get("recovery_remaining_ticks", 0)) == 0:
			break

	main.call("_choose_target", "training_enemy")
	if not core.call("queue_skill_at_rank", player_id, player_id, "al_incagi", 1):
		_fail("Increase AGI movement interruption should queue through the normal core request path")
		_finish(1)
		return
	var movement_test_cast_started := false
	for _frame in range(6):
		await physics_frame
		if not core.call("combat_status", player_id).get("cast", {}).is_empty():
			movement_test_cast_started = true
			break
	if not movement_test_cast_started:
		_fail("Increase AGI cast should begin before the movement interruption check")
		_finish(1)
		return
	var mana_before_move: int = int(core.call("combat_status", player_id).get("current_mp", -1))
	var health_before_move: int = int(_role_observation(core.call("perception_view"), "player").get("current_hp", -1))
	player.global_position.x += 0.2
	for _frame in range(6):
		await physics_frame
	var move_cancel_status: Dictionary = core.call("combat_status", player_id)
	var health_after_move: int = int(_role_observation(core.call("perception_view"), "player").get("current_hp", -1))
	if move_cancel_status.get("cast", {}).is_empty() or int(move_cancel_status.get("current_mp", -1)) != mana_before_move or health_after_move != health_before_move:
		_fail("movement during a non-interrupting Increase AGI cast should preserve cast and HP/MP until resolve")
		_finish(1)
		return

	core.call("reset_training")
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton").pressed.emit()
	if not core.call("combat_session_summary").get("active", false):
		_fail("the real HUD start button should begin the core combat session")
		_finish(1)
		return
	for _hit in range(12):
		main.get_node("HUD/Layout/PracticePanel/Content/Items/PracticeDamageButton").pressed.emit()
	var ko_los: PackedInt64Array = main.call("_collect_combat_los")
	if main.call("_advance_core_combat_tick") < 0:
		_fail("training damage should KO the tank in the real scene")
		_finish(1)
		return
	main.call("_refresh_hud")
	var tank_visual := tank.get_node("ProfessionBody/ModelPose") as Node3D
	var tank_label := tank.get_node("RoleLabel") as Label3D
	if core.call("combat_report").size() != 0 or core.call("combat_session_summary").get("active", false) != true:
		_fail("the real scene must hide actor detail while its report is in progress")
		_finish(1)
		return
	if not main.get("knocked_out_roles").has("tank") or not is_equal_approx(tank_visual.rotation.z, PI / 2.0) or not tank_label.text.contains("KO"):
		_fail("the tank body should be visibly marked as knocked out")
		_finish(1)
		return
	tank.velocity = Vector3(4.0, 0.0, -3.0)
	main.call("_move_followers", 0.2)
	if not is_zero_approx(tank.velocity.x) or not is_zero_approx(tank.velocity.z) or not tank.is_on_floor():
		_fail("a knocked-out follower should stop horizontal movement and stay on the field")
		_finish(1)
		return
	main.call("_choose_target", "tank")
	var revive_key := InputEventKey.new()
	revive_key.keycode = KEY_U
	revive_key.pressed = true
	main.call("_unhandled_input", revive_key)
	if main.call("_advance_core_combat_tick") < 0:
		_fail("U should queue Resurrection for the selected KO target")
		_finish(1)
		return
	for _tick in range(60):
		if main.call("_advance_core_combat_tick") < 0:
			_fail("the real scene should complete the Resurrection cast")
			_finish(1)
			return
	main.call("_refresh_hud")
	if not _role_observation(core.call("perception_view"), "tank").get("alive", false):
		_fail("the selected KO tank should be revived through the real scene bridge")
		_finish(1)
		return
	if core.call("combat_report").size() != 0 or not tank.is_on_floor():
		_fail("revival should remain in the active scene without early report or floor loss")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/RetreatButton").pressed.emit()
	if main.call("_advance_core_combat_tick") < 0:
		_fail("the real HUD retreat should end the training session on the next tick")
		_finish(1)
		return
	main.call("_refresh_hud")
	var completed_report: Dictionary = core.call("combat_report")
	var session_label := main.get_node("HUD/Layout/CommandPanel/Content/StatusRow/CombatState") as Label
	if completed_report.get("outcome") != "retreat" or not session_label.text.contains("撤退"):
		_fail("completed real scene report should display the retreat result")
		_finish(1)
		return
	if core.call("npc_actions").size() != 4:
		_fail("finished session should restore four idle/follow NPC actions")
		_finish(1)
		return

	main.get_node("HUD/Layout/PracticePanel/Content/Items/ResetButton").pressed.emit()
	await _wait_physics_frames(4)
	if core.call("combat_report").size() != 0 or core.call("combat_session_summary").get("active", false):
		_fail("training reset should clear the prior report and session")
		_finish(1)
		return
	if core.call("npc_actions").size() != 4 or core.call("party_state").get("order") != "follow" or not _positions_match_core(main, core):
		_fail("training reset should restore the Follow roster and synchronize all five bodies")
		_finish(1)
		return
	if not _demo_spawn_positions_match(main):
		_fail("training reset should restore the party and enemy bodies to their demo positions")
		_finish(1)
		return
	var reset_view: Dictionary = core.call("perception_view")
	for _attempt in range(3):
		if reset_view.get("sense_level") == "precise":
			break
		core.call("advance_sense_stage")
		reset_view = core.call("perception_view")
	var enemy_at_start := _role_observation(reset_view, "training_enemy")
	var tank_at_start := _role_observation(reset_view, "tank")
	var player_at_start := _role_observation(reset_view, "player")
	if enemy_at_start.get("health_mode") != "exact" or int(enemy_at_start.get("current_hp", -1)) != 750 or int(tank_at_start.get("current_hp", -1)) != 180 or int(player_at_start.get("current_mp", -1)) != 100:
		_fail("reset should restore core-owned HP/MP and precise observations for the demo roster")
		_finish(1)
		return

	var tank_id: int = int(main.get("entity_ids_by_role")["tank"])
	var melee_id: int = int(main.get("entity_ids_by_role")["melee_dps"])
	var mage_id: int = int(main.get("entity_ids_by_role")["magic_dps"])
	var enemy_id: int = int(main.get("entity_ids_by_role")["training_enemy"])
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton").pressed.emit()
	if core.call("party_state").get("order") != "wait":
		_fail("precombat Wait should stop the Follow roster before placing the AoE fixture")
		_finish(1)
		return
	await _wait_physics_frames(2)
	player.global_position = Vector3(-7.0, player.global_position.y, 5.0)
	tank.global_position = Vector3(-8.0, tank.global_position.y, 5.0)
	melee.global_position = Vector3(-7.0, melee.global_position.y, 4.0)
	mage.global_position = Vector3(-8.0, mage.global_position.y, 4.0)
	training_enemy.global_position = Vector3(-7.0, training_enemy.global_position.y, 11.0)
	if not main.call("_commit_demo_positions"):
		_fail("clustered AoE fixture positions should synchronize into core")
		_finish(1)
		return
	var tank_start: Vector3 = tank.global_position
	var enemy_start: Vector3 = training_enemy.global_position
	main.call("_choose_target", "training_enemy")
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton").pressed.emit()
	if main.call("_advance_core_combat_tick") < 0:
		_fail("first clustered training tick should advance through the main scene core adapter")
		_finish(1)
		return
	if not core.call("combat_session_summary").get("active", false):
		_fail("real scene combat start should create the autonomous session")
		_finish(1)
		return
	if core.call("party_state").get("order") != "attack" or int(core.call("party_state").get("target_id", -1)) != enemy_id:
		_fail("F5 should begin an Attack order against the selected live enemy")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/RestButton").pressed.emit()
	if core.call("party_state").get("order") == "rest" or not str(main.get_node("HUD/Layout/CommandPanel/Content/TabHeader/MessagePreview").text).contains("休憩"):
		_fail("Rest should be rejected with a visible reason during combat")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton").pressed.emit()
	if not core.call("combat_session_summary").get("active", false) or core.call("party_state").get("order") != "wait":
		_fail("Wait during combat should be accepted without ending the session")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/FollowButton").pressed.emit()
	var npc_moved := false
	var enemy_moved := false
	var tank_attack_observed := false
	var melee_attack_observed := false
	var mage_attack_observed := false
	var enemy_attack_observed := false
	var enemy_damaged := false
	var tank_damaged := false
	var enemy_sweep_started := false
	var enemy_sweep_completed := false
	var enemy_sweep_started_tick := -1
	var enemy_sweep_completed_tick := -1
	var enemy_sweep_event_trace: Array[String] = []
	var warning_mesh_seen := false
	var npc_evasion_seen := false
	var npc_evasion_ticks := {}
	var area_damage_observed := false
	var area_damage_roles := {}
	var prior_party_hp := {}
	var initial_battle_view: Dictionary = core.call("perception_view")
	for role in ["player", "tank", "melee_dps", "magic_dps"]:
		prior_party_hp[role] = int(_role_observation(initial_battle_view, role).get("current_hp", -1))
	for _frame in range(420):
		await physics_frame
		var current_combat_tick := int(core.call("current_tick"))
		npc_moved = npc_moved or tank.global_position.distance_to(tank_start) > 0.75
		enemy_moved = enemy_moved or training_enemy.global_position.distance_to(enemy_start) > 0.75
		for event in core.call("diagnostic_combat_events"):
			if not event is Dictionary:
				continue
			var actor_id := int(event.get("actor", -1))
			var skill_id := str(event.get("skill_id", ""))
			var attack_kind := str(event.get("attack_kind", ""))
			var normal_attack: bool = event.get("kind") == "normal_attack" and attack_kind in ["hit", "critical_hit", "miss", "perfect_dodge"]
			var attack_target_id := int(event.get("target", -1))
			tank_attack_observed = tank_attack_observed or (normal_attack and actor_id == tank_id and attack_target_id == enemy_id)
			melee_attack_observed = melee_attack_observed or (normal_attack and actor_id == melee_id and attack_target_id == enemy_id)
			enemy_attack_observed = enemy_attack_observed or (normal_attack and actor_id == enemy_id and attack_target_id > 0)
			if actor_id == enemy_id and skill_id == "enemy_sweep":
				enemy_sweep_event_trace.append("%s@%d:%s" % [str(event.get("kind", "unknown")), current_combat_tick, str(event.get("reason", ""))])
			enemy_sweep_started = enemy_sweep_started or (event.get("kind") == "cast_started" and actor_id == enemy_id and skill_id == "enemy_sweep")
			if event.get("kind") == "cast_started" and actor_id == enemy_id and skill_id == "enemy_sweep" and enemy_sweep_started_tick < 0:
				enemy_sweep_started_tick = current_combat_tick
			if event.get("kind") != "cast_completed":
				continue
			if actor_id == enemy_id and skill_id == "enemy_sweep":
				enemy_sweep_completed = true
				enemy_sweep_completed_tick = current_combat_tick
				var impact_view: Dictionary = core.call("perception_view")
				for role in ["player", "tank", "melee_dps", "magic_dps"]:
					var impact_hp := int(_role_observation(impact_view, role).get("current_hp", -1))
					if int(prior_party_hp.get(role, -1)) - impact_hp == 24:
						area_damage_observed = true
						area_damage_roles[role] = true
			mage_attack_observed = mage_attack_observed or (actor_id == mage_id and skill_id == "magic_bolt")
		warning_mesh_seen = warning_mesh_seen or not main.get("telegraph_nodes").is_empty()
		for action in core.call("npc_actions"):
			if action is Dictionary and action.get("movement_kind") == "evade":
				npc_evasion_seen = true
				var evader_id := int(action.get("actor_id", -1))
				if not npc_evasion_ticks.has(evader_id):
					npc_evasion_ticks[evader_id] = current_combat_tick
		var battle_view: Dictionary = core.call("perception_view")
		var current_tank := _role_observation(battle_view, "tank")
		var current_enemy := _role_observation(battle_view, "training_enemy")
		for role in ["player", "tank", "melee_dps", "magic_dps"]:
			prior_party_hp[role] = int(_role_observation(battle_view, role).get("current_hp", -1))
		tank_damaged = current_tank.get("health_mode") == "exact" and int(current_tank.get("current_hp", 180)) < 180
		enemy_damaged = current_enemy.get("health_mode") == "exact" and int(current_enemy.get("current_hp", 750)) < 750
		if npc_moved and enemy_moved and tank_attack_observed and melee_attack_observed and mage_attack_observed and enemy_attack_observed and tank_damaged and enemy_damaged and enemy_sweep_started and enemy_sweep_completed and warning_mesh_seen and npc_evasion_seen and area_damage_observed:
			break
	if not npc_moved or not enemy_moved or not tank_attack_observed or not melee_attack_observed or not mage_attack_observed or not enemy_attack_observed or not tank_damaged or not enemy_damaged or not enemy_sweep_started or not enemy_sweep_completed or not warning_mesh_seen or not npc_evasion_seen or not area_damage_observed:
		_fail("main scene AI should use core position/area logic, normal attacks and special skills (tick=%d sweep_ticks=%d/%d sweep_events=%s tank_move=%s enemy_move=%s tank_normal=%s melee_normal=%s mage_bolt=%s enemy_normal=%s tank_damaged=%s enemy_damaged=%s sweep_start=%s sweep_complete=%s warning_mesh=%s evade=%s area_hit=%s actions=%s spatial=%s)" % [int(core.call("current_tick")), enemy_sweep_started_tick, enemy_sweep_completed_tick, str(enemy_sweep_event_trace), str(npc_moved), str(enemy_moved), str(tank_attack_observed), str(melee_attack_observed), str(mage_attack_observed), str(enemy_attack_observed), str(tank_damaged), str(enemy_damaged), str(enemy_sweep_started), str(enemy_sweep_completed), str(warning_mesh_seen), str(npc_evasion_seen), str(area_damage_observed), str(core.call("npc_actions")), _spatial_candidate_summary(main)])
		_finish(1)
		return
	if enemy_sweep_started_tick < 0 or enemy_sweep_completed_tick < 0:
		_fail("the real scene should record the logical ticks for the shape warning and its impact")
		_finish(1)
		return
	var minimum_profile_reaction_ticks := {"tank": 3, "melee_dps": 5, "magic_dps": 4}
	var evader_roles := {}
	var evaded_before_impact := false
	for evader_id in npc_evasion_ticks:
		var evader_role := str(main.call("_role_for_entity_id", int(evader_id)))
		if not minimum_profile_reaction_ticks.has(evader_role):
			continue
		evader_roles[evader_role] = true
		var reaction_delay := int(npc_evasion_ticks[evader_id]) - enemy_sweep_started_tick
		if reaction_delay < int(minimum_profile_reaction_ticks[evader_role]):
			_fail("%s should respect its configured reaction delay before evading (ticks=%d minimum=%d)" % [evader_role, reaction_delay, minimum_profile_reaction_ticks[evader_role]])
			_finish(1)
			return
		if int(npc_evasion_ticks[evader_id]) < enemy_sweep_completed_tick and not area_damage_roles.has(evader_role):
			evaded_before_impact = true
	var non_evader_hit := false
	for damaged_role in area_damage_roles:
		if damaged_role == "player" or not evader_roles.has(damaged_role):
			non_evader_hit = true
	if not evaded_before_impact or not non_evader_hit:
		_fail("profile reaction should produce both an evading NPC that avoids the AoE and an exposed target hit (evaded=%s hit_roles=%s reaction_ticks=%s)" % [str(evaded_before_impact), str(area_damage_roles), str(npc_evasion_ticks)])
		_finish(1)
		return
	if not _positions_match_core(main, core):
		_fail("combat movement should synchronize all party and enemy positions to core")
		_finish(1)
		return
	var live_los: PackedInt64Array = main.call("_collect_combat_los")
	if live_los.size() != 60:
		_fail("autonomous tick should receive current directed LOS for all five bodies")
		_finish(1)
		return
	var current_npcs: Array = core.call("npc_actions")
	var tank_ai := _npc_action_for_actor(core, tank_id)
	var enemy_ai := _npc_action_for_actor(core, enemy_id)
	if current_npcs.size() != 4 or tank_ai.is_empty() or enemy_ai.is_empty() or str(tank_ai.get("reason", "")).is_empty():
		_fail("HUD bridge should expose NPC actions with observable reasons and targets")
		_finish(1)
		return

	var tank_hp_before: int = int(_role_observation(core.call("perception_view"), "tank").get("current_hp", -1))
	var support_mp_before: int = int(core.call("combat_status", player_id).get("current_mp", -1))
	main.call("_choose_target", "tank")
	main.call("_submit_skill", "quick_heal")
	var player_heal_observed := false
	for _frame in range(12):
		await physics_frame
		for event in core.call("diagnostic_combat_events"):
			if event is Dictionary and event.get("kind") == "cast_completed" and int(event.get("actor", -1)) == player_id and event.get("skill_id") == "quick_heal":
				player_heal_observed = true
		if player_heal_observed:
			break
	var player_mp_after: int = int(core.call("combat_status", player_id).get("current_mp", -1))
	if not player_heal_observed or player_mp_after != support_mp_before - 12:
		_fail("player quick heal should use the normal request path and consume core MP")
		_finish(1)
		return
	if int(_role_observation(core.call("perception_view"), "tank").get("current_hp", tank_hp_before)) <= 0:
		_fail("healed tank should remain alive in the autonomous encounter")
		_finish(1)
		return

	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/RetreatButton").pressed.emit()
	for _frame in range(12):
		if not core.call("combat_session_summary").get("active", false):
			break
		await physics_frame
	if core.call("combat_session_summary").get("active", false):
		_fail("retreat should stop the autonomous session on the next logical tick")
		_finish(1)
		return
	var ai_after_retreat := _npc_action_for_actor(core, enemy_id)
	var allies_after_retreat := _npc_action_for_actor(core, tank_id)
	var enemy_stop_position: Vector3 = training_enemy.global_position
	await _wait_physics_frames(30)
	if ai_after_retreat.get("movement_kind") != "stop" or allies_after_retreat.get("movement_kind") != "follow" or training_enemy.global_position.distance_to(enemy_stop_position) > 0.3:
		_fail("retreated enemy should stop while allies resume following")
		_finish(1)
		return
	if not _positions_match_core(main, core):
		_fail("post-retreat party and enemy physics positions should remain synchronized")
		_finish(1)
		return
	var supported_report: Dictionary = core.call("combat_report")
	var healer_report_found := false
	for actor_report in supported_report.get("actors", []):
		if actor_report is Dictionary and int(actor_report.get("actor_id", -1)) == player_id and int(actor_report.get("healing_effective", 0)) > 0:
			healer_report_found = true
	if supported_report.get("outcome") != "retreat" or not healer_report_found:
		_fail("post-retreat report should retain the normal-path player healing result")
		_finish(1)
		return

	main.get_node("HUD/Layout/PracticePanel/Content/Items/ResetButton").pressed.emit()
	await _wait_physics_frames(4)
	if core.call("combat_report").size() != 0 or core.call("npc_actions").size() != 4 or core.call("party_state").get("order") != "follow" or not _positions_match_core(main, core):
		_fail("reset should clear battle data and restore the Follow roster and synchronized positions")
		_finish(1)
		return
	if not _demo_spawn_positions_match(main):
		_fail("re-battle reset should restore the original five demo positions")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton").pressed.emit()
	await _wait_physics_frames(6)
	if not core.call("combat_session_summary").get("active", false) or core.call("npc_actions").size() != 4:
		_fail("reset training scene should support starting a second autonomous combat")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/RetreatButton").pressed.emit()
	await _wait_physics_frames(6)
	if core.call("combat_session_summary").get("active", false) or core.call("combat_report").get("outcome") != "retreat":
		_fail("second battle should stop cleanly after retreat")
		_finish(1)
		return
	main.get_node("HUD/Layout/PracticePanel/Content/Items/ResetButton").pressed.emit()
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton").pressed.emit()
	if core.call("party_state").get("order") != "wait":
		_fail("Wait HUD button should update the core party order")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/GatherButton").pressed.emit()
	var gather_action := _npc_action_for_actor(core, tank_id)
	if core.call("party_state").get("order") != "gather" or gather_action.get("movement_kind") != "reposition":
		_fail("Gather HUD button should request a core formation destination")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/HuntingRow/HuntingModes/CampButton").pressed.emit()
	if core.call("party_state").get("hunting_mode") != "camp":
		_fail("Camp HUD button should set the core hunting mode")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/HuntingRow/HuntingModes/MobileButton").pressed.emit()
	if core.call("party_state").get("hunting_mode") != "move_with_player":
		_fail("Mobile HUD button should set the core hunting mode")
		_finish(1)
		return
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/FollowButton").pressed.emit()
	main.call("_set_perception_axis", "hp", "precise")
	var hp_before_rest := int(_role_observation(core.call("perception_view"), "tank").get("current_hp", -1))
	if not core.call("queue_practice_damage") or main.call("_advance_core_combat_tick") < 0:
		_fail("main scene should route the training hit through the core before Rest")
		_finish(1)
		return
	var hp_after_damage := int(_role_observation(core.call("perception_view"), "tank").get("current_hp", -1))
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/Orders/RestButton").pressed.emit()
	for _tick in range(20):
		if main.call("_advance_core_combat_tick") < 0:
			_fail("Rest should advance through the main scene core tick adapter")
			_finish(1)
			return
	var hp_after_rest := int(_role_observation(core.call("perception_view"), "tank").get("current_hp", -1))
	if hp_after_damage >= hp_before_rest or hp_after_rest <= hp_after_damage:
		_fail("Rest should regenerate an injured party member over core ticks")
		_finish(1)
		return
	main.get_node("HUD/Layout/PracticePanel/Content/Items/ResetButton").pressed.emit()
	await _wait_physics_frames(3)
	if not core.call("queue_skill_at_rank", player_id, player_id, "al_incagi", 1):
		_fail("practice request should queue Increase AGI on the player for field movement verification")
		_finish(1)
		return
	for _tick in range(21):
		if main.call("_advance_core_combat_tick") < 0:
			_fail("Increase AGI player cast should advance through the main scene adapter")
			_finish(1)
			return
	await _wait_physics_frames(2)
	var player_status := _status_by_id(core.call("perception_view").get("self_statuses", []), "increase_agi")
	var player_agent := player.get_node("NavigationAgent3D") as NavigationAgent3D
	var player_projected_speed := _movement_speed_for_actor(core, player_id)
	if player_status.is_empty() or int(player_status.get("remaining_ticks", 0)) <= 0:
		_fail("player self status should expose the active Increase AGI and its remaining time")
		_finish(1)
		return
	if player_projected_speed <= 0.0 or not is_equal_approx(player_agent.max_speed, player_projected_speed) or not is_equal_approx(player_agent.max_speed, 8.0):
		_fail("player NavigationAgent should use core's active Increase AGI speed projection")
		_finish(1)
		return
	var player_position_before_buff_move := player.global_position
	main.call("_move_follower_body", player, Vector3.RIGHT, 0.05)
	var player_actual_speed := Vector2(player.velocity.x, player.velocity.z).length()
	var player_horizontal_travel := Vector2(player.global_position.x - player_position_before_buff_move.x, player.global_position.z - player_position_before_buff_move.z).length()
	if not is_equal_approx(player_actual_speed, player_projected_speed) or player_horizontal_travel <= 0.1:
		_fail("player CharacterBody movement should use the core projected Increase AGI speed")
		_finish(1)
		return
	var status_icon := SkillIconRegistry.status_icon("increase_agi", "beneficial")
	var status_tooltip := SkillIconRegistry.status_tooltip(player_status, "precise")
	if status_icon == null or not status_tooltip.contains("残り"):
		_fail("Increase AGI should use its named status icon and display precise remaining time")
		_finish(1)
		return
	for _tick in range(20):
		if main.call("_advance_core_combat_tick") < 0:
			_fail("party recovery should advance before the NPC Increase AGI cast")
			_finish(1)
			return
	if not core.call("queue_skill_at_rank", player_id, tank_id, "al_incagi", 1):
		_fail("practice request should queue Increase AGI on a party NPC")
		_finish(1)
		return
	var tank_base_projected_speed := tank_agent.max_speed
	for _tick in range(21):
		if main.call("_advance_core_combat_tick") < 0:
			_fail("Increase AGI NPC cast should advance through the main scene adapter")
			_finish(1)
			return
	await _wait_physics_frames(2)
	var tank_projected_speed := _movement_speed_for_actor(core, tank_id)
	if tank_projected_speed <= 0.0 or not is_equal_approx(tank_agent.max_speed, tank_projected_speed) or absf(tank_projected_speed - tank_base_projected_speed * 100.0 / 75.0) > 0.001:
		_fail("party NPC NavigationAgent should use core's active Increase AGI speed projection (base=%0.3f projected=%0.3f agent=%0.3f)" % [tank_base_projected_speed, tank_projected_speed, tank_agent.max_speed])
		_finish(1)
		return
	var tank_position_before_buff_move := tank.global_position
	main.call("_move_follower_body", tank, Vector3.RIGHT, 0.05)
	var tank_actual_speed := Vector2(tank.velocity.x, tank.velocity.z).length()
	var tank_horizontal_travel := Vector2(tank.global_position.x - tank_position_before_buff_move.x, tank.global_position.z - tank_position_before_buff_move.z).length()
	if not is_equal_approx(tank_actual_speed, tank_projected_speed) or tank_horizontal_travel <= 0.1:
		_fail("party NPC CharacterBody movement should use the core projected Increase AGI speed")
		_finish(1)
		return
	main.get_node("HUD/Layout/PracticePanel/Content/Items/ResetButton").pressed.emit()
	await _wait_physics_frames(2)
	if not is_equal_approx(player_agent.max_speed, 6.0) or not is_equal_approx(tank_agent.max_speed, tank_base_projected_speed):
		_fail("practice reset should clear temporary AGI movement modifiers on player and party NPC")
		_finish(1)
		return

	print("FIELD_VERIFY_OK scene=main party=4+enemy combat=20Hz nav=LOS+reposition+evade+cone-warning profile-reaction=delayed-and-compared AoE=evader-avoids/exposed-hit orders=follow/wait/gather/attack/retreat/rest hunting=camp/mobile KO-stop+revive+report+reset+rebattle=true collision=true camera=orthographic core_sync=true agi_status=icon+remaining+player+npc_actual_movement+reset min_party_separation=%0.2fm" % minimum_party_separation)
	_finish(0)


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _positions_match_core(main: Node, core: Object) -> bool:
	var roles := ["player", "tank", "melee_dps", "magic_dps", "training_enemy"]
	var nodes := [
		main.get_node("Player"),
		main.get_node("Tank"),
		main.get_node("MeleeDPS"),
		main.get_node("MagicDPS"),
		main.get_node("TrainingEnemy"),
	]
	var roster: Array = core.call("demo_entities")
	var positions: PackedVector3Array = core.call("demo_positions")
	if roster.size() != roles.size() or positions.size() != roles.size():
		return false
	for index in range(roles.size()):
		if roster[index].get("role") != roles[index]:
			return false
		if not nodes[index].global_position.is_equal_approx(positions[index]):
			return false
	return true


func _role_observation(view: Dictionary, role: String) -> Dictionary:
	for entity in view.get("entities", []):
		if entity is Dictionary and entity.get("role") == role:
			return entity
	return {}


func _npc_action_for_actor(core: Object, actor_id: int) -> Dictionary:
	for action in core.call("npc_actions"):
		if action is Dictionary and int(action.get("actor_id", -1)) == actor_id:
			return action
	return {}


func _npc_action_destinations(core: Object) -> Dictionary:
	var destinations := {}
	for action in core.call("npc_actions"):
		if action is Dictionary and action.get("destination") is Vector3:
			destinations[str(action.get("role", ""))] = action["destination"]
	return destinations


func _spatial_candidate_summary(main: Node) -> String:
	var spatial: Dictionary = main.call("_collect_npc_spatial_results")
	var ids: PackedInt64Array = spatial.get("ids", PackedInt64Array())
	var values: PackedFloat64Array = spatial.get("values", PackedFloat64Array())
	var role_ranges := {"tank": Vector2(1.0, 1.0), "melee_dps": Vector2(1.0, 1.0), "magic_dps": Vector2(6.0, 10.0), "training_enemy": Vector2(1.0, 1.0)}
	var groups := {}
	var nodes: Dictionary = main.get("party_nodes")
	for index in range(0, ids.size(), 4):
		var actor_role := str(main.call("_role_for_entity_id", int(ids[index])))
		if not role_ranges.has(actor_role):
			continue
		var target_role := str(main.call("_role_for_entity_id", int(ids[index + 1])))
		var target_body := nodes.get(target_role) as Node3D
		if target_body == null:
			continue
		var candidate := Vector3(values[index], values[index + 1], values[index + 2])
		var distance := candidate.distance_to(target_body.global_position)
		var counts: Dictionary = groups.get(actor_role, {"reachable_clear": 0, "in_range": 0})
		if int(ids[index + 2]) == 1 and int(ids[index + 3]) == 0:
			counts["reachable_clear"] += 1
			var band: Vector2 = role_ranges[actor_role]
			if distance >= band.x and distance <= band.y:
				counts["in_range"] += 1
		groups[actor_role] = counts
	return str(groups)


func _demo_spawn_positions_match(main: Node) -> bool:
	var expected: Array[Vector3] = [
		Vector3(-7.0, 0.0, 3.0),
		Vector3(-9.0, 0.0, 3.0),
		Vector3(-8.0, 0.0, 5.0),
		Vector3(-6.0, 0.0, 5.0),
		Vector3(-7.0, 0.0, 11.0),
	]
	var nodes: Array[Node3D] = [
		main.get_node("Player"),
		main.get_node("Tank"),
		main.get_node("MeleeDPS"),
		main.get_node("MagicDPS"),
		main.get_node("TrainingEnemy"),
	]
	for index in range(expected.size()):
		if not nodes[index].global_position.is_equal_approx(expected[index]):
			return false
	return true


func _movement_speed_for_actor(core: Object, actor_id: int) -> float:
	for projection in core.call("field_actor_projections"):
		if projection is Dictionary and int(projection.get("id", -1)) == actor_id:
			return float(projection.get("movement_speed", 0.0))
	return 0.0


func _status_by_id(statuses: Array, status_id: String) -> Dictionary:
	for status in statuses:
		if status is Dictionary and str(status.get("id", "")) == status_id:
			return status
	return {}


func _fail(message: String) -> void:
	failures.append(message)
	push_error("FIELD_VERIFY_FAILED: " + message)
