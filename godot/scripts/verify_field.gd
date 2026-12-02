extends SceneTree

var failures: Array[String] = []
var verification_finished := false

const MAX_VERIFICATION_FRAMES := 1200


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

	var player := main.get_node_or_null("Player") as CharacterBody3D
	if player == null or not player is CharacterBody3D:
		_fail("main scene player must be a CharacterBody3D")
		_finish(1)
		return
	var tank := main.get_node_or_null("Tank") as CharacterBody3D
	var melee := main.get_node_or_null("MeleeDPS") as CharacterBody3D
	var mage := main.get_node_or_null("MagicDPS") as CharacterBody3D
	if tank == null or melee == null or mage == null:
		_fail("main scene must instantiate the full four-role party")
		_finish(1)
		return
	for body in [tank, melee, mage]:
		if body.get_node_or_null("NavigationAgent3D") == null:
			_fail("each companion needs a NavigationAgent3D")
			_finish(1)
			return

	var camera := main.get_node_or_null("Camera3D") as Camera3D
	if camera == null or camera.projection != Camera3D.PROJECTION_ORTHOGONAL:
		_fail("main scene must use an orthographic Camera3D")
		_finish(1)
		return

	for action in ["move_forward", "move_back", "move_left", "move_right", "zoom_in", "zoom_out"]:
		if not InputMap.has_action(action):
			_fail("InputMap action is missing: %s" % action)
			_finish(1)
			return

	var title := main.get_node_or_null("HUD/Panel/Rows/Title") as Label
	if title == null or not title.text.contains("Phase 2"):
		_fail("HUD title must identify Phase 2")
		_finish(1)
		return

	var core: Object = main.get("core")
	if core == null or core.call("party_entities").size() != 4:
		_fail("main scene must bind all four Rust EntityIds")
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

	var camera_offset_before: Vector3 = camera.global_position - player.global_position
	Input.action_press("move_forward")
	Input.action_press("move_right")
	var diagonal_start: Vector3 = player.global_position
	await _wait_physics_frames(12)
	Input.action_release("move_forward")
	Input.action_release("move_right")
	var diagonal_motion: Vector3 = player.global_position - diagonal_start
	diagonal_motion.y = 0.0
	if diagonal_motion.length() < 0.7 or diagonal_motion.length() > 1.05:
		_fail("camera-relative diagonal movement must be normalized")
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
	await _wait_physics_frames(30)
	var camera_offset_after: Vector3 = camera.global_position - player.global_position
	if camera_offset_before.distance_to(camera_offset_after) < 0.1:
		_fail("camera should smoothly follow the moving player")
		_finish(1)
		return

	var sense_button := main.get_node("HUD/Panel/Rows/Buttons/SenseButton") as Button
	sense_button.grab_focus()
	var focus_start: Vector3 = player.global_position
	Input.action_press("move_forward")
	await _wait_physics_frames(10)
	Input.action_release("move_forward")
	sense_button.release_focus()
	if player.global_position.distance_to(focus_start) > 0.15:
		_fail("focused HUD controls must suppress movement actions")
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
	var follow_target: Vector3 = main.call("_follow_target_position", "tank")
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
		main.call("_follow_target_position", "tank"),
		main.call("_follow_target_position", "melee_dps"),
		main.call("_follow_target_position", "magic_dps"),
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

	print("FIELD_VERIFY_OK scene=main party=4 collision=true nav=detour+follow+unreachable los=blocked+clear camera=orthographic input_map=true core_sync=true min_party_separation=%0.2fm" % minimum_party_separation)
	_finish(0)


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _positions_match_core(main: Node, core: Object) -> bool:
	var roles := ["player", "tank", "melee_dps", "magic_dps"]
	var nodes := [
		main.get_node("Player"),
		main.get_node("Tank"),
		main.get_node("MeleeDPS"),
		main.get_node("MagicDPS"),
	]
	var roster: Array = core.call("party_entities")
	var positions: PackedVector3Array = core.call("party_positions")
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


func _fail(message: String) -> void:
	failures.append(message)
	push_error("FIELD_VERIFY_FAILED: " + message)
