extends SceneTree

var verification_finished := false

class SettingsStoreProbe:
	extends RefCounted

	var saved_path := ""
	var saved_settings: Dictionary = {}

	func save_settings(path: String, settings: Dictionary) -> bool:
		saved_path = path
		saved_settings = settings.duplicate(true)
		return true


func _init() -> void:
	call_deferred("_verify_main_scene")


func _verify_main_scene() -> void:
	print("PAUSE_VERIFY_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(5):
		await physics_frame
	var hud := main.get_node("HUD") as CanvasLayer
	var self_panel := hud.get_node("Layout/SelfPanel") as Control
	var party_panel := hud.get_node("Layout/PartyPanel") as Control
	var hotbar_panel := hud.get_node("Layout/HotbarPanel") as Control
	var command_panel := hud.get_node("Layout/CommandPanel") as Control
	var target_panel := hud.get_node("Layout/TargetPanel") as Control
	var practice_toggle := hud.get_node("Layout/CommandPanel/Content/UtilityRow/PracticeToggle") as Button
	var party_rows := hud.get_node("Layout/PartyPanel/Content/PartyRows") as VBoxContainer
	var skill_slots := hud.get_node("Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots") as GridContainer
	var pause_menu := hud.get_node("Layout/PauseMenu") as Control
	if main.get_node("PauseCoordinator").process_mode != Node.PROCESS_MODE_ALWAYS:
		_fail("the pause coordinator must remain active while the world root is paused")
		_finish(1)
		return
	if main.is_processing() or main.is_physics_processing() or main.is_processing_unhandled_input():
		_fail("the coordinator must delegate each main-scene callback once without a second engine-driven callback")
		_finish(1)
		return
	if party_rows.get_child_count() != 3 or skill_slots.get_child_count() != 14 or target_panel.visible:
		_fail("initial HUD should show three companions, fourteen centered skills, and no permanent target details")
		_finish(1)
		return
	if practice_toggle.visible or hud.get_node_or_null("Layout/SaveControls") != null or (hud.get_node("Layout/FirstRunHelp") as Control).visible:
		_fail("normal play should not show practice, floating save controls, or an automatic guide overlay")
		_finish(1)
		return
	if hotbar_panel.get_node_or_null("Content/SelfHealthRow") != null or hotbar_panel.get_node_or_null("Content/SelfManaRow") != null:
		_fail("self HP/MP should appear once in the upper-left panel")
		_finish(1)
		return
	for requested_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = requested_size
		await process_frame
		var width := float(requested_size.x)
		var height := float(requested_size.y)
		var self_rect := self_panel.get_global_rect()
		var party_rect := party_panel.get_global_rect()
		var hotbar_rect := hotbar_panel.get_global_rect()
		var command_rect := command_panel.get_global_rect()
		var target_rect := target_panel.get_global_rect()
		if not _inside_viewport(self_rect, width, height) or not _inside_viewport(party_rect, width, height) or not _inside_viewport(hotbar_rect, width, height) or not _inside_viewport(command_rect, width, height) or not _inside_viewport(target_rect, width, height):
			var command_rows := PackedStringArray()
			for row in command_panel.get_node("Content").get_children():
				command_rows.append("%s rect=%s min=%s" % [row.name, str((row as Control).get_global_rect()), str((row as Control).get_combined_minimum_size())])
			_fail("HUD regions should stay inside the %dx%d viewport: self=%s party=%s hotbar=%s command=%s target=%s viewport=%s rows=%s" % [requested_size.x, requested_size.y, str(self_rect), str(party_rect), str(hotbar_rect), str(command_rect), str(target_rect), str(main.get_viewport().get_visible_rect()), "; ".join(command_rows)])
			_finish(1)
			return
		if self_rect.intersects(hotbar_rect) or hotbar_rect.intersects(party_rect) or self_rect.intersects(command_rect) or hotbar_rect.intersects(command_rect) or party_rect.intersects(command_rect):
			_fail("self, skill, companion, and bottom action areas should not overlap at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		if requested_size == Vector2i(1024, 640):
			hud.call("_set_open_dock", "progression")
			await process_frame
			var progression_rect := (hud.get_node("Layout/ProgressionPanel") as Control).get_global_rect()
			var progression_panel := hud.get_node("Layout/ProgressionPanel") as Control
			var progression_backdrop := hud.find_child("ProgressionBackdrop", true, false) as Control
			if not _inside_viewport(progression_rect, width, height) or progression_rect.size.x < width * 0.82 or progression_rect.size.y < height * 0.82 or progression_rect.size.x > width * 0.88 or progression_rect.size.y > height * 0.88 or progression_panel.mouse_filter != Control.MOUSE_FILTER_STOP or progression_backdrop == null or not progression_backdrop.visible or progression_backdrop.mouse_filter != Control.MOUSE_FILTER_STOP:
				_fail("the centered 85 percent progression modal and input-blocking backdrop should fit the 1024x640 viewport: dock=%s self=%s party=%s hotbar=%s command=%s" % [str(progression_rect), str(self_rect), str(party_rect), str(hotbar_rect), str(command_rect)])
				_finish(1)
				return
			hud.call("_set_open_dock", "")
	var defaults: Dictionary = load("res://scripts/game_settings.gd").new().call("default_settings")
	var active_settings_before: Dictionary = (main.get("_active_settings") as Dictionary).duplicate(true)
	var original_settings_store: Object = main.get("_settings_store")
	var settings_probe := SettingsStoreProbe.new()
	main.set("_settings_store", settings_probe)
	var fullscreen_toggle := pause_menu.find_child("FullscreenToggle", true, false) as CheckButton
	var fps_option := pause_menu.find_child("FpsLimit", true, false) as OptionButton
	var follow_slider := pause_menu.find_child("CameraFollowRate", true, false) as HSlider
	var zoom_slider := pause_menu.find_child("ZoomSensitivity", true, false) as HSlider
	var hp_warning_slider := pause_menu.find_child("HpWarningThreshold", true, false) as HSlider
	var sfx_volume_slider := pause_menu.find_child("SfxVolume", true, false) as HSlider
	var sfx_muted_toggle := pause_menu.find_child("SfxMuted", true, false) as CheckButton
	fullscreen_toggle.set_pressed_no_signal(true)
	fullscreen_toggle.toggled.emit(true)
	fps_option.select(2)
	fps_option.item_selected.emit(2)
	follow_slider.set_value_no_signal(8.0)
	follow_slider.value_changed.emit(8.0)
	zoom_slider.set_value_no_signal(3.5)
	zoom_slider.value_changed.emit(3.5)
	hp_warning_slider.set_value_no_signal(18.0)
	hp_warning_slider.value_changed.emit(18.0)
	sfx_volume_slider.set_value_no_signal(75.0)
	sfx_volume_slider.value_changed.emit(75.0)
	sfx_muted_toggle.set_pressed_no_signal(true)
	sfx_muted_toggle.toggled.emit(true)
	var camera := main.get("camera") as Camera3D
	var zoom_before := camera.size
	main.call("_adjust_camera_zoom", 2.0)
	var expected_settings := {"fullscreen": true, "fps_limit": 120, "camera_follow_rate": 8.0, "zoom_sensitivity": 3.5, "hp_warning_threshold": 18, "sfx_volume": 75, "sfx_muted": true, "player_behavior_slot_id": str(active_settings_before.get("player_behavior_slot_id", "")), "player_growth_slot_id": str(active_settings_before.get("player_growth_slot_id", ""))}
	if settings_probe.saved_path != "user://HealerDuty/settings.cfg" or settings_probe.saved_settings != expected_settings or Engine.max_fps != 120 or not is_equal_approx(float(main.get("_camera_follow_rate")), 8.0) or not is_equal_approx(camera.size, zoom_before + 3.5) or int(hud.get("_hp_warning_threshold")) != 18:
		_fail("settings controls should persist through the independent settings store and change live FPS/camera/HUD threshold behavior; path=%s saved=%s fps=%d follow=%s zoom=%s expected_zoom=%s hp_warning=%s" % [settings_probe.saved_path, str(settings_probe.saved_settings), Engine.max_fps, str(main.get("_camera_follow_rate")), str(camera.size), str(zoom_before + 3.5), str(hud.get("_hp_warning_threshold"))])
		_finish(1)
		return
	camera.size = zoom_before
	main.set("_settings_store", original_settings_store)
	main.set("_active_settings", defaults.duplicate(true))
	main.call("_apply_game_settings", defaults)
	hud.call("set_settings", defaults)
	if not _verify_settings_store():
		_finish(1)
		return
	var core: Object = main.get("core")
	if core == null or bool(core.call("is_practice_fixture_mode")):
		_fail("the F-key boundary check must start in the normal field")
		_finish(1)
		return
	var tiers_before: Dictionary = core.call("perception_tiers")
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = KEY_F
	main.call("_unhandled_input", event)
	var tiers_after: Dictionary = core.call("perception_tiers")
	if tiers_after != tiers_before:
		_fail("F is a development sensing key and must not change perception tiers in normal play")
		_finish(1)
		return
	print("PAUSE_VERIFY_F_KEY_OK normal_field_tiers_unchanged=true")
	var coordinator := main.get_node_or_null("PauseCoordinator")
	if coordinator == null or coordinator.process_mode != Node.PROCESS_MODE_ALWAYS:
		_fail("the pause coordinator should process UI and spatial recovery while the world tree is paused")
		_finish(1)
		return
	hud.call("close_open_dock")
	(hud.get_node("Layout/SelfPanel/Content/SelectionRow/TargetInfoButton") as Button).pressed.emit()
	if not target_panel.visible:
		_fail("selected-target information should open on demand")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if target_panel.visible:
		_fail("Escape should close on-demand target information before pausing")
		_finish(1)
		return
	main.call("_select_entity", int((main.get("entity_ids_by_role") as Dictionary)["player"]))
	main.call("_submit_skill", "basic_heal")
	var player_id := int((main.get("entity_ids_by_role") as Dictionary)["player"])
	var cast_ready := false
	for _frame in range(12):
		await physics_frame
		var setup_status: Dictionary = core.call("combat_status", player_id)
		if not setup_status.get("cast", {}).is_empty():
			cast_ready = true
			break
	if not cast_ready:
		_fail("a normal initial skill request should provide a live cast state for pause verification")
		_finish(1)
		return
	main.call("_update_save_controls")
	var tick_before := int(core.call("current_tick"))
	var positions_before: PackedVector3Array = core.call("party_positions")
	var projection_before: Dictionary = core.call("perception_view")
	var player_status_before: Dictionary = core.call("combat_status", player_id)
	var session_before: Dictionary = core.call("combat_session_summary")
	var body_positions_before: Dictionary = _body_positions(main)
	var camera_position_before := camera.global_position
	var zoom_before_pause := camera.size
	var selected_before := int(main.get("selected_entity_id"))
	main.set("combat_frame_accumulator", 1.0 / 60.0)
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if not paused or not pause_menu.visible or not hud.call("is_pause_menu_open") or not is_zero_approx(float(main.get("combat_frame_accumulator"))):
		_fail("Escape should pause the scene tree and open the manager menu")
		_finish(1)
		return
	var save_reason := pause_menu.get_node("Panel/Pages/Main/SaveBoundaryReason") as Label
	if save_reason.text != str(core.call("save_blocking_reason")) or save_reason.text.is_empty():
		_fail("pause save availability should use the core's active-cast boundary reason")
		_finish(1)
		return
	if not (pause_menu.get_node("Panel/Pages/Main/Actions/SaveButton") as Button).disabled or not (pause_menu.get_node("Panel/Pages/Main/Actions/LoadButton") as Button).disabled or not (pause_menu.get_node("Panel/Pages/Main/Actions/NewGameButton") as Button).disabled:
		_fail("save, load, and new game should keep their core restrictions while a cast is active")
		_finish(1)
		return
	var start_button := hud.get_node("Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton") as Button
	var skill_button := skill_slots.get_child(0) as Button
	if not start_button.disabled or not skill_button.disabled or not (hud.get_node("Layout/SelfPanel/Content/SelectionRow/SelectSelfButton") as Button).disabled:
		_fail("world skills, party orders, and selection controls should be disabled during pause")
		_finish(1)
		return
	var key_events := [KEY_1, KEY_F5, KEY_X, KEY_F2, KEY_TAB]
	for keycode in key_events:
		main.call("_unhandled_input", _key_event(keycode))
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = true
	click.position = Vector2(window.size) * 0.5
	main.call("_unhandled_input", click)
	var wheel := InputEventMouseButton.new()
	wheel.button_index = MOUSE_BUTTON_WHEEL_UP
	wheel.pressed = true
	wheel.position = Vector2(window.size) * 0.5
	main.call("_unhandled_input", wheel)
	for _frame in range(12):
		await physics_frame
	if int(core.call("current_tick")) != tick_before or core.call("party_positions") != positions_before or core.call("perception_view") != projection_before or core.call("combat_status", player_id) != player_status_before or core.call("combat_session_summary") != session_before or _body_positions(main) != body_positions_before or camera.global_position != camera_position_before or camera.size != zoom_before_pause or int(main.get("selected_entity_id")) != selected_before:
		_fail("paused world tick, physics, HP/MP/status/cast/CD projection, selection, or camera changed")
		_finish(1)
		return
	print("PAUSE_VERIFY_WORLD_OK paused_frames=12 core_tick_position_hp_mp_status_cast_cd_unchanged=true")
	var settings_button := pause_menu.get_node("Panel/Pages/Main/Actions/SettingsButton") as Button
	settings_button.pressed.emit()
	if not pause_menu.call("is_settings_open"):
		_fail("settings should open as a pause submenu")
		_finish(1)
		return
	var hp_warning := pause_menu.find_child("HpWarningThreshold", true, false) as HSlider
	var hp_warning_value := pause_menu.find_child("HpWarningValue", true, false) as Label
	if hp_warning == null or not is_equal_approx(hp_warning.value, 10.0) or hp_warning.min_value != 5.0 or hp_warning.max_value != 30.0 or hp_warning_value == null or hp_warning_value.text != "10%" or not hp_warning.tooltip_text.contains("閾値"):
		_fail("HP warning threshold should be an active persisted 5-30 percent setting with a live value label")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if not paused or not pause_menu.visible or pause_menu.call("is_settings_open"):
		_fail("Escape in settings should return to pause main without resuming")
		_finish(1)
		return
	var help_button := pause_menu.get_node("Panel/Pages/Main/Actions/HelpButton") as Button
	help_button.pressed.emit()
	if not hud.call("is_help_open") or pause_menu.visible:
		_fail("the pause menu should open its controls guide over the paused field")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if not paused or not pause_menu.visible or hud.call("is_help_open"):
		_fail("Escape in the guide should return to the pause menu")
		_finish(1)
		return
	for management_action in ["ProgressionButton", "InventoryButton", "ShopButton"]:
		(pause_menu.get_node("Panel/Pages/Main/Actions/%s" % management_action) as Button).pressed.emit()
		if not (hud.get_node("Layout/ProgressionPanel") as Control).visible or pause_menu.visible:
			_fail("pause management action %s should open the existing management dock" % management_action)
			_finish(1)
			return
		main.call("_unhandled_input", _key_event(KEY_ESCAPE))
		if not paused or not pause_menu.visible:
			_fail("Escape from %s should return to the paused manager" % management_action)
			_finish(1)
			return
	var new_game_button := pause_menu.get_node("Panel/Pages/Main/Actions/NewGameButton") as Button
	if not new_game_button.disabled:
		_fail("active cast should keep New Game disabled before its confirmation flow")
		_finish(1)
		return
	var exit_button := pause_menu.get_node("Panel/Pages/Main/Actions/ExitButton") as Button
	exit_button.pressed.emit()
	if not pause_menu.call("has_exit_confirmation"):
		_fail("exit should require its pause-menu confirmation")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if pause_menu.call("has_exit_confirmation") or not paused:
		_fail("Escape should cancel exit confirmation without resuming")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if paused or pause_menu.visible or not is_zero_approx(float(main.get("combat_frame_accumulator"))):
		_fail("Escape at pause main should resume the field")
		_finish(1)
		return
	if core.call("combat_status", player_id) != player_status_before:
		_fail("Escape should resume an in-progress cast without cancelling it")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_X))
	var cast_cancelled := false
	for _frame in range(12):
		await physics_frame
		var status_after_x: Dictionary = core.call("combat_status", player_id)
		if status_after_x.get("cast", {}).is_empty():
			cast_cancelled = true
			break
	if not cast_cancelled:
		_fail("X should queue the previous Escape-based cast cancellation through core after resume")
		_finish(1)
		return
	print("PAUSE_VERIFY_PASS paused_world_stopped=true escape_hierarchy=true X_cast_cancel=true save_boundary=true management_routes=true viewports=3")
	_finish(0)


func _key_event(keycode: Key) -> InputEventKey:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = keycode
	return event


func _body_positions(main: Node) -> Dictionary:
	var result: Dictionary = {}
	var actors: Dictionary = main.get("actor_nodes_by_id")
	for actor_id in actors:
		var body := actors[actor_id] as Node3D
		if body != null:
			result[int(actor_id)] = body.global_position
	return result


func _inside_viewport(rect: Rect2, width: float, height: float) -> bool:
	return rect.position.x >= 0.0 and rect.position.y >= 0.0 and rect.end.x <= width and rect.end.y <= height


func _verify_settings_store() -> bool:
	var settings_script := load("res://scripts/game_settings.gd") as Script
	if settings_script == null:
		_fail("settings should use an independent ConfigFile store")
		return false
	var store: Object = settings_script.new()
	var defaults: Dictionary = store.call("default_settings")
	if defaults != {"fullscreen": false, "fps_limit": 60, "camera_follow_rate": 10.0, "zoom_sensitivity": 2.0, "hp_warning_threshold": 10, "sfx_volume": 50, "sfx_muted": false, "player_behavior_slot_id": "", "player_growth_slot_id": ""}:
		_fail("settings defaults should include optional independent 8N-E behavior and 8N-G growth slot ids")
		return false
	var path := "user://HealerDuty/pause-settings-verify.cfg"
	var changed := defaults.duplicate(true)
	changed["fullscreen"] = true
	changed["fps_limit"] = 120
	changed["camera_follow_rate"] = 8.0
	changed["zoom_sensitivity"] = 3.5
	changed["sfx_volume"] = 73
	changed["sfx_muted"] = false
	changed["player_behavior_slot_id"] = "attack-support"
	changed["player_growth_slot_id"] = "offensive-magic"
	if not bool(store.call("save_settings", path, changed)) or store.call("load_settings", path) != changed:
		_fail("window, fps, camera, zoom, and independent behavior/growth selections should persist outside the game save")
		return false
	var old_config := ConfigFile.new()
	old_config.set_value("display", "fps_limit", 60)
	old_config.set_value("camera", "follow_rate", 5.0)
	if old_config.save(path) != OK:
		_fail("legacy settings fixture should be writable")
		return false
	var migrated_settings: Dictionary = store.call("load_settings", path)
	if migrated_settings.get("player_behavior_slot_id", "missing") != "" or migrated_settings.get("player_growth_slot_id", "missing") != "" or float(migrated_settings.get("camera_follow_rate", -1.0)) != 5.0:
		_fail("legacy settings without routine slots should load empty selections and preserve existing values")
		return false
	var invalid_config := ConfigFile.new()
	invalid_config.set_value("display", "fullscreen", "yes")
	invalid_config.set_value("display", "fps_limit", 45)
	invalid_config.set_value("camera", "follow_rate", 100.0)
	invalid_config.set_value("camera", "zoom_sensitivity", -2.0)
	invalid_config.set_value("hud", "hp_warning_threshold", 31)
	if invalid_config.save(path) != OK or store.call("load_settings", path) != defaults:
		_fail("invalid persisted settings should fall back to documented defaults")
		return false
	var invalid_change := changed.duplicate(true)
	invalid_change["camera_follow_rate"] = 20.0
	if bool(store.call("save_settings", path, invalid_change)):
		_fail("out-of-range settings should not be persisted")
		return false
	invalid_change = changed.duplicate(true)
	invalid_change["player_behavior_slot_id"] = "../escape"
	if bool(store.call("save_settings", path, invalid_change)):
		_fail("player slot settings should reject path-like ids")
		return false
	invalid_change = changed.duplicate(true)
	invalid_change["player_growth_slot_id"] = "../escape"
	if bool(store.call("save_settings", path, invalid_change)):
		_fail("player growth slot settings should reject path-like ids")
		return false
	DirAccess.remove_absolute(ProjectSettings.globalize_path(path))
	return true


func _fail(message: String) -> void:
	push_error("PAUSE_VERIFY_FAILED: " + message)


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)
