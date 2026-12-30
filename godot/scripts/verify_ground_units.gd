extends SceneTree

var verification_finished := false

const MAX_VERIFICATION_FRAMES := 1200


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_ground_units")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("ground unit verification exceeded %d fixed physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_ground_units() -> void:
	print("GROUND_UNIT_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	await _wait_physics_frames(10)
	var core: Object = main.get("core")
	var player := main.get("player") as Node3D
	var camera := main.get("camera") as Camera3D
	if core == null or player == null or camera == null:
		_fail("main scene core, player, and camera should initialize")
		_finish(1)
		return
	if not bool(core.call("enable_practice_fixture_access")):
		_fail("headless fixture access should enable the learned Pneuma skill")
		_finish(1)
		return
	main.call("_refresh_hud")
	var player_id := int(main.get("entity_ids_by_role").get("player", -1))
	var presentation: Dictionary = {}
	var presentations: Array = core.call("skill_presentations")
	for candidate in presentations:
		if candidate is Dictionary and str(candidate.get("id", "")) == "al_pneuma":
			presentation = candidate
			break
	if player_id < 0 or presentation.is_empty() or str(presentation.get("target_rule", "")) != "ground_position" or int(presentation.get("range_m", 0)) != 9:
		_fail("typed Pneuma ground targeting and range should reach the Godot projection")
		_finish(1)
		return

	main.call("_submit_skill", "al_pneuma", 1)
	if str(main.get("pending_ground_skill_id")) != "al_pneuma":
		_fail("using Pneuma should enter ground target mode")
		_finish(1)
		return
	var range_preview := main.find_child("GroundRangePreview", true, false) as MeshInstance3D
	if range_preview == null or not range_preview.visible:
		_fail("ground target mode should display the nine meter range preview")
		_finish(1)
		return
	var escape_event := InputEventKey.new()
	escape_event.pressed = true
	escape_event.keycode = KEY_ESCAPE
	main.call("_unhandled_input", escape_event)
	if not str(main.get("pending_ground_skill_id")).is_empty() or not core.call("ground_unit_projections").is_empty():
		_fail("canceling ground target mode should clear it without placing a unit")
		_finish(1)
		return

	var ground_world_position := Vector3(player.global_position.x + 0.4, 0.0, player.global_position.z + 0.25)
	var screen_position := camera.unproject_position(ground_world_position)
	var ground_query: Dictionary = main.call("_ground_position_query", screen_position)
	if ground_query.is_empty() or not bool(ground_query.get("valid_ground", false)) or int(ground_query.get("line_of_sight", 2)) != 0:
		_fail("projected floor point should provide valid ground and clear LOS facts")
		_finish(1)
		return
	main.call("_submit_skill", "al_pneuma", 1)
	main.call("_update_ground_target_preview", screen_position)
	var footprint_preview := main.find_child("GroundFootprintPreview", true, false) as MeshInstance3D
	if footprint_preview == null or not footprint_preview.visible:
		_fail("ground target mode should display the three by three cell footprint")
		_finish(1)
		return
	var ground_click := InputEventMouseButton.new()
	ground_click.button_index = MOUSE_BUTTON_LEFT
	ground_click.pressed = true
	ground_click.position = screen_position
	main.call("_unhandled_input", ground_click)
	if not str(main.get("pending_ground_skill_id")).is_empty():
		_fail("a ground click should submit the typed request and close target mode")
		_finish(1)
		return
	var tick_result := int(main.call("_advance_core_combat_tick"))
	if tick_result < 0:
		_fail("ground click should pass its adapter facts into the real main scene core tick")
		_finish(1)
		return
	var units: Array = core.call("ground_unit_projections")
	if units.size() != 1:
		_fail("real main scene click should create one core-owned ground unit")
		_finish(1)
		return
	main.call("_sync_ground_units")
	var unit: Dictionary = units[0]
	if int(unit.get("owner_id", -1)) != player_id or str(unit.get("skill_id", "")) != "al_pneuma" or int(unit.get("layout", 0)) != 1:
		_fail("Godot should render the canonical owner, skill, and layout projection")
		_finish(1)
		return
	var projected_node: MeshInstance3D = main.get("ground_unit_nodes").get(int(unit.get("id", -1))) as MeshInstance3D
	if projected_node == null or not is_instance_valid(projected_node):
		_fail("ground unit projection should create its field visual")
		_finish(1)
		return

	var mana_before := int(core.call("combat_status", player_id).get("current_mp", -1))
	main.call("_submit_skill", "al_pneuma", 1)
	main.call("_unhandled_input", ground_click)
	main.call("_advance_core_combat_tick")
	var rejections: Array = core.call("combat_rejections")
	if core.call("ground_unit_projections").size() != 1 or int(core.call("combat_status", player_id).get("current_mp", -1)) != mana_before or rejections.is_empty() or str(rejections[0].get("reason", "")) != "ground_unit_overlap":
		_fail("overlapping placement should reject before spending MP in the core")
		_finish(1)
		return

	print("GROUND_UNIT_VERIFY_OK main_scene=true targeting=true synthetic_escape=true synthetic_ground_click=true placement=true overlap_pre_mp=true")
	_finish(0)


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _fail(message: String) -> void:
	push_error("GROUND_UNIT_VERIFY_FAILED: " + message)


func _finish(exit_code: int) -> void:
	verification_finished = true
	call_deferred("quit", exit_code)
