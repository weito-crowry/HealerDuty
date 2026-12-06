extends SceneTree

const VIEWPORTS := [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]
const EXPECTED_SKILL_TREE_NODES := 24
const MAX_VERIFICATION_FRAMES := 1800

var verification_finished := false
var failures: Array[String] = []


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_phase8k")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8K verification exceeded %d frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_phase8k() -> void:
	print("PHASE8K_VERIFY_BEGIN")
	var window := root as Window
	window.size = VIEWPORTS[1]
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main scene could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	main.get_node("PauseCoordinator").set_physics_process(false)
	for _frame in range(8):
		await physics_frame
	var hud := main.get_node("HUD") as CanvasLayer
	var core: Object = main.get("core")
	main.call("_refresh_hud")
	var tree: Dictionary = core.call("player_skill_tree")
	var node_count := 0
	for branch in tree.get("branches", []):
		if branch is Dictionary:
			node_count += (branch.get("nodes", []) as Array).size()
	if node_count != EXPECTED_SKILL_TREE_NODES:
		_fail("core skill tree changed unexpectedly: expected %d nodes, got %d" % [EXPECTED_SKILL_TREE_NODES, node_count])
		_finish(1)
		return
	var graph := hud.get_node_or_null("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillTreeGraphScroll/SkillTreeGraph")
	if graph == null:
		_fail("central progression UI must expose a core-backed SkillTreeGraph")
		_finish(1)
		return
	var node_buttons: Dictionary = graph.get("node_buttons_by_id")
	var edges: Array = graph.get("prerequisite_edges")
	var expected_edge_count := 0
	for branch in tree.get("branches", []):
		if not branch is Dictionary:
			continue
		for node in branch.get("nodes", []):
			if node is Dictionary:
				expected_edge_count += (node.get("prerequisites", []) as Array).size()
	if node_buttons.size() != node_count or edges.size() != expected_edge_count:
		_fail("skill graph should render every core node exactly once")
		_finish(1)
		return
	for branch in tree.get("branches", []):
		if not branch is Dictionary:
			continue
		for node in branch.get("nodes", []):
			var node_id := str(node.get("id", ""))
			var button := node_buttons.get(node_id) as Button
			if button == null or button.get_node_or_null("NodeIcon") == null or (button.get_node("NodeIcon") as TextureRect).texture == null:
				_fail("every skill and perception node should use an identifiable icon: %s" % node_id)
				_finish(1)
				return
			if not button.find_children("*", "Button", true, false).is_empty():
				_fail("a node card should be the only acquisition button; no separate learn control: %s" % node_id)
				_finish(1)
				return
	var slots := hud.get_node("Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots") as GridContainer
	var original_slot_visibility: Array[bool] = []
	for slot in slots.get_children():
		original_slot_visibility.append((slot as Control).visible)
	var self_panel := hud.get_node("Layout/SelfPanel") as Control
	var party_panel := hud.get_node("Layout/PartyPanel") as Control
	var party_rows := hud.get_node("Layout/PartyPanel/Content/PartyRows") as VBoxContainer
	var progression_panel := hud.get_node("Layout/ProgressionPanel") as Control
	var hotbar := hud.get_node("Layout/HotbarPanel") as Control
	var perceptions := [5, 11, 14]
	for skill_count in perceptions:
		for index in slots.get_child_count():
			(slots.get_child(index) as Control).visible = index < skill_count
		hud.call("_update_hotbar_layout")
		for requested_size in VIEWPORTS:
			window.size = requested_size
			await process_frame
			var viewport := Rect2(Vector2.ZERO, Vector2(requested_size))
			var hotbar_rect := hotbar.get_global_rect()
			var available_width := float(requested_size.x) - 248.0 - 250.0 - 48.0
			var expected_columns := mini(skill_count, maxi(1, int(floor((available_width + 3.0) / 49.0))))
			var expected_rows := ceili(float(skill_count) / float(expected_columns))
			if not viewport.encloses(hotbar_rect) or slots.columns != expected_columns or hotbar_rect.intersects(self_panel.get_global_rect()) or hotbar_rect.intersects(party_panel.get_global_rect()) or party_rows.get_child_count() != 3 or party_panel.size.y > 220.0:
				_fail("skill/party layout did not follow %d slots at %s: columns=%d expected=%d hotbar=%s party=%s" % [skill_count, str(requested_size), slots.columns, expected_columns, str(hotbar_rect), str(party_panel.get_global_rect())])
				_finish(1)
				return
			var expected_height := float(expected_rows) * 54.0 + 32.0
			if hotbar_rect.size.y < expected_height or hotbar_rect.size.y > expected_height + 14.0:
				_fail("hotbar height should follow visible slot rows without excess panel space at %d slots/%s: %s" % [skill_count, str(requested_size), str(hotbar_rect)])
				_finish(1)
				return
			if skill_count == 5 and (hotbar_rect.size.y < 70.0 or hotbar_rect.size.y > 100.0):
				_fail("five visible skills should use about 70-100 px height at %s: %s" % [str(requested_size), str(hotbar_rect)])
				_finish(1)
				return
	for index in slots.get_child_count():
		(slots.get_child(index) as Control).visible = original_slot_visibility[index]
	hud.call("_update_hotbar_layout")
	window.size = VIEWPORTS[1]
	await process_frame
	for requested_size in VIEWPORTS:
		window.size = requested_size
		await process_frame
		var modal_rect := progression_panel.get_global_rect()
		if modal_rect.size.x < requested_size.x * 0.82 or modal_rect.size.y < requested_size.y * 0.82 or modal_rect.size.x > requested_size.x * 0.88 or modal_rect.size.y > requested_size.y * 0.88 or progression_panel.mouse_filter != Control.MOUSE_FILTER_STOP:
			_fail("progression modal should use about 85 percent of each viewport and stop field mouse input at %s: %s" % [str(requested_size), str(modal_rect)])
			_finish(1)
			return
	var overlay := hud.get_node("Layout/WorldOverlayLayer")
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var player_entry: Control = overlay.call("entry_for", player_id)
	if player_entry == null:
		_fail("player should receive the same permitted overhead bars and foot label")
		_finish(1)
		return
	if player_entry.get_node_or_null("Content/IdentityRow/LifeState") != null or player_entry.find_child("HealthText", true, false) != null or player_entry.find_child("ManaText", true, false) != null:
		_fail("overhead UI must not show a life-state string")
		_finish(1)
		return
	if not bool(player_entry.get("transparent_background")):
		_fail("overhead panel background must be fully transparent")
		_finish(1)
		return
	var player_name: Label = overlay.call("name_label_for", player_id)
	if player_name == null or player_name.text.is_empty() or player_name.get_theme_font_size("font_size") < 14 or player_name.get_theme_constant("outline_size") != 2 or player_name.mouse_filter != Control.MOUSE_FILTER_IGNORE:
		_fail("self foot label should stay readable, outlined, and mouse-ignored")
		_finish(1)
		return
	if not _verify_overlay_side_constraints(overlay, player_entry, player_name):
		_finish(1)
		return
	var unavailable_id := "barrier"
	var unavailable_button := node_buttons.get(unavailable_id) as Button
	if unavailable_button == null or graph.call("can_learn", unavailable_id):
		_fail("an unavailable core node should not become a clickable acquisition")
		_finish(1)
		return
	var unspent_before := int(core.call("player_progression").get("unspent_skill_points", 0))
	var selected_before := int(main.get("selected_entity_id"))
	unavailable_button.emit_signal("pressed")
	if int(core.call("player_progression").get("unspent_skill_points", 0)) != unspent_before or int(main.get("selected_entity_id")) != selected_before:
		_fail("unavailable card click must not consume points or reach field selection")
		_finish(1)
		return
	unavailable_button.emit_signal("mouse_entered")
	var node_details := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillNodeDetails/SkillNodeDetailContent/Details") as Label
	if not str(node_details.text).contains("barrier") and not str(node_details.text).contains("MP:"):
		_fail("hover should surface the selected node's existing details")
		_finish(1)
		return
	hud.call("_select_progression_tab", "inventory")
	if not bool(hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/InventoryPage").visible):
		_fail("inventory tab should preserve the existing inventory route")
		_finish(1)
		return
	hud.call("_select_progression_tab", "shop")
	if not bool(hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/ShopPage").visible):
		_fail("shop tab should preserve the existing shop route")
		_finish(1)
		return
	hud.call("_select_progression_tab", "stats")
	if not bool(hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/StatsPage").visible):
		_fail("existing stat allocation should remain on its own tab")
		_finish(1)
		return
	if not main.get_tree().paused:
		hud.call("_toggle_progression")
	if not progression_panel.visible or not main.get_tree().paused or hud.call("is_pause_menu_open"):
		_fail("opening progression from normal play should pause and show only the central modal")
		_finish(1)
		return
	var graph_scroll := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillTreeGraphScroll") as ScrollContainer
	window.size = VIEWPORTS[0]
	await process_frame
	var saved_zoom := (main.get("camera") as Camera3D).size
	var saved_selection := int(main.get("selected_entity_id"))
	var wheel := InputEventMouseButton.new()
	wheel.button_index = MOUSE_BUTTON_WHEEL_DOWN
	wheel.pressed = true
	wheel.position = graph_scroll.get_global_rect().get_center()
	wheel.global_position = wheel.position
	graph_scroll.scroll_vertical = 0
	var graph_scroll_limit := maxi(0, int(graph_scroll.get_v_scroll_bar().max_value - graph_scroll.get_v_scroll_bar().page))
	var scroll_handled := bool(hud.call("handle_scroll_wheel", wheel))
	print("PHASE8K_SCROLL viewport=%s graph_range=%d outer_range=%d" % [str(VIEWPORTS[0]), graph_scroll_limit, maxi(0, int((hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll") as ScrollContainer).get_v_scroll_bar().max_value - (hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll") as ScrollContainer).get_v_scroll_bar().page))])
	if not scroll_handled or (graph_scroll_limit > 0 and graph_scroll.scroll_vertical == 0) or (main.get("camera") as Camera3D).size != saved_zoom or int(main.get("selected_entity_id")) != saved_selection:
		_fail("wheel over the skill graph should scroll its modal without zooming or selecting the field")
		_finish(1)
		return
	if not bool(hud.call("handle_escape")) or progression_panel.visible or main.get_tree().paused:
		_fail("closing progression from normal play should resume the paused field")
		_finish(1)
		return
	main.call("_pause_game")
	hud.open_external_management("progression")
	if not main.get_tree().paused or not progression_panel.visible:
		_fail("opening progression from pause should preserve the paused hierarchy")
		_finish(1)
		return
	hud.call("handle_escape")
	if not main.get_tree().paused or progression_panel.visible or not hud.call("is_pause_menu_open"):
		_fail("closing progression opened from pause should return to the pause menu")
		_finish(1)
		return
	main.call("_resume_game")
	print("PHASE8K_VERIFY_END PASS nodes=%d viewports=%d" % [node_count, VIEWPORTS.size()])
	_finish(0)


func _fail(message: String) -> void:
	failures.append(message)
	printerr("PHASE8K_VERIFY_FAIL %s" % message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	if exit_code == 0:
		print("PHASE8K_VERIFY_END PASS")
	else:
		printerr("PHASE8K_VERIFY_END FAIL")
	quit(exit_code)


func _verify_overlay_side_constraints(overlay: Control, entry: Control, foot_label: Label) -> bool:
	var constants: Dictionary = overlay.get_script().get_script_constant_map()
	var bar_offsets: Array = constants.get("PLACEMENT_OFFSETS", [])
	var name_offsets: Array = constants.get("NAME_OFFSETS", [])
	for offset in bar_offsets:
		if (offset as Vector2).y > 0.0:
			_fail("head bars must not use a downward placement offset")
			return false
	for offset in name_offsets:
		if (offset as Vector2).y < 0.0:
			_fail("foot names must not use an upward placement offset")
			return false
	var place_control := Callable(overlay, "_place_control")
	var bar_size := entry.get_combined_minimum_size()
	var name_size := foot_label.get_combined_minimum_size()
	if bar_size.x <= 0.0 or bar_size.y <= 0.0 or name_size.x <= 0.0 or name_size.y <= 0.0:
		_fail("overlay controls need finite dimensions for screen placement")
		return false
	for requested_size in VIEWPORTS:
		var viewport_rect := Rect2(Vector2.ZERO, Vector2(requested_size))
		var center_x := float(requested_size.x) * 0.5
		var center_y := float(requested_size.y) * 0.5
		var top_bar: Rect2 = place_control.call(entry, Vector2(center_x, 3.0), bar_size, viewport_rect, [], bar_offsets, 8.0, true)
		if not top_bar.size.is_zero_approx():
			_fail("head bar must hide when there is no room above the actor at %s" % str(requested_size))
			return false
		var edge_bar: Rect2 = place_control.call(entry, Vector2(2.0, center_y), bar_size, viewport_rect, [], bar_offsets, 8.0, true)
		if edge_bar.size.is_zero_approx() or not viewport_rect.encloses(edge_bar) or edge_bar.end.y > center_y - 8.0:
			_fail("head bar should remain above its anchor and inside the left viewport edge at %s" % str(requested_size))
			return false
		var right_edge_bar: Rect2 = place_control.call(entry, Vector2(float(requested_size.x) - 2.0, center_y), bar_size, viewport_rect, [], bar_offsets, 8.0, true)
		if right_edge_bar.size.is_zero_approx() or not viewport_rect.encloses(right_edge_bar) or right_edge_bar.end.y > center_y - 8.0:
			_fail("head bar should remain above its anchor and inside the right viewport edge at %s" % str(requested_size))
			return false
		var crowded_bar_obstacle := Rect2(Vector2(center_x - bar_size.x * 0.5, center_y - bar_size.y - 8.0), bar_size)
		var crowded_bar: Rect2 = place_control.call(entry, Vector2(center_x, center_y), bar_size, viewport_rect, [crowded_bar_obstacle], bar_offsets, 8.0, true)
		if crowded_bar.size.is_zero_approx() or crowded_bar.intersects(crowded_bar_obstacle) or crowded_bar.end.y > center_y - 8.0:
			_fail("dense placement should choose another overhead location or suppress the bar at %s" % str(requested_size))
			return false
		var crowded_name_obstacle := Rect2(Vector2(center_x - name_size.x * 0.5, center_y), name_size)
		var crowded_name: Rect2 = place_control.call(foot_label, Vector2(center_x, center_y), name_size, viewport_rect, [crowded_name_obstacle], name_offsets, 0.0, false)
		if crowded_name.size.is_zero_approx() or crowded_name.intersects(crowded_name_obstacle) or crowded_name.position.y < center_y:
			_fail("dense placement should keep the name at/below the foot anchor at %s" % str(requested_size))
			return false
		var bottom_name: Rect2 = place_control.call(foot_label, Vector2(center_x, float(requested_size.y) - 2.0), name_size, viewport_rect, [], name_offsets, 0.0, false)
		if not bottom_name.size.is_zero_approx():
			_fail("foot name must hide rather than move above the anchor at the bottom viewport edge %s" % str(requested_size))
			return false
		var fully_occluded: Array[Rect2] = [viewport_rect]
		var suppressed_bar: Rect2 = place_control.call(entry, Vector2(center_x, center_y), bar_size, viewport_rect, fully_occluded, bar_offsets, 8.0, true)
		var suppressed_name: Rect2 = place_control.call(foot_label, Vector2(center_x, center_y), name_size, viewport_rect, fully_occluded, name_offsets, 0.0, false)
		if not suppressed_bar.size.is_zero_approx() or not suppressed_name.size.is_zero_approx():
			_fail("fully crowded or reserved regions should suppress lower-priority overlays at %s" % str(requested_size))
			return false
	print("PHASE8K_OVERLAY_SIDE_OK viewports=%d dense=true edges=true bar=above name=at-or-below" % VIEWPORTS.size())
	return true
