extends SceneTree

const VIEWPORT := Vector2i(1280, 720)
const VIEWPORTS := [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]
const PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]
const MAX_VERIFICATION_FRAMES := 1800

var verification_finished := false


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_fixed_overhead_bars")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_finish(2, "Phase 8L verification exceeded %d frames" % MAX_VERIFICATION_FRAMES)


func _verify_fixed_overhead_bars() -> void:
	print("PHASE8L_VERIFY_BEGIN")
	var window := root as Window
	window.size = VIEWPORT
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "main scene could not be loaded")
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	main.get_node("PauseCoordinator").set_physics_process(false)
	main.set_process(false)
	main.set_physics_process(false)
	main.set_process_unhandled_input(false)
	for _frame in range(8):
		await physics_frame
	var hud := main.get_node("HUD") as CanvasLayer
	var overlay := hud.get_node("Layout/WorldOverlayLayer") as Control
	var camera := main.get("camera") as Camera3D
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var role_ids: Dictionary = main.get("entity_ids_by_role")
	var base_body := actor_nodes.get(int(role_ids.get("player", -1))) as Node3D
	if base_body == null or camera == null:
		_finish(1, "main field did not create the player body and camera")
		return
	var shared_position := base_body.global_position
	for role in PARTY_ROLES:
		var actor_id := int(role_ids.get(role, -1))
		var body := actor_nodes.get(actor_id) as Node3D
		if actor_id < 0 or body == null:
			_finish(1, "party body is missing for %s" % role)
			return
		body.global_position = shared_position
	main.set("selected_entity_id", int(role_ids.get("tank", -1)))
	main.call("_refresh_hud")
	var current_view: Dictionary = hud.get("_current_view")
	var no_reserved_rects: Array[Rect2] = []
	for viewport_size in VIEWPORTS:
		window.size = viewport_size
		await process_frame
		overlay.call("apply_projection", current_view, int(main.get("selected_entity_id")), 10)
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		var initial_positions: Dictionary = {}
		for role in PARTY_ROLES:
			var actor_id := int(role_ids[role])
			var body := actor_nodes[actor_id] as Node3D
			var entry := overlay.call("entry_for", actor_id) as Control
			if entry == null:
				_finish(1, "head bar entry is missing for %s" % role)
				return
			var screen_anchor: Vector2 = camera.unproject_position(overlay.call("_world_head_anchor", body))
			var expected := screen_anchor - Vector2(entry.size.x * 0.5, entry.size.y + 8.0)
			if not entry.visible or not entry.position.is_equal_approx(expected):
				_finish(1, "head bars must stay fixed above their anchors in %s; role=%s actual=%s expected=%s visible=%s" % [str(viewport_size), role, str(entry.position), str(expected), str(entry.visible)])
				return
			initial_positions[actor_id] = entry.position
		var selected_id := int(role_ids.get("melee_dps", -1))
		overlay.call("apply_projection", current_view, selected_id, 10)
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		for role in PARTY_ROLES:
			var actor_id := int(role_ids[role])
			var entry := overlay.call("entry_for", actor_id) as Control
			if entry.position != initial_positions[actor_id]:
				_finish(1, "changing selection must change draw priority only, never bar placement")
				return
		overlay.call("apply_projection", current_view, int(role_ids.get("tank", -1)), 10)
		var camera_position := camera.global_position
		camera.global_position += Vector3(0.35, 0.0, 0.0)
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		var camera_entry := overlay.call("entry_for", int(role_ids.get("tank", -1))) as Control
		var moved_anchor: Vector2 = camera.unproject_position(overlay.call("_world_head_anchor", actor_nodes[int(role_ids.get("tank", -1))]))
		var moved_expected := moved_anchor - Vector2(camera_entry.size.x * 0.5, camera_entry.size.y + 8.0)
		if not camera_entry.position.is_equal_approx(moved_expected):
			_finish(1, "bar projection should follow the camera at viewport %s" % str(viewport_size))
			return
		camera.global_position = camera_position
		var original_zoom := camera.size
		camera.size = original_zoom + 2.0
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		var zoom_anchor: Vector2 = camera.unproject_position(overlay.call("_world_head_anchor", actor_nodes[int(role_ids.get("tank", -1))]))
		var zoom_expected := zoom_anchor - Vector2(camera_entry.size.x * 0.5, camera_entry.size.y + 8.0)
		if not camera_entry.position.is_equal_approx(zoom_expected):
			_finish(1, "bar projection should follow zoom without using a different screen offset")
			return
		camera.size = original_zoom
		var occlusion: Dictionary = overlay.get("_occlusion")
		var tank_id := int(role_ids.get("tank", -1))
		occlusion[tank_id] = {"visible": false}
		overlay.set("_occlusion", occlusion)
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		if camera_entry.visible:
			_finish(1, "occluded party head bars should stay hidden")
			return
		occlusion[tank_id] = {"visible": true}
		overlay.set("_occlusion", occlusion)
		overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
		if not camera_entry.visible:
			_finish(1, "visible party head bars should return to the fixed anchor after occlusion clears")
			return
		print("PHASE8L_FIXED_BARS_OK viewport=%s same_anchor=true selection=true camera=true occlusion=true" % str(viewport_size))
	if not await _verify_combat_numbers(main, hud, overlay, camera, actor_nodes, role_ids):
		return
	await _verify_resume_button(main, hud, window)


func _verify_combat_numbers(main: Node, hud: CanvasLayer, overlay: Control, camera: Camera3D, actor_nodes: Dictionary, role_ids: Dictionary) -> bool:
	var no_reserved_rects: Array[Rect2] = []
	if not bool(main.call("_enable_training_fixture_for_verification")):
		_finish(1, "the existing explicit training fixture should provide a verifier-only enemy target")
		return false
	var player_id := int(role_ids.get("player", -1))
	var tank_id := int(role_ids.get("tank", -1))
	var enemy_id := int(role_ids.get("training_enemy", -1))
	if player_id < 0 or tank_id < 0 or enemy_id < 0:
		_finish(1, "numeric display verifier needs self, companion, and field enemy IDs")
		return false
	var enemy_body := actor_nodes.get(enemy_id) as Node3D
	var player_body := actor_nodes.get(player_id) as Node3D
	var tank_body := actor_nodes.get(tank_id) as Node3D
	enemy_body.global_position = player_body.global_position + Vector3(0.0, 0.0, 1.2)
	main.set("selected_entity_id", enemy_id)
	main.call("_refresh_hud")
	var occlusion: Dictionary = overlay.get("_occlusion")
	occlusion[player_id] = {"visible": true}
	occlusion[tank_id] = {"visible": true}
	occlusion[enemy_id] = {"visible": true}
	overlay.set("_occlusion", occlusion)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	var selected_enemy_bar := overlay.call("entry_for", enemy_id) as Control
	if selected_enemy_bar == null:
		_finish(1, "the selected field enemy should receive a projected head bar")
		return false
	var selected_enemy_anchor: Vector2 = camera.unproject_position(overlay.call("_world_head_anchor", enemy_body))
	var selected_enemy_expected := selected_enemy_anchor - Vector2(selected_enemy_bar.size.x * 0.5, selected_enemy_bar.size.y + 8.0)
	if not selected_enemy_bar.visible or not selected_enemy_bar.position.is_equal_approx(selected_enemy_expected):
		_finish(1, "the selected field enemy should use the same fixed head bar anchor as party members")
		return false
	hud.call("clear_world_combat_numbers")
	main.call("_show_combat_event_visual", {"kind": "heal", "target_id": player_id, "effective_hp_amount": 7, "amount": 7, "overheal": 99, "requested": 106, "sequence": 10})
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "effective_hp_amount": 5, "amount": 5, "requested": 200, "sequence": 11})
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": enemy_id, "effective_hp_amount": 3, "amount": 3, "requested": 30, "sequence": 12})
	var records := _active_number_records(overlay)
	if records.size() != 3 or not _has_number(records, player_id, "+7", Color(0.25, 1.0, 0.52, 1.0)) or not _has_number(records, tank_id, "−5", Color(1.0, 0.32, 0.22, 1.0)) or not _has_number(records, enemy_id, "−3", Color(1.0, 0.32, 0.22, 1.0)):
		var record_details: Array[String] = []
		for record in records:
			var label := record.get("label") as Label
			record_details.append("id=%s text=%s color=%s" % [str(record.get("actor_id", -1)), str(label.text if label != null else "missing"), str(label.get_theme_color("font_color") if label != null else Color.TRANSPARENT)])
		_finish(1, "public effective amounts should show green healing and red damage on self, party, and enemy without requested or overheal values; expected=%s,%s,%s actual=%s" % [str(player_id), str(tank_id), str(enemy_id), ";".join(record_details)])
		return false
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	for record in records:
		var number_label := record.get("label") as Label
		if number_label == null or not number_label.visible:
			_finish(1, "authorized numbers for visible self, party, and enemy targets should render on screen")
			return false
	main.call("_show_combat_event_visual", {"kind": "heal", "target_id": tank_id, "sequence": 13})
	main.call("_show_combat_event_visual", {"kind": "heal", "target_id": tank_id, "effective_hp_amount": 0, "sequence": 14})
	main.call("_show_combat_event_visual", {"kind": "status_applied", "target_id": tank_id, "amount": 50, "sequence": 15})
	if _active_number_records(overlay).size() != 3:
		_finish(1, "hidden amounts, zero amounts, and non-health event fields must not create floating numbers")
		return false
	hud.call("clear_world_combat_numbers")
	main.call("_show_combat_event_visual", {"kind": "heal", "target_id": tank_id, "status_id": "regeneration", "effective_hp_amount": 4, "sequence": 20})
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "status_id": "poison", "effective_hp_amount": 2, "sequence": 21})
	main.call("_show_combat_event_visual", {"kind": "revived", "target_id": tank_id, "effective_hp_amount": 3, "sequence": 22})
	var periodic := _active_number_records(overlay)
	if periodic.size() != 3 or not _has_number(periodic, tank_id, "+4", Color(0.25, 1.0, 0.52, 1.0)) or not _has_number(periodic, tank_id, "−2", Color(1.0, 0.32, 0.22, 1.0)) or not _has_number(periodic, tank_id, "+3", Color(0.25, 1.0, 0.52, 1.0)):
		_finish(1, "projected periodic HoT/DoT and revive events should use their effective heal/damage amount")
		return false
	hud.call("clear_world_combat_numbers")
	for index in 3:
		main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "effective_hp_amount": 17, "sequence": 50 + index})
		if index < 2:
			overlay.call("advance_combat_numbers", 0.2)
	var staggered := _active_number_records(overlay)
	if staggered.size() != 3:
		_finish(1, "three distinct same-amount events should remain independently visible")
		return false
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	var staggered_positions: Array[Vector2] = []
	for record in staggered:
		var label := record.get("label") as Label
		if label == null or label.text != "−17" or label.mouse_filter != Control.MOUSE_FILTER_IGNORE or label.focus_mode != Control.FOCUS_NONE:
			_finish(1, "floating numbers should use separate mouse-ignoring labels with the projected value")
			return false
		staggered_positions.append(label.position)
	staggered_positions.sort_custom(func(first: Vector2, second: Vector2) -> bool: return first.y < second.y)
	if is_equal_approx(staggered_positions[0].y, staggered_positions[1].y) or is_equal_approx(staggered_positions[1].y, staggered_positions[2].y):
		_finish(1, "staggered combat events should rise independently without a merge or delayed queue")
		return false
	var elapsed_values: Array[float] = []
	for record in staggered:
		elapsed_values.append(float(record.get("elapsed", -1.0)))
	elapsed_values.sort()
	if not is_equal_approx(elapsed_values[0], 0.0) or not is_equal_approx(elapsed_values[1], 0.2) or not is_equal_approx(elapsed_values[2], 0.4):
		_finish(1, "each floating number should retain its own event time and one-second lifetime")
		return false
	hud.call("clear_world_combat_numbers")
	hud.call("spawn_world_combat_number", tank_id, "−31", Color("#ff5238"), 80)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	var timed := _active_number_records(overlay)
	var timed_label := timed[0].get("label") as Label
	var initial_y := timed_label.position.y
	overlay.call("advance_combat_numbers", 0.99)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	if _active_number_records(overlay).size() != 1 or timed_label.position.y > initial_y - 34.0 or timed_label.modulate.a >= 0.03:
		_finish(1, "combat number should rise about 36 screen pixels and fade near one second")
		return false
	overlay.call("advance_combat_numbers", 0.02)
	if _active_number_records(overlay).size() != 0:
		_finish(1, "combat number should be removed after its independent one-second lifetime")
		return false
	hud.call("spawn_world_combat_number", tank_id, "−40", Color("#ff5238"), 90)
	var paused_record := _active_number_records(overlay)[0]
	var elapsed_before_pause := float(paused_record.get("elapsed", -1.0))
	main.get_tree().paused = true
	main.call("_process", 0.5)
	var paused_after := float(_active_number_records(overlay)[0].get("elapsed", -1.0))
	main.get_tree().paused = false
	main.set("_load_sync_pending", true)
	main.call("_process", 0.5)
	var sync_after := float(_active_number_records(overlay)[0].get("elapsed", -1.0))
	main.set("_load_sync_pending", false)
	if paused_after != elapsed_before_pause or sync_after != elapsed_before_pause:
		_finish(1, "floating number time should not advance while paused or waiting for spatial synchronization")
		return false
	hud.call("clear_world_combat_numbers")
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": enemy_id, "effective_hp_amount": 9, "sequence": 91})
	main.call("_show_combat_event_visual", {"kind": "knocked_out", "target_id": enemy_id})
	var enemy_record := _active_number_records(overlay)[0]
	var enemy_label := enemy_record.get("label") as Label
	occlusion = overlay.get("_occlusion")
	occlusion[enemy_id] = {"visible": false}
	overlay.set("_occlusion", occlusion)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	if enemy_label.visible:
		_finish(1, "numbers should not reveal an occluded enemy")
		return false
	occlusion[enemy_id] = {"visible": true}
	overlay.set("_occlusion", occlusion)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	actor_nodes.erase(enemy_id)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	if _active_number_records(overlay).size() != 1:
		_finish(1, "a final knockout number may remain at its last known anchor for its own lifetime")
		return false
	actor_nodes[enemy_id] = enemy_body
	hud.call("clear_world_combat_numbers")
	hud.call("spawn_world_combat_number", tank_id, "−10", Color("#ff5238"), 92)
	actor_nodes.erase(tank_id)
	overlay.call("update_positions", camera, actor_nodes, no_reserved_rects)
	if _active_number_records(overlay).size() != 0:
		_finish(1, "numbers for a non-knockout despawned target should clear immediately")
		return false
	actor_nodes[tank_id] = tank_body
	for index in 128:
		overlay.call("spawn_combat_number", tank_id, "−%d" % (index + 1), Color("#ff5238"), index + 1)
	var full_stats: Dictionary = overlay.call("combat_number_pool_stats")
	overlay.call("spawn_combat_number", tank_id, "−999", Color("#ff5238"), 999)
	var exhausted_stats: Dictionary = overlay.call("combat_number_pool_stats")
	if int(full_stats.get("active", -1)) != 128 or int(exhausted_stats.get("active", -1)) != 128 or int(exhausted_stats.get("allocated", -1)) != 128 or int(exhausted_stats.get("exhaustions", 0)) != int(full_stats.get("exhaustions", 0)) + 1:
		_finish(1, "the bounded number pool should preserve active entries and count a rare exhaustion without growing")
		return false
	hud.call("clear_world_combat_numbers")
	if int(overlay.call("combat_number_pool_stats").get("active", -1)) != 0:
		_finish(1, "load/reset/rescue boundaries should be able to clear every floating number")
		return false
	print("PHASE8L_COMBAT_NUMBERS_OK self=true party=true enemy=true effective_only=true staggered=3 lifetime=1.0 pause_sync=true occlusion=true final_ko=true pool=128 clear=true")
	return true


func _active_number_records(overlay: Control) -> Array[Dictionary]:
	var result: Array[Dictionary] = []
	var pool: Array = overlay.get("_combat_number_pool")
	for value in pool:
		if value is Dictionary and bool(value.get("active", false)):
			result.append(value)
	return result


func _has_number(records: Array[Dictionary], entity_id: int, text_value: String, color: Color) -> bool:
	for record in records:
		if int(record.get("actor_id", -1)) != entity_id:
			continue
		var label := record.get("label") as Label
		if label != null and label.text == text_value and label.get_theme_color("font_color") == color:
			return true
	return false


func _verify_resume_button(main: Node, hud: CanvasLayer, window: Window) -> void:
	main.call("_pause_game")
	await process_frame
	var pause_menu := hud.get_node("Layout/PauseMenu") as Control
	var resume_button := pause_menu.find_child("ResumeButton", true, false) as Button
	if resume_button == null:
		_finish(1, "pause main page should provide a prominent game resume button")
		return
	var main_page := pause_menu.get_node("Panel/Pages/Main") as Control
	var title := main_page.get_child(1) as Control
	if title == null:
		_finish(1, "pause title should follow the resume button")
		return
	for viewport_size in VIEWPORTS:
		window.size = viewport_size
		await process_frame
		var rect := resume_button.get_global_rect()
		var viewport_rect := Rect2(Vector2.ZERO, Vector2(viewport_size))
		if not resume_button.visible or resume_button.mouse_filter != Control.MOUSE_FILTER_STOP or resume_button.custom_minimum_size.y < 44.0:
			_finish(1, "resume button should be visible, prominent, and stop mouse propagation")
			return
		if not viewport_rect.encloses(rect) or rect.size.x < main_page.size.x - 1.0 or rect.position.y >= title.get_global_rect().position.y:
			_finish(1, "resume button should span the main page at its top inside viewport %s: button=%s page=%s" % [str(viewport_size), str(rect), str(main_page.get_global_rect())])
			return
		print("PHASE8L_PAUSE_BUTTON_LAYOUT_OK viewport=%s rect=%s" % [str(viewport_size), str(rect)])
		if viewport_size == Vector2i(1280, 720):
			var selected_before := int(main.get("selected_entity_id"))
			await _click_control(window, resume_button)
			if main.get_tree().paused or pause_menu.visible or int(main.get("selected_entity_id")) != selected_before:
				_finish(1, "clicking resume should follow the normal resume route without activating the field")
				return
			var escape := InputEventKey.new()
			escape.keycode = KEY_ESCAPE
			escape.pressed = true
			main.call("_unhandled_input", escape)
			if not main.get_tree().paused or not pause_menu.visible:
				_finish(1, "Escape should still pause again after button resume")
				return
			var settings_button := pause_menu.find_child("SettingsButton", true, false) as Button
			settings_button.emit_signal("pressed")
			if not bool(pause_menu.call("is_settings_open")) or not main.get_tree().paused:
				_finish(1, "settings should remain a paused subpage")
				return
			if not bool(hud.call("handle_escape")) or not pause_menu.visible or not main.get_tree().paused:
				_finish(1, "Escape from settings should return to the main pause menu")
				return
			main.set("_load_sync_pending", true)
			main.set("_load_sync_error", "検証用同期失敗")
			main.call("_update_save_controls")
			if not resume_button.disabled:
				_finish(1, "resume should be disabled during spatial synchronization failure")
				return
			main.call("_resume_game")
			if not main.get_tree().paused or not pause_menu.visible:
				_finish(1, "the shared resume route should remain blocked while synchronization is pending")
				return
			main.set("_load_sync_pending", false)
			main.set("_load_sync_error", "")
			main.call("_update_save_controls")
			resume_button.emit_signal("pressed")
			if main.get_tree().paused or pause_menu.visible:
				_finish(1, "resume should work again after synchronization clears")
				return
	print("PHASE8L_PAUSE_BUTTON_OK viewports=%d click=true esc=true hierarchy=true sync_guard=true" % VIEWPORTS.size())
	_finish(0)


func _click_control(window: Window, control: Control) -> void:
	var position := control.get_global_rect().get_center()
	var press := InputEventMouseButton.new()
	press.button_index = MOUSE_BUTTON_LEFT
	press.position = position
	press.pressed = true
	window.push_input(press)
	var release := InputEventMouseButton.new()
	release.button_index = MOUSE_BUTTON_LEFT
	release.position = position
	release.pressed = false
	window.push_input(release)
	await process_frame


func _finish(exit_code: int, message: String = "") -> void:
	if verification_finished:
		return
	verification_finished = true
	if not message.is_empty():
		printerr("PHASE8L_VERIFY_FAIL %s" % message)
		quit(exit_code)
		return
	print("PHASE8L_VERIFY_END PASS")
	quit(exit_code)
