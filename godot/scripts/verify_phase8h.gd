extends SceneTree

const MAX_VERIFICATION_FRAMES := 1200
const MESSAGE_LIMIT := 150

var verification_finished := false
var failures := PackedStringArray()


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8H verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("PHASE8H_VERIFY_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main scene could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(8):
		await physics_frame
	var hud := main.get_node("HUD") as CanvasLayer
	var core: Object = main.get("core")
	var panel := hud.get_node("Layout/CommandPanel") as PanelContainer
	var content := hud.get_node("Layout/CommandPanel/Content") as VBoxContainer
	var tabs := content.get_node_or_null("TabHeader") as HBoxContainer
	var operation_tab := tabs.get_node_or_null("OperationTab") as Button if tabs != null else null
	var messages_tab := tabs.get_node_or_null("MessagesTab") as Button if tabs != null else null
	var combat_tab := tabs.get_node_or_null("CombatLogTab") as Button if tabs != null else null
	var fold_button := tabs.get_node_or_null("FoldButton") as Button if tabs != null else null
	var messages_page := content.get_node_or_null("MessagesPage") as Control
	var message_rows := messages_page.get_node("MessageViewport/MessageScroll/Rows") as VBoxContainer if messages_page != null else null
	var combat_page := content.get_node_or_null("CombatLogPage") as Control
	var message_latest_button := messages_page.get_node("LatestEntries") as Button if messages_page != null else null
	if tabs == null or operation_tab == null or messages_tab == null or combat_tab == null or fold_button == null or messages_page == null or combat_page == null:
		_fail("the single lower command panel should own the three tabs, fold control, and message/combat pages")
		_finish(1)
		return
	if hud.get_node_or_null("Layout/CombatLogPanel") != null or content.get_node_or_null("UtilityRow/CombatLogToggle") != null:
		_fail("the standalone combat log panel and old log toggle should be removed")
		_finish(1)
		return
	if str(hud.call("active_command_tab")) != "operation" or not operation_tab.button_pressed or messages_page.visible or combat_page.visible or not content.get_node("MainActionRow").visible:
		_fail("the operation tab should be the only initially visible content page")
		_finish(1)
		return
	var selected_before_tab_click := int(main.get("selected_entity_id"))
	_click_control(messages_tab)
	await process_frame
	if str(hud.call("active_command_tab")) != "messages" or int(main.get("selected_entity_id")) != selected_before_tab_click:
		_fail("a GUI click on a tab should switch pages without reaching world selection")
		_finish(1)
		return
	_click_control(operation_tab)
	await process_frame
	if str(hud.call("active_command_tab")) != "operation" or int(main.get("selected_entity_id")) != selected_before_tab_click:
		_fail("returning to the operation tab should not propagate into the field")
		_finish(1)
		return
	if paused or bool(hud.get("_gameplay_paused")):
		_fail("opening and switching command tabs should not pause gameplay")
		_finish(1)
		return
	var rescue := content.get_node("MainActionRow/CampRescueRow/CampRescueButton") as Button
	var rescue_reason := content.get_node("MainActionRow/CampRescueRow/CampRescueReason") as Label
	for path in [
		"MainActionRow/CombatButtons/StartCombatButton", "MainActionRow/CombatButtons/RetreatButton",
		"MainActionRow/Orders/FollowButton", "MainActionRow/Orders/WaitButton", "MainActionRow/Orders/GatherButton", "MainActionRow/Orders/RestButton",
		"HuntingRow/HuntingModes/CampButton", "HuntingRow/HuntingModes/MobileButton", "HuntingRow/HuntingControl/AutonomousHuntingButton",
		"UtilityRow/ReportToggle", "UtilityRow/ProgressionToggle", "UtilityRow/PauseToggle", "UtilityRow/BossRechallengeButton",
	]:
		if content.get_node_or_null(str(path)) == null:
			_fail("operation tab lost an existing action route: %s" % str(path))
			_finish(1)
			return
	if not rescue.visible or not rescue.disabled or not rescue_reason.visible or rescue_reason.text != str(core.call("camp_recovery_reason")):
		_fail("rescue should remain visible and disabled with the current core-provided reason")
		_finish(1)
		return
	if content.get_node("UtilityRow/PracticeToggle").visible:
		_fail("normal field should not expose practice controls in the operation tab")
		_finish(1)
		return
	if messages_tab.focus_mode != Control.FOCUS_NONE or combat_tab.focus_mode != Control.FOCUS_NONE or panel.mouse_filter != Control.MOUSE_FILTER_STOP:
		_fail("tab controls should not take keyboard focus and the lower panel should contain pointer events")
		_finish(1)
		return
	if not hud.has_method("append_message") or not hud.has_method("messages") or not hud.has_method("clear_messages") or not hud.has_method("message_unread_count"):
		_fail("HUD should expose the typed bounded message history controls")
		_finish(1)
		return
	hud.call("clear_messages")
	hud.call("clear_combat_log")
	for index in range(MESSAGE_LIMIT + 5):
		hud.call("append_message", "system", "通知", "message-%03d" % index)
	var messages: Array = hud.call("messages")
	if messages.size() != MESSAGE_LIMIT or str(messages[0].get("message", "")) != "message-005" or str(messages[-1].get("speaker", "")) != "system" or str(messages[-1].get("category", "")) != "通知":
		_fail("typed message history should retain the newest 150 entries with speaker/category/message fields")
		_finish(1)
		return
	if int(hud.call("message_unread_count")) != MESSAGE_LIMIT + 5 or not str(messages_tab.text).contains("未読"):
		_fail("messages added while the tab is hidden should update its unread badge")
		_finish(1)
		return
	hud.call("select_command_tab", "messages")
	for _frame in range(5):
		await process_frame
	if str(hud.call("active_command_tab")) != "messages" or not messages_page.visible or content.get_node("MainActionRow").visible or int(hud.call("message_unread_count")) != 0:
		_fail("selecting messages should show one page, hide operations, and clear unread while following latest")
		_finish(1)
		return
	var message_scroll := messages_page.get_node("MessageViewport/MessageScroll") as ScrollContainer
	if message_scroll.focus_mode != Control.FOCUS_NONE or message_scroll.get_v_scroll_bar().max_value <= 0.0:
		_fail("message history should be scrollable without taking keyboard focus")
		_finish(1)
		return
	var camera := main.get("camera") as Camera3D
	var camera_zoom_before := camera.size
	message_scroll.scroll_vertical = 0
	var wheel_event := InputEventMouseButton.new()
	wheel_event.button_index = MOUSE_BUTTON_WHEEL_DOWN
	wheel_event.pressed = true
	wheel_event.position = message_scroll.get_global_rect().get_center()
	main.call("_unhandled_input", wheel_event)
	if message_scroll.scroll_vertical <= 0 or camera.size != camera_zoom_before:
		_fail("wheel over visible message history should scroll content without changing camera zoom")
		_finish(1)
		return
	var prior_message_scroll := float(message_scroll.scroll_vertical)
	var removed_message := message_rows.get_child(0) as Control
	var expected_message_removal: float = removed_message.get_combined_minimum_size().y + float(message_rows.get_theme_constant("separation"))
	hud.call("append_message", "system", "通知", "message-eviction")
	for _frame in range(5):
		await process_frame
	messages = hud.call("messages")
	if str(messages[0].get("message", "")) != "message-006" or int(hud.call("message_unread_count")) != 1 or not message_latest_button.visible or absf(float(message_scroll.scroll_vertical) - maxf(0.0, prior_message_scroll - expected_message_removal)) > 4.0:
		_fail("message eviction should cap history, preserve a past-reading position, and show unread/latest controls")
		_finish(1)
		return
	message_latest_button.pressed.emit()
	for _frame in range(5):
		await process_frame
	var message_bar := message_scroll.get_v_scroll_bar()
	if int(hud.call("message_unread_count")) != 0 or message_latest_button.visible or message_bar.max_value - message_bar.page - message_scroll.scroll_vertical > 20.0:
		_fail("latest notification action should return to the end and clear message unread state")
		_finish(1)
		return
	var prior_message_count := messages.size()
	var combat_message := str(hud.call("append_combat_feedback", {"kind": "request_rejected", "rejection_reason": "cooldown"}))
	if combat_message.is_empty() or (hud.call("messages") as Array).size() != prior_message_count or (hud.call("combat_log_messages") as Array).size() != 1:
		_fail("combat feedback should be registered once in combat log and never duplicated in messages")
		_finish(1)
		return
	hud.call("select_command_tab", "combat_log")
	if str(hud.call("active_command_tab")) != "combat_log" or not combat_page.visible or messages_page.visible or content.get_node("MainActionRow").visible:
		_fail("combat log should reuse the command panel's single selected page")
		_finish(1)
		return
	hud.call("select_command_tab", "operation")
	hud.call("append_combat_feedback", {"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": 12})
	if not combat_tab.text.contains("新着"):
		_fail("combat events arriving on another tab should update the combat-log unread badge")
		_finish(1)
		return
	hud.call("select_command_tab", "combat_log")
	await process_frame
	if combat_tab.text.contains("新着"):
		_fail("opening a following combat log tab should acknowledge its new entries")
		_finish(1)
		return
	hud.call("select_command_tab", "operation")
	var initial_rect := panel.get_global_rect()
	hud.call("set_command_panel_collapsed", true)
	await process_frame
	var collapsed_rect := panel.get_global_rect()
	var reserved: Array[Rect2] = hud.call("world_overlay_reserved_rects")
	if not tabs.visible or operation_tab.disabled or collapsed_rect.size.y >= initial_rect.size.y or reserved.is_empty() or not reserved.any(func(rect: Rect2): return rect == collapsed_rect):
		_fail("folded panel should keep usable tabs and reserve its actual smaller rectangle for world overlays")
		_finish(1)
		return
	hud.call("append_message", "system", "通知", "folded-unread")
	if int(hud.call("message_unread_count")) != 1 or not str(messages_tab.text).contains("未読"):
		_fail("messages arriving while the panel is folded should remain visible as unread")
		_finish(1)
		return
	hud.call("set_command_panel_collapsed", false)
	await process_frame
	if not content.get_node("MainActionRow").visible or int(hud.call("message_unread_count")) != 1:
		_fail("expanding the panel should restore its selected content and retain unread state")
		_finish(1)
		return
	hud.call("select_command_tab", "messages")
	await process_frame
	if int(hud.call("message_unread_count")) != 0:
		_fail("opening the unread messages tab should acknowledge entries when following latest")
		_finish(1)
		return
	hud.call("set_feedback", "公開通知")
	if str((hud.call("messages") as Array)[-1].get("message", "")) != "公開通知":
		_fail("existing public feedback should flow into typed messages")
		_finish(1)
		return
	hud.call("clear_messages")
	if not (hud.call("messages") as Array).is_empty() or int(hud.call("message_unread_count")) != 0:
		_fail("world reset/load/tier clear boundaries should reset old messages and unread state")
		_finish(1)
		return
	var first_duplicate := bool(hud.call("append_message", "system", "通知", "repeated-notice"))
	var second_duplicate := bool(hud.call("append_message", "system", "通知", "repeated-notice"))
	hud.call("append_message", "system", "通知", "C:\\private\\save.json user://HealerDuty/save.json")
	var sanitized_message := str((hud.call("messages") as Array)[-1].get("message", ""))
	if not first_duplicate or second_duplicate or sanitized_message.contains("C:\\") or sanitized_message.contains("user://"):
		_fail("repeated system notices should be coalesced and absolute save paths should be removed")
		_finish(1)
		return
	hud.call("clear_messages")
	for requested_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = requested_size
		await process_frame
		var rect := panel.get_global_rect()
		if rect.position.x < 0.0 or rect.end.x > float(requested_size.x) or rect.position.y < 0.0 or rect.end.y > float(requested_size.y):
			_fail("lower panel should stay inside viewport %dx%d rect=%s window=%s" % [requested_size.x, requested_size.y, str(rect), str(window.size)])
			_finish(1)
			return
		var self_rect := (hud.get_node("Layout/SelfPanel") as Control).get_global_rect()
		var hotbar_rect := (hud.get_node("Layout/HotbarPanel") as Control).get_global_rect()
		var party_rect := (hud.get_node("Layout/PartyPanel") as Control).get_global_rect()
		if rect.size.y > float(requested_size.y) * 0.22 + 1.0 or rect.intersects(self_rect) or rect.intersects(hotbar_rect) or rect.intersects(party_rect):
			_fail("lower command area should fit within the compact viewport region without HUD overlap at %dx%d rect=%s" % [requested_size.x, requested_size.y, str(rect)])
			_finish(1)
			return
		for tab_id in ["messages", "combat_log", "operation"]:
			hud.call("select_command_tab", tab_id)
			await process_frame
			var active_rect := panel.get_global_rect()
			if active_rect.position.y < 0.0 or active_rect.end.y > float(requested_size.y) or active_rect.intersects(self_rect) or active_rect.intersects(hotbar_rect) or active_rect.intersects(party_rect):
				_fail("active %s page should remain in bounds and clear the other HUD regions at %dx%d" % [tab_id, requested_size.x, requested_size.y])
				_finish(1)
				return
	print("PHASE8H_TABS_MESSAGES_LOG_OK viewports=1024x640,1280x720,1920x1080 messages=%d combat_log=%d operation_routes=12" % [(hud.call("messages") as Array).size(), (hud.call("combat_log_messages") as Array).size()])
	_finish(0)


func _fail(message: String) -> void:
	failures.append(message)
	push_error("PHASE8H_FAIL: " + message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	print("PHASE8H_VERIFY_RESULT failures=%d" % failures.size())
	quit(exit_code)


func _click_control(control: Control) -> void:
	var position := control.get_global_rect().get_center()
	var press_event := InputEventMouseButton.new()
	press_event.button_index = MOUSE_BUTTON_LEFT
	press_event.pressed = true
	press_event.position = position
	press_event.global_position = position
	get_root().push_input(press_event)
	var release_event := InputEventMouseButton.new()
	release_event.button_index = MOUSE_BUTTON_LEFT
	release_event.pressed = false
	release_event.position = position
	release_event.global_position = position
	get_root().push_input(release_event)
