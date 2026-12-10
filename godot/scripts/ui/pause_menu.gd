extends Control

signal action_requested(action: String)
signal settings_changed(settings: Dictionary)
signal routine_control_requested(slot_id: String, behavior_enabled: bool, movement_enabled: bool)
signal growth_control_requested(slot_id: String, stats_enabled: bool, skills_enabled: bool)
signal routine_reload_requested

var _main_page: VBoxContainer
var _settings_page: VBoxContainer
var _routine_page: ScrollContainer
var _routine_content: VBoxContainer
var _routine_slot_option: OptionButton
var _routine_auto_toggle: CheckButton
var _routine_movement_toggle: CheckButton
var _routine_status: Label
var _routine_manager_status: Label
var _growth_slot_option: OptionButton
var _growth_stats_toggle: CheckButton
var _growth_skills_toggle: CheckButton
var _growth_status: Label
var _resume_button: Button
var _save_button: Button
var _load_button: Button
var _backup_button: Button
var _new_game_button: Button
var _save_reason: Label
var _sync_status: Label
var _save_path: Label
var _settings_feedback: Label
var _fullscreen_toggle: CheckButton
var _fps_option: OptionButton
var _follow_rate: HSlider
var _follow_rate_value: Label
var _zoom_sensitivity: HSlider
var _zoom_sensitivity_value: Label
var _hp_warning_threshold: HSlider
var _hp_warning_value: Label
var _sfx_volume: HSlider
var _sfx_volume_value: Label
var _sfx_muted: CheckButton
var _exit_confirmation: ConfirmationDialog
var _settings: Dictionary = {}
var _settings_page_open := false
var _routine_page_open := false
var _routine_slots: Array = []
var _routine_selected_slot := ""
var _routine_auto_enabled := false
var _routine_movement_enabled := false
var _growth_slots: Array = []
var _growth_selected_slot := ""
var _growth_stats_enabled := false
var _growth_skills_enabled := false
var _pause_active := false
var _syncing_settings := false


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_settings = {
		"fullscreen": false,
		"fps_limit": 60,
		"camera_follow_rate": 10.0,
		"zoom_sensitivity": 2.0,
		"hp_warning_threshold": 10,
		"sfx_volume": 50,
		"sfx_muted": false,
		"player_behavior_slot_id": "",
		"player_growth_slot_id": "",
	}
	_build_ui()
	hide()


func _build_ui() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var backdrop := ColorRect.new()
	backdrop.name = "Backdrop"
	backdrop.color = Color(0.015, 0.025, 0.04, 0.68)
	backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	backdrop.mouse_filter = Control.MOUSE_FILTER_STOP
	add_child(backdrop)

	var panel := PanelContainer.new()
	panel.name = "Panel"
	panel.set_anchors_preset(Control.PRESET_CENTER)
	panel.offset_left = -288.0
	panel.offset_top = -248.0
	panel.offset_right = 288.0
	panel.offset_bottom = 248.0
	_apply_panel_style(panel)
	add_child(panel)
	var pages := VBoxContainer.new()
	pages.name = "Pages"
	pages.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pages.size_flags_vertical = Control.SIZE_EXPAND_FILL
	pages.add_theme_constant_override("separation", 8)
	panel.add_child(pages)

	_main_page = VBoxContainer.new()
	_main_page.name = "Main"
	_main_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_main_page.add_theme_constant_override("separation", 6)
	pages.add_child(_main_page)
	_resume_button = _plain_button("ResumeButton", "ゲームに戻る")
	_resume_button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_resume_button.custom_minimum_size = Vector2(0, 48)
	_resume_button.add_theme_font_size_override("font_size", 18)
	_resume_button.pressed.connect(func(): action_requested.emit("resume"))
	_apply_resume_button_style(_resume_button)
	_main_page.add_child(_resume_button)
	var title := Label.new()
	title.text = "ポーズ"
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_font_size_override("font_size", 22)
	_main_page.add_child(title)
	var subtitle := Label.new()
	subtitle.text = "Escapeで戻る"
	subtitle.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	subtitle.add_theme_font_size_override("font_size", 11)
	subtitle.add_theme_color_override("font_color", Color(0.72, 0.8, 0.82, 1.0))
	_main_page.add_child(subtitle)
	var actions := GridContainer.new()
	actions.name = "Actions"
	actions.columns = 2
	actions.add_theme_constant_override("h_separation", 6)
	actions.add_theme_constant_override("v_separation", 4)
	_main_page.add_child(actions)
	_save_button = _menu_button(actions, "SaveButton", "保存", "save")
	_load_button = _menu_button(actions, "LoadButton", "読込", "load")
	_backup_button = _menu_button(actions, "BackupButton", "backup復元", "backup")
	_new_game_button = _menu_button(actions, "NewGameButton", "新規開始", "new_game")
	_menu_button(actions, "SettingsButton", "設定", "settings")
	_menu_button(actions, "RoutinesButton", "ルーチン", "routines")
	_menu_button(actions, "HelpButton", "操作説明", "help")
	_menu_button(actions, "ProgressionButton", "育成・スキル", "progression")
	_menu_button(actions, "InventoryButton", "所持品・装備", "inventory")
	_menu_button(actions, "ShopButton", "商店", "shop")
	_menu_button(actions, "ExitButton", "終了", "exit")
	_sync_status = Label.new()
	_sync_status.name = "SpatialSyncStatus"
	_sync_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_sync_status.add_theme_font_size_override("font_size", 11)
	_sync_status.add_theme_color_override("font_color", Color("#ffd19b"))
	_sync_status.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_main_page.add_child(_sync_status)
	_save_reason = Label.new()
	_save_reason.name = "SaveBoundaryReason"
	_save_reason.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_save_reason.add_theme_font_size_override("font_size", 11)
	_save_reason.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_main_page.add_child(_save_reason)
	_save_path = Label.new()
	_save_path.name = "SavePath"
	_save_path.add_theme_font_size_override("font_size", 9)
	_save_path.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_save_path.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_main_page.add_child(_save_path)

	_settings_page = VBoxContainer.new()
	_settings_page.name = "Settings"
	_settings_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_settings_page.add_theme_constant_override("separation", 8)
	_settings_page.hide()
	pages.add_child(_settings_page)
	var settings_title := Label.new()
	settings_title.text = "設定"
	settings_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	settings_title.add_theme_font_size_override("font_size", 20)
	_settings_page.add_child(settings_title)
	var window_row := HBoxContainer.new()
	window_row.add_child(_setting_label("表示モード", 180))
	_fullscreen_toggle = CheckButton.new()
	_fullscreen_toggle.name = "FullscreenToggle"
	_fullscreen_toggle.text = "フルスクリーン"
	_fullscreen_toggle.focus_mode = Control.FOCUS_NONE
	_fullscreen_toggle.toggled.connect(_on_fullscreen_toggled)
	window_row.add_child(_fullscreen_toggle)
	_settings_page.add_child(window_row)
	var fps_row := HBoxContainer.new()
	fps_row.add_child(_setting_label("FPS上限", 180))
	_fps_option = OptionButton.new()
	_fps_option.name = "FpsLimit"
	_fps_option.custom_minimum_size = Vector2(170, 32)
	_fps_option.focus_mode = Control.FOCUS_NONE
	for limit in [30, 60, 120, 0]:
		_fps_option.add_item("無制限" if limit == 0 else "%d FPS" % limit)
		_fps_option.set_item_metadata(_fps_option.item_count - 1, limit)
	_fps_option.item_selected.connect(_on_fps_selected)
	fps_row.add_child(_fps_option)
	_settings_page.add_child(fps_row)
	var follow_row := HBoxContainer.new()
	follow_row.add_child(_setting_label("カメラ追従速度", 180))
	_follow_rate = _setting_slider(1.0, 10.0, 0.5, "CameraFollowRate")
	_follow_rate.value_changed.connect(_on_follow_rate_changed)
	follow_row.add_child(_follow_rate)
	_follow_rate_value = _setting_value_label()
	follow_row.add_child(_follow_rate_value)
	_settings_page.add_child(follow_row)
	var zoom_row := HBoxContainer.new()
	zoom_row.add_child(_setting_label("ズーム感度", 180))
	_zoom_sensitivity = _setting_slider(0.5, 5.0, 0.5, "ZoomSensitivity")
	_zoom_sensitivity.value_changed.connect(_on_zoom_sensitivity_changed)
	zoom_row.add_child(_zoom_sensitivity)
	_zoom_sensitivity_value = _setting_value_label()
	zoom_row.add_child(_zoom_sensitivity_value)
	_settings_page.add_child(zoom_row)
	var hp_row := HBoxContainer.new()
	hp_row.add_child(_setting_label("HP警告閾値", 160))
	_hp_warning_threshold = _setting_slider(5.0, 30.0, 1.0, "HpWarningThreshold")
	_hp_warning_threshold.name = "HpWarningThreshold"
	_hp_warning_threshold.custom_minimum_size = Vector2(190, 28)
	_hp_warning_threshold.tooltip_text = "仲間HPは許可された丸め割合で判定します。閾値ちょうどは緑です。"
	_hp_warning_threshold.value_changed.connect(_on_hp_warning_threshold_changed)
	hp_row.add_child(_hp_warning_threshold)
	_hp_warning_value = _setting_value_label()
	_hp_warning_value.name = "HpWarningValue"
	hp_row.add_child(_hp_warning_value)
	var hp_note := Label.new()
	hp_note.text = "丸め割合で閾値未満を赤。未習得HPには適用しません。"
	hp_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	hp_note.add_theme_font_size_override("font_size", 10)
	hp_note.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hp_row.add_child(hp_note)
	_settings_page.add_child(hp_row)
	var sfx_row := HBoxContainer.new()
	sfx_row.add_child(_setting_label("効果音音量", 160))
	_sfx_volume = _setting_slider(0.0, 100.0, 1.0, "SfxVolume")
	_sfx_volume.name = "SfxVolume"
	_sfx_volume.tooltip_text = "戦闘効果音の音量。0%で無音になります。"
	_sfx_volume.value_changed.connect(_on_sfx_volume_changed)
	sfx_row.add_child(_sfx_volume)
	_sfx_volume_value = _setting_value_label()
	_sfx_volume_value.name = "SfxVolumeValue"
	sfx_row.add_child(_sfx_volume_value)
	_settings_page.add_child(sfx_row)
	_sfx_muted = CheckButton.new()
	_sfx_muted.name = "SfxMuted"
	_sfx_muted.text = "効果音をミュート"
	_sfx_muted.focus_mode = Control.FOCUS_NONE
	_sfx_muted.toggled.connect(_on_sfx_muted_toggled)
	_settings_page.add_child(_sfx_muted)
	_settings_feedback = Label.new()
	_settings_feedback.name = "SettingsFeedback"
	_settings_feedback.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_settings_page.add_child(_settings_feedback)
	var settings_buttons := HBoxContainer.new()
	var back_button := _plain_button("SettingsBackButton", "戻る")
	back_button.pressed.connect(show_main)
	settings_buttons.add_child(back_button)
	_settings_page.add_child(settings_buttons)

	_routine_page = ScrollContainer.new()
	_routine_page.name = "Routines"
	_routine_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_routine_page.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_routine_page.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_routine_page.add_theme_constant_override("separation", 10)
	_routine_page.hide()
	pages.add_child(_routine_page)
	_routine_content = VBoxContainer.new()
	_routine_content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_routine_content.add_theme_constant_override("separation", 8)
	_routine_page.add_child(_routine_content)
	var routine_title := Label.new()
	routine_title.text = "プレイヤー行動ルーチン"
	routine_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	routine_title.add_theme_font_size_override("font_size", 20)
	_routine_content.add_child(routine_title)
	var routine_description := Label.new()
	routine_description.text = "習得済みskillと公開情報を使います。手動skillと移動入力が優先されます。外部routineは実行ファイル横の routines/ で編集できます。"
	routine_description.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	routine_description.add_theme_font_size_override("font_size", 12)
	_routine_content.add_child(routine_description)
	_routine_manager_status = Label.new()
	_routine_manager_status.name = "RoutineManagerStatus"
	_routine_manager_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_routine_manager_status.custom_minimum_size.y = 56
	_routine_manager_status.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_routine_content.add_child(_routine_manager_status)
	var slot_row := HBoxContainer.new()
	slot_row.add_child(_setting_label("行動slot", 130))
	_routine_slot_option = OptionButton.new()
	_routine_slot_option.name = "PlayerBehaviorSlot"
	_routine_slot_option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_routine_slot_option.focus_mode = Control.FOCUS_NONE
	_routine_slot_option.item_selected.connect(_on_routine_slot_selected)
	slot_row.add_child(_routine_slot_option)
	_routine_content.add_child(slot_row)
	_routine_auto_toggle = CheckButton.new()
	_routine_auto_toggle.name = "PlayerBehaviorEnabled"
	_routine_auto_toggle.text = "行動ルーチンを有効化"
	_routine_auto_toggle.focus_mode = Control.FOCUS_NONE
	_routine_auto_toggle.toggled.connect(_on_routine_auto_toggled)
	_routine_content.add_child(_routine_auto_toggle)
	_routine_movement_toggle = CheckButton.new()
	_routine_movement_toggle.name = "PlayerAutoMovementEnabled"
	_routine_movement_toggle.text = "選択中の交戦対象へ自動移動"
	_routine_movement_toggle.focus_mode = Control.FOCUS_NONE
	_routine_movement_toggle.toggled.connect(_on_routine_movement_toggled)
	_routine_content.add_child(_routine_movement_toggle)
	_routine_status = Label.new()
	_routine_status.name = "PlayerRoutineStatus"
	_routine_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_routine_status.custom_minimum_size.y = 42
	_routine_status.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_routine_content.add_child(_routine_status)
	var growth_title := Label.new()
	growth_title.text = "育成ルーチン"
	growth_title.add_theme_font_size_override("font_size", 15)
	_routine_content.add_child(growth_title)
	var growth_slot_row := HBoxContainer.new()
	growth_slot_row.add_child(_setting_label("育成slot", 130))
	_growth_slot_option = OptionButton.new()
	_growth_slot_option.name = "PlayerGrowthSlot"
	_growth_slot_option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_growth_slot_option.focus_mode = Control.FOCUS_NONE
	_growth_slot_option.item_selected.connect(_on_growth_slot_selected)
	growth_slot_row.add_child(_growth_slot_option)
	_routine_content.add_child(growth_slot_row)
	var growth_toggle_row := HBoxContainer.new()
	_growth_stats_toggle = CheckButton.new()
	_growth_stats_toggle.name = "PlayerGrowthStatsEnabled"
	_growth_stats_toggle.text = "能力値を自動配分"
	_growth_stats_toggle.focus_mode = Control.FOCUS_NONE
	_growth_stats_toggle.toggled.connect(_on_growth_stats_toggled)
	growth_toggle_row.add_child(_growth_stats_toggle)
	_growth_skills_toggle = CheckButton.new()
	_growth_skills_toggle.name = "PlayerGrowthSkillsEnabled"
	_growth_skills_toggle.text = "スキルを自動習得"
	_growth_skills_toggle.focus_mode = Control.FOCUS_NONE
	_growth_skills_toggle.toggled.connect(_on_growth_skills_toggled)
	growth_toggle_row.add_child(_growth_skills_toggle)
	_routine_content.add_child(growth_toggle_row)
	_growth_status = Label.new()
	_growth_status.name = "PlayerGrowthStatus"
	_growth_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_growth_status.custom_minimum_size.y = 34
	_growth_status.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_routine_content.add_child(_growth_status)
	var routine_buttons := HBoxContainer.new()
	var routine_reload := _plain_button("RoutineReloadButton", "ルーチン再読込")
	routine_reload.pressed.connect(func(): routine_reload_requested.emit())
	routine_buttons.add_child(routine_reload)
	var routine_stop := _plain_button("RoutineStopButton", "停止")
	routine_stop.pressed.connect(_stop_player_routine)
	routine_buttons.add_child(routine_stop)
	var growth_stop := _plain_button("GrowthRoutineStopButton", "育成停止")
	growth_stop.pressed.connect(_stop_growth_routine)
	routine_buttons.add_child(growth_stop)
	var routine_back := _plain_button("RoutineBackButton", "戻る")
	routine_back.pressed.connect(show_main)
	routine_buttons.add_child(routine_back)
	_routine_content.add_child(routine_buttons)

	_exit_confirmation = ConfirmationDialog.new()
	_exit_confirmation.name = "ExitConfirmation"
	_exit_confirmation.title = "終了確認"
	_exit_confirmation.dialog_text = "HealerDutyを終了しますか？保存していない進捗は失われます。"
	_exit_confirmation.confirmed.connect(func(): action_requested.emit("quit_confirmed"))
	_exit_confirmation.get_ok_button().text = "終了"
	var cancel_button := _exit_confirmation.get_cancel_button()
	if cancel_button != null:
		cancel_button.text = "戻る"
	add_child(_exit_confirmation)


func _menu_button(parent: GridContainer, node_name: String, text_value: String, action: String) -> Button:
	var button := _plain_button(node_name, text_value)
	button.custom_minimum_size = Vector2(260, 34)
	button.pressed.connect(_on_menu_action.bind(action))
	parent.add_child(button)
	return button


func _plain_button(node_name: String, text_value: String) -> Button:
	var button := Button.new()
	button.name = node_name
	button.text = text_value
	button.focus_mode = Control.FOCUS_NONE
	button.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	return button


func _setting_label(text_value: String, minimum_width: float) -> Label:
	var label := Label.new()
	label.text = text_value
	label.custom_minimum_size.x = minimum_width
	return label


func _setting_slider(minimum: float, maximum: float, step: float, node_name: String) -> HSlider:
	var slider := HSlider.new()
	slider.name = node_name
	slider.min_value = minimum
	slider.max_value = maximum
	slider.step = step
	slider.custom_minimum_size = Vector2(220, 28)
	slider.focus_mode = Control.FOCUS_NONE
	return slider


func _setting_value_label() -> Label:
	var label := Label.new()
	label.custom_minimum_size.x = 48
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	return label


func set_settings(settings: Dictionary) -> void:
	_settings = settings.duplicate(true)
	_syncing_settings = true
	_fullscreen_toggle.button_pressed = bool(_settings.get("fullscreen", false))
	var fps_limit := int(_settings.get("fps_limit", 60))
	for index in _fps_option.item_count:
		if int(_fps_option.get_item_metadata(index)) == fps_limit:
			_fps_option.select(index)
	_follow_rate.value = float(_settings.get("camera_follow_rate", 10.0))
	_follow_rate_value.text = "%.1f" % _follow_rate.value
	_zoom_sensitivity.value = float(_settings.get("zoom_sensitivity", 2.0))
	_zoom_sensitivity_value.text = "%.1f" % _zoom_sensitivity.value
	_hp_warning_threshold.set_value_no_signal(int(_settings.get("hp_warning_threshold", 10)))
	_hp_warning_value.text = "%d%%" % int(_hp_warning_threshold.value)
	_sfx_volume.set_value_no_signal(int(_settings.get("sfx_volume", 50)))
	_sfx_volume_value.text = "%d%%" % int(_sfx_volume.value)
	_sfx_muted.set_pressed_no_signal(bool(_settings.get("sfx_muted", false)))
	_syncing_settings = false


func set_save_state(path: String, has_primary: bool, has_backup: bool, allowed: bool, recovery_available: bool, reason: String, sync_pending: bool, sync_error: String) -> void:
	var can_manage := allowed or recovery_available
	_resume_button.disabled = sync_pending
	_resume_button.tooltip_text = "空間同期が完了してから再開できます。" if sync_pending else "ゲームを再開します。"
	_save_button.disabled = not allowed
	_load_button.disabled = not can_manage or not has_primary
	_backup_button.disabled = not can_manage or not has_backup
	_new_game_button.disabled = not can_manage
	_save_reason.text = reason if not reason.is_empty() else "保存は通常fieldの非戦闘tick境界で利用できます。"
	_save_path.text = "保存先: " + path if not path.is_empty() else ""
	_save_path.visible = not path.is_empty()
	_sync_status.visible = sync_pending
	if sync_pending:
		_sync_status.text = sync_error if not sync_error.is_empty() else "空間同期中です。worldの時間は止まっています。"
		_save_reason.text = "空間同期完了後に保存・読込操作を利用できます。"
	if not allowed:
		_save_button.tooltip_text = reason
		_load_button.tooltip_text = reason
		_backup_button.tooltip_text = reason
		_new_game_button.tooltip_text = reason
	else:
		_save_button.tooltip_text = "通常fieldを保存します。"
		_load_button.tooltip_text = "保存slotからfieldを復元します。"
		_backup_button.tooltip_text = "直前backupをfieldへ復元します。"
		_new_game_button.tooltip_text = "既存save slotを保持したまま新しいfieldを開始します。"


func set_settings_feedback(message: String) -> void:
	_settings_feedback.text = message


func open_for_pause() -> void:
	_pause_active = true
	show_main()


func close_pause_menu() -> void:
	_pause_active = false
	_settings_page_open = false
	_routine_page_open = false
	hide()
	_main_page.show()
	_settings_page.hide()
	_routine_page.hide()


func open_external_view() -> void:
	_pause_active = true
	hide()


func return_to_pause_menu() -> void:
	if _pause_active:
		show_main()


func show_main() -> void:
	_settings_page_open = false
	_routine_page_open = false
	_main_page.show()
	_settings_page.hide()
	_routine_page.hide()
	show()


func show_settings() -> void:
	_settings_page_open = true
	_routine_page_open = false
	_main_page.hide()
	_routine_page.hide()
	_settings_page.show()
	show()


func show_routines() -> void:
	_routine_page_open = true
	_settings_page_open = false
	_main_page.hide()
	_settings_page.hide()
	_routine_page.show()
	show()


func set_routine_state(slots: Array, selected_slot: String, behavior_enabled: bool, movement_enabled: bool, status_text: String) -> void:
	_routine_slots = slots.duplicate(true)
	_routine_selected_slot = selected_slot
	_routine_auto_enabled = behavior_enabled
	_routine_movement_enabled = movement_enabled
	_routine_status.text = status_text
	_routine_slot_option.clear()
	_routine_slot_option.add_item("未選択")
	_routine_slot_option.set_item_metadata(0, "")
	var selected_index := 0
	for slot in _routine_slots:
		if not slot is Dictionary:
			continue
		var slot_id := str(slot.get("slot_id", ""))
		if slot_id.is_empty():
			continue
		_routine_slot_option.add_item(str(slot.get("display_name", slot_id)))
		_routine_slot_option.set_item_metadata(_routine_slot_option.item_count - 1, slot_id)
		if slot_id == selected_slot:
			selected_index = _routine_slot_option.item_count - 1
	_routine_slot_option.select(selected_index)
	_routine_auto_toggle.set_pressed_no_signal(behavior_enabled)
	_routine_movement_toggle.set_pressed_no_signal(movement_enabled)
	_routine_auto_toggle.disabled = selected_index == 0
	_routine_movement_toggle.disabled = selected_index == 0 or not behavior_enabled


func set_routine_manager_status(status_text: String) -> void:
	_routine_manager_status.text = status_text


func set_growth_routine_state(slots: Array, selected_slot: String, stats_enabled: bool, skills_enabled: bool, status_text: String) -> void:
	_growth_slots = slots.duplicate(true)
	_growth_selected_slot = selected_slot
	_growth_stats_enabled = stats_enabled
	_growth_skills_enabled = skills_enabled
	_growth_slot_option.clear()
	_growth_slot_option.add_item("未選択")
	_growth_slot_option.set_item_metadata(0, "")
	var selected_index := 0
	for slot in slots:
		if not slot is Dictionary:
			continue
		var slot_id := str(slot.get("slot_id", ""))
		if slot_id.is_empty():
			continue
		_growth_slot_option.add_item(str(slot.get("display_name", slot_id)))
		_growth_slot_option.set_item_metadata(_growth_slot_option.item_count - 1, slot_id)
		if slot_id == selected_slot:
			selected_index = _growth_slot_option.item_count - 1
	_growth_slot_option.select(selected_index)
	_growth_stats_toggle.set_pressed_no_signal(stats_enabled)
	_growth_skills_toggle.set_pressed_no_signal(skills_enabled)
	_growth_stats_toggle.disabled = selected_index == 0
	_growth_skills_toggle.disabled = selected_index == 0
	_growth_status.text = status_text


func is_pause_active() -> bool:
	return _pause_active


func is_settings_open() -> bool:
	return _settings_page_open


func is_routines_open() -> bool:
	return _routine_page_open


func has_exit_confirmation() -> bool:
	return _exit_confirmation.visible


func handle_escape() -> bool:
	if _exit_confirmation.visible:
		_exit_confirmation.hide()
		return true
	if _settings_page_open:
		show_main()
		return true
	if _routine_page_open:
		show_main()
		return true
	return false


func cancel_exit_confirmation() -> void:
	_exit_confirmation.hide()


func _on_menu_action(action: String) -> void:
	match action:
		"settings":
			show_settings()
		"routines":
			show_routines()
		"exit":
			_exit_confirmation.popup_centered(Vector2i(480, 170))
		_:
			action_requested.emit(action)


func _on_routine_slot_selected(index: int) -> void:
	if index < 0 or index >= _routine_slot_option.item_count:
		return
	var slot_id := str(_routine_slot_option.get_item_metadata(index))
	_routine_selected_slot = slot_id
	_settings["player_behavior_slot_id"] = slot_id
	settings_changed.emit(_settings.duplicate(true))
	routine_control_requested.emit(slot_id, _routine_auto_enabled, _routine_movement_enabled)


func _on_routine_auto_toggled(enabled: bool) -> void:
	_routine_auto_enabled = enabled and not _routine_selected_slot.is_empty()
	if not _routine_auto_enabled:
		_routine_movement_enabled = false
		_routine_movement_toggle.set_pressed_no_signal(false)
	_routine_movement_toggle.disabled = not _routine_auto_enabled
	routine_control_requested.emit(_routine_selected_slot, _routine_auto_enabled, _routine_movement_enabled)


func _on_routine_movement_toggled(enabled: bool) -> void:
	_routine_movement_enabled = enabled and _routine_auto_enabled
	routine_control_requested.emit(_routine_selected_slot, _routine_auto_enabled, _routine_movement_enabled)


func _stop_player_routine() -> void:
	_routine_auto_enabled = false
	_routine_movement_enabled = false
	_routine_auto_toggle.set_pressed_no_signal(false)
	_routine_movement_toggle.set_pressed_no_signal(false)
	_routine_movement_toggle.disabled = true
	routine_control_requested.emit(_routine_selected_slot, false, false)


func _on_growth_slot_selected(index: int) -> void:
	if index < 0 or index >= _growth_slot_option.item_count:
		return
	_growth_selected_slot = str(_growth_slot_option.get_item_metadata(index))
	_settings["player_growth_slot_id"] = _growth_selected_slot
	settings_changed.emit(_settings.duplicate(true))
	growth_control_requested.emit(_growth_selected_slot, _growth_stats_enabled, _growth_skills_enabled)


func _on_growth_stats_toggled(enabled: bool) -> void:
	_growth_stats_enabled = enabled and not _growth_selected_slot.is_empty()
	growth_control_requested.emit(_growth_selected_slot, _growth_stats_enabled, _growth_skills_enabled)


func _on_growth_skills_toggled(enabled: bool) -> void:
	_growth_skills_enabled = enabled and not _growth_selected_slot.is_empty()
	growth_control_requested.emit(_growth_selected_slot, _growth_stats_enabled, _growth_skills_enabled)


func _stop_growth_routine() -> void:
	_growth_stats_enabled = false
	_growth_skills_enabled = false
	_growth_stats_toggle.set_pressed_no_signal(false)
	_growth_skills_toggle.set_pressed_no_signal(false)
	growth_control_requested.emit(_growth_selected_slot, false, false)


func _on_fullscreen_toggled(value: bool) -> void:
	_update_setting("fullscreen", value)


func _on_fps_selected(index: int) -> void:
	if index >= 0 and index < _fps_option.item_count:
		_update_setting("fps_limit", int(_fps_option.get_item_metadata(index)))


func _on_follow_rate_changed(value: float) -> void:
	_follow_rate_value.text = "%.1f" % value
	_update_setting("camera_follow_rate", value)


func _on_zoom_sensitivity_changed(value: float) -> void:
	_zoom_sensitivity_value.text = "%.1f" % value
	_update_setting("zoom_sensitivity", value)


func _on_hp_warning_threshold_changed(value: float) -> void:
	_hp_warning_value.text = "%d%%" % int(value)
	_update_setting("hp_warning_threshold", int(value))


func _on_sfx_volume_changed(value: float) -> void:
	_sfx_volume_value.text = "%d%%" % int(value)
	_update_setting("sfx_volume", int(value))


func _on_sfx_muted_toggled(value: bool) -> void:
	_update_setting("sfx_muted", value)


func _update_setting(key: String, value: Variant) -> void:
	if _syncing_settings:
		return
	_settings[key] = value
	settings_changed.emit(_settings.duplicate(true))


func _apply_panel_style(panel: PanelContainer) -> void:
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.035, 0.055, 0.075, 0.94)
	style.border_color = Color(0.54, 0.7, 0.73, 0.82)
	style.set_border_width_all(1)
	style.set_corner_radius_all(8)
	style.content_margin_left = 14.0
	style.content_margin_right = 14.0
	style.content_margin_top = 12.0
	style.content_margin_bottom = 12.0
	panel.add_theme_stylebox_override("panel", style)


func _apply_resume_button_style(button: Button) -> void:
	var normal := StyleBoxFlat.new()
	normal.bg_color = Color("#256b4b")
	normal.border_color = Color("#88e2ac")
	normal.set_border_width_all(1)
	normal.set_corner_radius_all(5)
	var hover := normal.duplicate() as StyleBoxFlat
	hover.bg_color = Color("#31865f")
	var pressed := normal.duplicate() as StyleBoxFlat
	pressed.bg_color = Color("#1b563c")
	button.add_theme_stylebox_override("normal", normal)
	button.add_theme_stylebox_override("hover", hover)
	button.add_theme_stylebox_override("pressed", pressed)
