extends SceneTree

const MAX_VERIFICATION_FRAMES := 1800

var verification_finished := false
var failures: Array[String] = []
var scene_under_test: Node


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_teleport")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("teleport verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_teleport() -> void:
	print("TELEPORT_VERIFY_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	scene_under_test = main
	root.add_child(main)
	if not await _wait_for_navigation(main):
		_fail("forest NavigationServer map did not become ready")
		_finish(1)
		return
	if not main.call("_enable_training_fixture_for_verification"):
		_fail("the explicit practice fixture did not initialize")
		_finish(1)
		return
	await physics_frame
	var core: Object = main.get("core")
	var hud := main.get_node("HUD") as CanvasLayer
	var player := main.get_node("Player") as CharacterBody3D
	var teleport_button := hud.get_node("Layout/CommandPanel/Content/UtilityRow/TeleportButton") as Button
	if core == null or not is_instance_valid(player):
		_fail("core or player body is unavailable")
		_finish(1)
		return
	var player_id := int(core.call("party_entities")[0].get("id", -1))
	var state: Dictionary = core.call("world_transfer_state")
	if str(state.get("map_id", "")) != "practice":
		_fail("the practice scene did not expose its own map identity")
		_finish(1)
		return
	if not bool(core.call("ensure_world_save_point", "practice", player.global_position.x, player.global_position.y, player.global_position.z)):
		_fail("the practice map save point could not be initialized")
		_finish(1)
		return
	var teleport: Dictionary = {}
	for presentation in core.call("skill_presentations"):
		if presentation is Dictionary and str(presentation.get("id", "")) == "al_teleport":
			teleport = presentation
			break
	if teleport.is_empty() or not teleport_button.visible:
		_fail("Teleport typed projection and utility button are not available")
		_finish(1)
		return
	var choices: Dictionary = teleport.get("world_transfer", {})
	if choices.get("rank_1_destinations") != PackedStringArray(["random"]) or choices.get("rank_2_destinations") != PackedStringArray(["random", "save_point"]):
		_fail("Teleport rank destination projection is incorrect")
		_finish(1)
		return

	var original_position := player.global_position
	var selected_before := int(main.get("selected_entity_id"))
	var mp_before := int(core.call("combat_status", player_id).get("current_mp", -1))
	main.call("_submit_skill", "al_teleport", 1)
	var menu := main.get("teleport_menu") as PopupMenu
	if menu == null or menu.item_count != 1 or str(menu.get_item_metadata(0)) != "random":
		_fail("rank 1 Teleport menu must contain only Random")
		_finish(1)
		return
	main.call("_on_teleport_destination_selected", 0)
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("rank 1 random transfer tick failed: %s" % str(core.call("last_error")))
		_finish(1)
		return
	var rank_one_mp := int(core.call("combat_status", player_id).get("current_mp", -1))
	var navigation_map: RID = main.get_world_3d().navigation_map
	var nearest_navigation_point := NavigationServer3D.map_get_closest_point(navigation_map, player.global_position)
	if player.global_position.distance_to(nearest_navigation_point) > 0.2 or mp_before - rank_one_mp != 10:
		_fail("rank 1 random Teleport did not land on a clear NavMesh point and spend 10 SP")
		_finish(1)
		return
	if int(main.get("selected_entity_id")) != selected_before or core.call("party_entities").size() != 4:
		_fail("same-map transfer changed selection or party identity")
		_finish(1)
		return

	main.call("_submit_skill", "al_teleport", 2)
	if menu.item_count != 2 or str(menu.get_item_metadata(0)) != "random" or str(menu.get_item_metadata(1)) != "save_point":
		_fail("rank 2 Teleport menu must contain Random and Save Point")
		_finish(1)
		return
	main.call("_on_teleport_destination_selected", 1)
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("rank 2 save point transfer tick failed: %s" % str(core.call("last_error")))
		_finish(1)
		return
	var rank_two_mp := int(core.call("combat_status", player_id).get("current_mp", -1))
	if player.global_position.distance_to(original_position) > 0.1 or rank_one_mp - rank_two_mp != 9:
		_fail("rank 2 Save Point did not restore the start position and spend 9 SP")
		_finish(1)
		return
	var player_collision := player.get_node("CollisionShape3D") as CollisionShape3D
	var blocked_position := player.global_position
	var obstacle := StaticBody3D.new()
	obstacle.collision_layer = 1
	obstacle.collision_mask = 0
	var obstacle_collision := CollisionShape3D.new()
	var obstacle_box := BoxShape3D.new()
	obstacle_box.size = Vector3(2.0, 2.0, 2.0)
	obstacle_collision.shape = obstacle_box
	obstacle.add_child(obstacle_collision)
	main.add_child(obstacle)
	obstacle.global_position = player_collision.global_position
	await physics_frame
	if bool(main.call("_teleport_position_is_clear", player, blocked_position)):
		_fail("Teleport placement adapter accepted a collision-blocked destination")
		_finish(1)
		return
	obstacle.queue_free()
	await physics_frame

	var blocked_candidates := PackedVector3Array([Vector3(5.0, 0.0, 5.0)])
	if not bool(core.call("configure_world_map", "practice", true, false, false, false, false, false)):
		_fail("map no_teleport flag could not be applied")
		_finish(1)
		return
	var mp_before_block := int(core.call("combat_status", player_id).get("current_mp", -1))
	var position_before_block := player.global_position
	if not bool(core.call("queue_teleport", player_id, 1, "random", "practice", blocked_candidates, false)):
		_fail("typed no_teleport request did not queue for core rejection")
		_finish(1)
		return
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("no_teleport rejection tick failed")
		_finish(1)
		return
	var rejections: Array = core.call("combat_rejections")
	if rejections.is_empty() or str(rejections.back().get("reason", "")) != "teleport_forbidden":
		_fail("no_teleport was not projected as a typed rejection")
		_finish(1)
		return
	if int(core.call("combat_status", player_id).get("current_mp", -1)) != mp_before_block or player.global_position.distance_to(position_before_block) > 0.1:
		_fail("no_teleport rejection changed MP or player position")
		_finish(1)
		return

	print("TELEPORT_VERIFY_PASS rank1_random=true rank2_random_savepoint=true sp_costs=10,9 no_teleport_atomic=true selected_entity_preserved=true party_ids_preserved=true")
	_finish(0)


func _wait_for_navigation(main: Node) -> bool:
	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		return false
	for _frame in range(240):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			return true
	return false


func _fail(message: String) -> void:
	failures.append(message)
	push_error(message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	if is_instance_valid(scene_under_test):
		scene_under_test.free()
	if exit_code != 0:
		print("TELEPORT_VERIFY_FAIL count=%d" % failures.size())
		quit(exit_code)
	else:
		quit(0)
