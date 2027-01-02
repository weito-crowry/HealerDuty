extends CanvasLayer

signal entity_selected(entity_id: int)
signal sense_requested
signal practice_damage_requested
signal practice_poison_requested
signal training_reset_requested
signal combat_start_requested
signal combat_retreat_requested
signal boss_rechallenge_requested
signal party_order_requested(order: String)
signal camp_rescue_requested
signal hunting_mode_requested(mode: String)
signal autonomous_hunting_toggle_requested
signal skill_requested(skill_id: String)
signal warp_memo_requested
signal skill_rank_use_requested(skill_id: String, rank: int)
signal skill_rank_selection_requested(skill_id: String, rank: int)
signal skill_node_learn_requested(node_id: String)
signal progression_allocate_requested(stat: String, count: int)
signal job_change_requested
signal item_use_requested(item_id: String)
signal shop_buy_requested(shop_id: String, item_id: String, quantity: int)
signal stack_sell_requested(shop_id: String, item_id: String, quantity: int)
signal equipment_sell_requested(shop_id: String, item_id: String, instance_id: int)
signal equipment_equip_requested(instance_id: int)
signal equipment_unequip_requested(slot: String)
signal perception_axis_set(axis: String, tier: String)
signal perception_axis_advance(axis: String)
signal perception_axis_reset(axis: String)
signal save_requested
signal load_requested
signal backup_restore_requested
signal new_game_requested
signal pause_requested
signal resume_requested
signal pause_action_requested(action: String)
signal settings_changed(settings: Dictionary)
signal routine_control_requested(slot_id: String, behavior_enabled: bool, movement_enabled: bool)
signal growth_control_requested(slot_id: String, stats_enabled: bool, skills_enabled: bool)
signal routine_management_refresh_requested
signal routine_reload_requested

const PARTY_ROW_SCENE := preload("res://scenes/ui/party_member_row.tscn")
const SKILL_SLOT_SCENE := preload("res://scenes/ui/skill_slot.tscn")
const SkillSlot = preload("res://scripts/ui/skill_slot.gd")
const PauseMenu = preload("res://scripts/ui/pause_menu.gd")
const SkillTreeGraph = preload("res://scripts/ui/skill_tree_graph.gd")
const HealthBarStyle = preload("res://scripts/ui/health_bar_style.gd")
const NUMBERED_SKILLS := [
	["1", "al_heal", 1], ["2", "quick_heal"], ["3", "al_heal"], ["4", "magic_bolt"],
	["5", "regen"], ["6", "barrier"], ["7", "custom_damage_blessing"], ["8", "protection"],
	["9", "poison"], ["0", "cleanse"],
]
const AUXILIARY_SKILLS := [["U", "resurrection"], ["M", "meditation"], ["T", "taunt"], ["R", "fade"]]
const MAX_COMBAT_LOG_ENTRIES := 150
const PERCEPTION_AXIS_ROWS := {
	"hp": "HpAxisRow",
	"mana": "ManaAxisRow",
	"statuses": "StatusesAxisRow",
	"threat": "ThreatAxisRow",
	"telegraph": "TelegraphAxisRow",
}

@onready var ui_root: Control = $Layout
@onready var command_panel: PanelContainer = $Layout/CommandPanel
@onready var command_content: VBoxContainer = $Layout/CommandPanel/Content
@onready var command_tab_header: HBoxContainer = $Layout/CommandPanel/Content/TabHeader
@onready var operation_tab_button: Button = $Layout/CommandPanel/Content/TabHeader/OperationTab
@onready var messages_tab_button: Button = $Layout/CommandPanel/Content/TabHeader/MessagesTab
@onready var combat_log_tab_button: Button = $Layout/CommandPanel/Content/TabHeader/CombatLogTab
@onready var command_status_summary: Label = $Layout/CommandPanel/Content/TabHeader/StatusSummary
@onready var message_preview: Label = $Layout/CommandPanel/Content/TabHeader/MessagePreview
@onready var combat_feedback_preview: Label = $Layout/CommandPanel/Content/CombatFeedbackPreview
@onready var fold_command_button: Button = $Layout/CommandPanel/Content/TabHeader/FoldButton
@onready var messages_page: VBoxContainer = $Layout/CommandPanel/Content/MessagesPage
@onready var message_rows: VBoxContainer = $Layout/CommandPanel/Content/MessagesPage/MessageViewport/MessageScroll/Rows
@onready var message_scroll: ScrollContainer = $Layout/CommandPanel/Content/MessagesPage/MessageViewport/MessageScroll
@onready var message_latest_button: Button = $Layout/CommandPanel/Content/MessagesPage/LatestEntries
@onready var combat_log_page: VBoxContainer = $Layout/CommandPanel/Content/CombatLogPage
@onready var party_panel: PanelContainer = $Layout/PartyPanel
@onready var party_rows: VBoxContainer = $Layout/PartyPanel/Content/PartyRows
@onready var world_overlay_layer: Control = $Layout/WorldOverlayLayer
@onready var target_panel: PanelContainer = $Layout/TargetPanel
@onready var target_name: Label = $Layout/TargetPanel/Content/IdentityRow/TargetName
@onready var target_role: Label = $Layout/TargetPanel/Content/IdentityRow/TargetRole
@onready var target_life_state: Label = $Layout/TargetPanel/Content/IdentityRow/TargetLifeState
@onready var target_health_bar: ProgressBar = $Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar
@onready var target_health_text: Label = $Layout/TargetPanel/Content/TargetHealthRow/TargetHealthText
@onready var target_mana_row: HBoxContainer = $Layout/TargetPanel/Content/TargetManaRow
@onready var target_mana_bar: ProgressBar = $Layout/TargetPanel/Content/TargetManaRow/TargetManaBar
@onready var target_mana_text: Label = $Layout/TargetPanel/Content/TargetManaRow/TargetManaText
@onready var target_status: Label = $Layout/TargetPanel/Content/TargetStatus
@onready var threat_target: Label = $Layout/TargetPanel/Content/ThreatTarget
@onready var combat_state: Label = $Layout/CommandPanel/Content/StatusRow/CombatState
@onready var party_mode: Label = $Layout/CommandPanel/Content/StatusRow/PartyMode
@onready var hunting_status: Label = $Layout/CommandPanel/Content/StatusRow/HuntingStatus
@onready var practice_panel: PanelContainer = $Layout/PracticePanel
@onready var report_panel: PanelContainer = $Layout/ReportPanel
@onready var progression_panel: PanelContainer = $Layout/ProgressionPanel
@onready var report_toggle: Button = $Layout/CommandPanel/Content/UtilityRow/ReportToggle
@onready var practice_toggle: Button = $Layout/CommandPanel/Content/UtilityRow/PracticeToggle
@onready var progression_toggle: Button = $Layout/CommandPanel/Content/UtilityRow/ProgressionToggle
@onready var teleport_button: Button = $Layout/CommandPanel/Content/UtilityRow/TeleportButton
@onready var warp_button: Button = $Layout/CommandPanel/Content/UtilityRow/WarpButton
@onready var warp_memo_button: Button = $Layout/CommandPanel/Content/UtilityRow/WarpMemoButton
@onready var holy_water_button: Button = $Layout/CommandPanel/Content/UtilityRow/HolyWaterButton
@onready var boss_rechallenge_button: Button = $Layout/CommandPanel/Content/UtilityRow/BossRechallengeButton
@onready var combat_log_rows: VBoxContainer = $Layout/CommandPanel/Content/CombatLogPage/LogViewport/LogScroll/Rows
@onready var combat_log_scroll: ScrollContainer = $Layout/CommandPanel/Content/CombatLogPage/LogViewport/LogScroll
@onready var progression_scroll: ScrollContainer = $Layout/ProgressionPanel/Content/ProgressionScroll
@onready var progression_class_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/ClassAndLevel
@onready var progression_base_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/BaseXpLabel
@onready var progression_base_bar: ProgressBar = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/BaseXpBar
@onready var progression_job_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/JobXpLabel
@onready var progression_job_bar: ProgressBar = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/JobXpBar
@onready var progression_points_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/PointsLabel
@onready var progression_stats_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/StatsLabel
@onready var progression_stat_select: OptionButton = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/StatSelect
@onready var progression_count: SpinBox = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/Count
@onready var progression_allocate_button: Button = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/AllocateButton
@onready var progression_allocation_status: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationStatus
@onready var progression_wallet_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/WalletLabel
@onready var progression_items_label: Label = $Layout/ProgressionPanel/Content/ProgressionScroll/Items/ItemsLabel
@onready var progression_items: VBoxContainer = $Layout/ProgressionPanel/Content/ProgressionScroll/Items
@onready var log_latest_button: Button = $Layout/CommandPanel/Content/CombatLogPage/LatestEntries
@onready var self_name: Label = $Layout/SelfPanel/Content/IdentityRow/SelfName
@onready var self_level: Label = $Layout/SelfPanel/Content/IdentityRow/SelfLevel
@onready var self_health_bar: ProgressBar = $Layout/SelfPanel/Content/SelfHealthRow/SelfHealthBar
@onready var self_health_text: Label = $Layout/SelfPanel/Content/SelfHealthRow/SelfHealthText
@onready var self_mana_row: HBoxContainer = $Layout/SelfPanel/Content/SelfManaRow
@onready var self_mana_bar: ProgressBar = $Layout/SelfPanel/Content/SelfManaRow/SelfManaBar
@onready var self_mana_text: Label = $Layout/SelfPanel/Content/SelfManaRow/SelfManaText
@onready var self_status: Label = $Layout/SelfPanel/Content/SelfStatus
@onready var cast_status: Label = $Layout/HotbarPanel/Content/CastRow/CastStatus
@onready var cast_progress: ProgressBar = $Layout/HotbarPanel/Content/CastRow/CastProgress
@onready var cooldown_summary: Label = $Layout/HotbarPanel/Content/CooldownSummary
@onready var perception_summary: Label = $Layout/HotbarPanel/Content/PerceptionSummary
@onready var telegraph_summary: Label = $Layout/TargetPanel/Content/TelegraphSummary
var _current_view: Dictionary = {}
var _selected_entity_id := -1
var _skills_by_id: Dictionary = {}
var _skill_slots: Array[Control] = []
var _combat_log_messages: Array[String] = []
var _messages: Array[Dictionary] = []
var _last_combat_log_repeat := 1
var _next_log_row_id := 0
var _last_rejection_key := ""
var _active_dock := ""
var _active_command_tab := "operation"
var _report_seen_key := ""
var _progression_state: Dictionary = {}
var _skill_tree_signature := ""
var _inventory_signature := ""
var _skill_presentation_signature := ""
var _skill_tree_view: Dictionary = {}
var _shop_view: Array = []
var _progression_extra_root: VBoxContainer
var _skill_tree_rows: HBoxContainer
var _inventory_rows: VBoxContainer
var _shop_rows: VBoxContainer
var _progression_backdrop: ColorRect
var _progression_tabs: HBoxContainer
var _progression_pages: Dictionary = {}
var _progression_tab_buttons: Dictionary = {}
var _active_progression_tab := "skills"
var _progression_auto_resume := false
var _job_change_status_label: Label
var _job_change_button: Button
var _job_change_confirmation: ConfirmationDialog
var _skill_graph_scroll: ScrollContainer
var _skill_tree_graph: SkillTreeGraph
var _skill_detail_title: Label
var _skill_detail_body: Label
var _skill_tree_tiers: Dictionary = {}
var _selected_skill_node_id := ""
var _skill_learn_pending_id := ""
var _log_following_latest := true
var _log_unread_count := 0
var _message_following_latest := true
var _message_unread_count := 0
var _message_scroll_update_pending := false
var _message_pending_follow := false
var _message_pending_restore := 0.0
var _applying_message_scroll := false
var _command_panel_collapsed := false
var _combat_feedback_preview_remaining := 0.0
var _camp_recovery_available := false
var _camp_recovery_reason := ""
var _log_scroll_update_pending := false
var _log_pending_follow := false
var _log_pending_restore := 0.0
var _applying_log_scroll := false
var _practice_fixture_mode := false
var _gameplay_paused := false
var _hp_warning_threshold := 10
var _save_has_primary := false
var _save_has_backup := false
var _pause_menu: Control
var _help_panel: PanelContainer
var _help_scroll: ScrollContainer
var _save_action_dialog: ConfirmationDialog
var _pending_save_action := ""


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_disable_focus(ui_root)
	ui_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_apply_hud_theme()
	practice_panel.hide()
	practice_toggle.hide()
	report_panel.hide()
	progression_panel.hide()
	report_toggle.hide()
	log_latest_button.hide()
	message_latest_button.hide()
	target_panel.hide()
	target_health_bar.show_percentage = false
	target_mana_bar.show_percentage = false
	self_health_bar.show_percentage = false
	self_mana_bar.show_percentage = false
	cast_progress.show_percentage = false
	cast_progress.hide()
	_apply_panel_style(party_panel)
	_apply_panel_style(target_panel)
	_apply_panel_style($Layout/SelfPanel)
	_apply_panel_style($Layout/CommandPanel)
	_apply_panel_style($Layout/HotbarPanel)
	_apply_panel_style(practice_panel)
	_apply_panel_style(report_panel)
	_apply_panel_style(progression_panel)
	progression_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	_create_help_controls()
	_create_pause_menu()
	_create_save_action_dialog()
	_connect_controls()
	_configure_perception_controls()
	_configure_progression_controls()
	_create_progression_extra_views()
	set_practice_fixture_mode(false)
	command_content.add_theme_constant_override("separation", 1)
	get_viewport().size_changed.connect(_update_command_panel_layout)
	get_viewport().size_changed.connect(_layout_progression_modal)
	get_viewport().size_changed.connect(_update_hotbar_layout)
	_update_command_panel_layout()
	_update_hotbar_layout()
	_apply_command_panel_state()
	_update_command_tab_labels()


func _connect_controls() -> void:
	$Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton.pressed.connect(func(): combat_start_requested.emit())
	$Layout/CommandPanel/Content/MainActionRow/CombatButtons/RetreatButton.pressed.connect(func(): combat_retreat_requested.emit())
	$Layout/CommandPanel/Content/MainActionRow/Orders/FollowButton.pressed.connect(_emit_order.bind("follow"))
	$Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton.pressed.connect(_emit_order.bind("wait"))
	$Layout/CommandPanel/Content/MainActionRow/Orders/GatherButton.pressed.connect(_emit_order.bind("gather"))
	$Layout/CommandPanel/Content/MainActionRow/Orders/RestButton.pressed.connect(_emit_order.bind("rest"))
	$Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton.pressed.connect(func(): camp_rescue_requested.emit())
	$Layout/CommandPanel/Content/HuntingRow/HuntingModes/CampButton.pressed.connect(_emit_hunting_mode.bind("camp"))
	$Layout/CommandPanel/Content/HuntingRow/HuntingModes/MobileButton.pressed.connect(_emit_hunting_mode.bind("move_with_player"))
	$Layout/CommandPanel/Content/HuntingRow/HuntingControl/AutonomousHuntingButton.pressed.connect(func(): autonomous_hunting_toggle_requested.emit())
	$Layout/CommandPanel/Content/UtilityRow/PracticeToggle.pressed.connect(_toggle_practice)
	teleport_button.pressed.connect(func(): skill_requested.emit("al_teleport"))
	warp_button.pressed.connect(func(): skill_requested.emit("al_warp"))
	holy_water_button.pressed.connect(func(): skill_requested.emit("al_holywater"))
	warp_memo_button.pressed.connect(func(): warp_memo_requested.emit())
	$Layout/CommandPanel/Content/UtilityRow/PauseToggle.pressed.connect(func(): pause_requested.emit())
	operation_tab_button.pressed.connect(func(): select_command_tab("operation"))
	messages_tab_button.pressed.connect(func(): select_command_tab("messages"))
	combat_log_tab_button.pressed.connect(func(): select_command_tab("combat_log"))
	fold_command_button.pressed.connect(func(): set_command_panel_collapsed(not _command_panel_collapsed))
	message_latest_button.pressed.connect(scroll_messages_to_latest)
	log_latest_button.pressed.connect(scroll_combat_log_to_latest)
	$Layout/SelfPanel/Content/SelectionRow/SelectSelfButton.pressed.connect(_select_self)
	$Layout/SelfPanel/Content/SelectionRow/TargetInfoButton.pressed.connect(_toggle_target_info)
	report_toggle.pressed.connect(_toggle_report)
	boss_rechallenge_button.pressed.connect(func(): boss_rechallenge_requested.emit())
	$Layout/PracticePanel/Content/Items/SenseButton.pressed.connect(func(): sense_requested.emit())
	$Layout/PracticePanel/Content/Items/PracticeDamageButton.pressed.connect(func(): practice_damage_requested.emit())
	$Layout/PracticePanel/Content/Items/PracticePoisonButton.pressed.connect(func(): practice_poison_requested.emit())
	$Layout/PracticePanel/Content/Items/ResetButton.pressed.connect(func(): training_reset_requested.emit())
	report_panel.connect("close_requested", _close_report)
	progression_toggle.pressed.connect(_toggle_progression)
	$Layout/ProgressionPanel/Content/Header/CloseButton.pressed.connect(close_open_dock)
	progression_allocate_button.pressed.connect(_emit_progression_allocation)
	progression_stat_select.item_selected.connect(func(_index: int) -> void: _refresh_stat_allocation())
	progression_count.value_changed.connect(func(_value: float) -> void: _refresh_stat_allocation())
	combat_log_scroll.get_v_scroll_bar().value_changed.connect(_on_log_scroll_value_changed)
	message_scroll.get_v_scroll_bar().value_changed.connect(_on_message_scroll_value_changed)
	_pause_menu.action_requested.connect(_on_pause_menu_action)
	_pause_menu.settings_changed.connect(func(settings: Dictionary): settings_changed.emit(settings))
	_pause_menu.routine_control_requested.connect(func(slot_id: String, behavior_enabled: bool, movement_enabled: bool): routine_control_requested.emit(slot_id, behavior_enabled, movement_enabled))
	_pause_menu.growth_control_requested.connect(func(slot_id: String, stats_enabled: bool, skills_enabled: bool): growth_control_requested.emit(slot_id, stats_enabled, skills_enabled))
	_pause_menu.routine_reload_requested.connect(func(): routine_reload_requested.emit())


func _update_command_panel_layout() -> void:
	if not is_instance_valid(command_panel):
		return
	var viewport_height := get_viewport().get_visible_rect().size.y
	var desired_height := clampf(viewport_height * 0.20, 132.0, 216.0)
	var panel_height := 40.0 if _command_panel_collapsed else desired_height
	command_panel.offset_top = -(panel_height + 12.0)
	command_panel.offset_bottom = -12.0


func _update_hotbar_layout() -> void:
	if _skill_slots.is_empty() or not is_instance_valid($Layout/HotbarPanel):
		return
	var viewport_width := get_viewport().get_visible_rect().size.x
	var side_space := 248.0 + 250.0 + 48.0
	var available_width := maxf(180.0, viewport_width - side_space)
	var visible_count := 0
	for slot in _skill_slots:
		if slot.visible:
			visible_count += 1
	var max_columns := maxi(1, int(floor((available_width + 3.0) / 49.0)))
	var columns := mini(maxi(visible_count, 1), max_columns)
	var rows := ceili(float(visible_count) / float(columns)) if visible_count > 0 else 1
	var grid := $Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots as GridContainer
	grid.columns = columns
	var content_width := float(columns) * 46.0 + float(maxi(0, columns - 1)) * 3.0
	var panel_width := content_width + 18.0
	var panel_height := float(rows) * 54.0 + 32.0
	var hotbar := $Layout/HotbarPanel as PanelContainer
	hotbar.custom_minimum_size = Vector2(panel_width, panel_height)
	hotbar.offset_left = -panel_width * 0.5
	hotbar.offset_right = panel_width * 0.5
	hotbar.offset_top = 16.0
	hotbar.offset_bottom = 16.0 + panel_height
	perception_summary.hide()
	cooldown_summary.hide()


func _update_party_panel_layout() -> void:
	if not is_instance_valid(party_panel):
		return
	var desired_height := party_panel.get_combined_minimum_size().y
	party_panel.offset_bottom = party_panel.offset_top + desired_height


func _update_combat_status_summary(status: Dictionary, entities: Array, current_tick: int) -> void:
	var gcd_remaining := maxi(0, int(status.get("gcd_remaining_ticks", 0)))
	var recovery_remaining := maxi(0, int(status.get("recovery_remaining_ticks", 0)))
	var pieces := PackedStringArray()
	var cast: Dictionary = status.get("cast", {})
	if cast.is_empty():
		pieces.append("詠唱なし")
		cast_progress.hide()
		cast_progress.value = 0.0
	else:
		var started_tick := int(cast.get("started_at_tick", current_tick))
		var finishes_tick := int(cast.get("completes_at_tick", started_tick))
		var duration := maxi(1, finishes_tick - started_tick)
		var remaining := maxi(0, finishes_tick - current_tick)
		cast_progress.value = clampf(100.0 * float(current_tick - started_tick) / float(duration), 0.0, 100.0)
		cast_progress.show()
		var skill_id := str(cast.get("skill_id", ""))
		var cast_rank := int(cast.get("skill_rank", 1))
		var skill_view := skill_presentation(skill_id)
		var skill_ranks: Variant = skill_view.get("rank_parameters", [])
		var skill_rank_view: Dictionary = skill_ranks[cast_rank - 1] if skill_ranks is Array and cast_rank > 0 and cast_rank <= skill_ranks.size() and skill_ranks[cast_rank - 1] is Dictionary else {}
		var skill_name := str(skill_rank_view.get("display_name", skill_view.get("display_name", skill_id)))
		var target_name_for_cast := _entity_name(entities, int(cast.get("target", -1)))
		pieces.append("詠唱 %s → %s %.1f秒" % [skill_name, target_name_for_cast if not target_name_for_cast.is_empty() else "対象", float(remaining) / 20.0])
	if gcd_remaining > 0:
		pieces.append("共通CD %.1f秒" % (float(gcd_remaining) / 20.0))
	if recovery_remaining > 0:
		pieces.append("回復待ち %.1f秒" % (float(recovery_remaining) / 20.0))
	cast_status.text = "　".join(pieces)
	call_deferred("_update_hotbar_layout")


func _apply_command_panel_state() -> void:
	if not is_instance_valid(command_content):
		return
	var show_operation := not _command_panel_collapsed and _active_command_tab == "operation"
	$Layout/CommandPanel/Content/StatusRow.hide()
	$Layout/CommandPanel/Content/MainActionRow.visible = show_operation
	$Layout/CommandPanel/Content/HuntingRow.visible = show_operation
	$Layout/CommandPanel/Content/UtilityRow.visible = show_operation
	messages_page.visible = not _command_panel_collapsed and _active_command_tab == "messages"
	combat_log_page.visible = not _command_panel_collapsed and _active_command_tab == "combat_log"
	command_tab_header.show()
	_update_combat_feedback_preview_visibility()
	fold_command_button.text = "展" if _command_panel_collapsed else "折"
	fold_command_button.tooltip_text = "下部操作panelを展開します。" if _command_panel_collapsed else "下部操作panelを折り畳みます。"
	_update_command_tab_labels()
	_update_command_panel_layout()


func select_command_tab(tab_id: String) -> void:
	if tab_id not in ["operation", "messages", "combat_log"]:
		return
	if tab_id == "combat_log" and _active_dock == "practice":
		close_open_dock()
	_active_command_tab = tab_id
	_apply_command_panel_state()
	if not _command_panel_collapsed and tab_id == "messages" and _message_following_latest:
		_message_unread_count = 0
		_update_command_tab_labels()
		_queue_message_scroll_update(true, 0.0)
	if not _command_panel_collapsed and tab_id == "combat_log" and _log_following_latest:
		_log_unread_count = 0
		_update_latest_button()
		_update_command_tab_labels()
		_queue_log_scroll_update(true, 0.0)


func active_command_tab() -> String:
	return _active_command_tab


func set_command_panel_collapsed(collapsed: bool) -> void:
	if _command_panel_collapsed == collapsed:
		return
	_command_panel_collapsed = collapsed
	_apply_command_panel_state()
	if not collapsed and _active_command_tab == "messages" and _message_following_latest:
		_message_unread_count = 0
		_update_message_latest_button()
		_update_command_tab_labels()
		_queue_message_scroll_update(true, 0.0)
	if not collapsed and _active_command_tab == "combat_log" and _log_following_latest:
		_log_unread_count = 0
		_update_latest_button()
		_update_command_tab_labels()
		_queue_log_scroll_update(true, 0.0)


func is_command_panel_collapsed() -> bool:
	return _command_panel_collapsed


func _update_command_tab_labels() -> void:
	if not is_instance_valid(operation_tab_button):
		return
	operation_tab_button.button_pressed = _active_command_tab == "operation"
	messages_tab_button.button_pressed = _active_command_tab == "messages"
	combat_log_tab_button.button_pressed = _active_command_tab == "combat_log"
	messages_tab_button.text = "メッセージ" if _message_unread_count <= 0 else "メッセージ（未読%d）" % _message_unread_count
	combat_log_tab_button.text = "戦闘ログ" if _log_unread_count <= 0 else "戦闘ログ（新着%d）" % _log_unread_count
	if _messages.is_empty():
		message_preview.text = ""
		message_preview.tooltip_text = ""
	else:
		var latest: Dictionary = _messages[-1]
		message_preview.text = "%s: %s" % [str(latest.get("category", "通知")), str(latest.get("message", ""))]
		message_preview.tooltip_text = "%s / %s: %s" % [str(latest.get("speaker", "system")), str(latest.get("category", "通知")), str(latest.get("message", ""))]
	command_status_summary.text = "%s · %s · %s" % [combat_state.text, party_mode.text, hunting_status.text]
	command_status_summary.tooltip_text = "%s\n%s\n%s" % [combat_state.text, party_mode.text, hunting_status.text]


func command_panel_rect() -> Rect2:
	return command_panel.get_global_rect()


func append_message(speaker: String, category: String, message: String) -> bool:
	var safe_speaker := speaker.strip_edges()
	var safe_category := category.strip_edges()
	var safe_message := _sanitize_message(message).strip_edges()
	if safe_speaker.is_empty() or safe_category.is_empty() or safe_message.is_empty():
		return false
	var record := {"speaker": safe_speaker, "category": safe_category, "message": safe_message}
	if not _messages.is_empty() and _messages[-1] == record:
		return false
	var reading_latest := _active_command_tab == "messages" and not _command_panel_collapsed and _message_following_latest and _is_message_near_bottom()
	var scroll_before := message_scroll.scroll_vertical
	_messages.append(record)
	var row := Label.new()
	row.name = "Message%d" % _messages.size()
	row.text = "%s [%s]　%s" % [safe_speaker, safe_category, safe_message]
	row.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_theme_font_size_override("font_size", 11)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	message_rows.add_child(row)
	var removed_height := 0.0
	while _messages.size() > MAX_COMBAT_LOG_ENTRIES:
		_messages.pop_front()
		var oldest := message_rows.get_child(0) as Control
		removed_height += oldest.get_combined_minimum_size().y + message_rows.get_theme_constant("separation")
		message_rows.remove_child(oldest)
		oldest.queue_free()
	if reading_latest:
		_message_following_latest = true
		_message_unread_count = 0
	else:
		_message_unread_count += 1
	_queue_message_scroll_update(reading_latest, maxf(0.0, scroll_before - removed_height))
	_update_command_tab_labels()
	_update_message_latest_button()
	return true


func messages() -> Array[Dictionary]:
	return _messages.duplicate(true)


func message_unread_count() -> int:
	return _message_unread_count


func clear_messages() -> void:
	_messages.clear()
	_message_following_latest = true
	_message_unread_count = 0
	for row in message_rows.get_children():
		message_rows.remove_child(row)
		row.queue_free()
	_applying_message_scroll = true
	message_scroll.scroll_vertical = 0
	_applying_message_scroll = false
	_update_message_latest_button()
	_update_command_tab_labels()


func scroll_messages_to_latest() -> void:
	_message_following_latest = true
	_message_unread_count = 0
	_update_message_latest_button()
	_update_command_tab_labels()
	_queue_message_scroll_update(true, 0.0)


func _sanitize_message(message: String) -> String:
	var result := message
	var path_pattern := RegEx.new()
	if path_pattern.compile("[A-Za-z]:[/\\\\][^\\s]+") == OK:
		result = path_pattern.sub(result, "[path]", true)
	if path_pattern.compile("user://[^\\s]+") == OK:
		result = path_pattern.sub(result, "[path]", true)
	return result


func _is_message_near_bottom() -> bool:
	var scroll_bar := message_scroll.get_v_scroll_bar()
	return scroll_bar.max_value - scroll_bar.page - message_scroll.scroll_vertical <= 20.0


func _queue_message_scroll_update(follow_latest: bool, restore_value: float) -> void:
	_message_pending_follow = follow_latest
	_message_pending_restore = restore_value
	if _message_scroll_update_pending:
		return
	_message_scroll_update_pending = true
	_apply_pending_message_scroll.call_deferred()


func _apply_pending_message_scroll() -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	_applying_message_scroll = true
	for _layout_pass in range(2):
		var scroll_bar := message_scroll.get_v_scroll_bar()
		var scroll_limit := maxf(0.0, scroll_bar.max_value - scroll_bar.page)
		if _message_pending_follow:
			message_scroll.scroll_vertical = int(scroll_limit)
		else:
			message_scroll.scroll_vertical = int(minf(_message_pending_restore, scroll_limit))
		await get_tree().process_frame
	_applying_message_scroll = false
	_message_scroll_update_pending = false


func _on_message_scroll_value_changed(value: float) -> void:
	if _applying_message_scroll:
		return
	var scroll_bar := message_scroll.get_v_scroll_bar()
	_message_following_latest = scroll_bar.max_value - scroll_bar.page - value <= 20.0
	_message_pending_follow = _message_following_latest
	_message_pending_restore = value
	if _message_following_latest and _active_command_tab == "messages" and not _command_panel_collapsed:
		_message_unread_count = 0
	_update_message_latest_button()
	_update_command_tab_labels()


func _update_message_latest_button() -> void:
	message_latest_button.visible = _message_unread_count > 0
	message_latest_button.text = "新着%d件　最新へ" % _message_unread_count


func _create_pause_menu() -> void:
	_pause_menu = PauseMenu.new()
	_pause_menu.name = "PauseMenu"
	ui_root.add_child(_pause_menu)


func _create_help_controls() -> void:
	var backdrop := ColorRect.new()
	backdrop.name = "HelpBackdrop"
	backdrop.color = Color(0.0, 0.0, 0.0, 0.48)
	backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	backdrop.mouse_filter = Control.MOUSE_FILTER_STOP
	backdrop.visible = false
	ui_root.add_child(backdrop)

	_help_panel = PanelContainer.new()
	_help_panel.name = "FirstRunHelp"
	_help_panel.set_anchors_preset(Control.PRESET_CENTER)
	_help_panel.offset_left = -300.0
	_help_panel.offset_top = -230.0
	_help_panel.offset_right = 300.0
	_help_panel.offset_bottom = 230.0
	_help_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	_help_panel.visible = false
	_apply_panel_style(_help_panel)
	ui_root.add_child(_help_panel)
	var content := VBoxContainer.new()
	content.name = "Content"
	content.add_theme_constant_override("separation", 8)
	_help_panel.add_child(content)
	var title := Label.new()
	title.name = "Title"
	title.text = "HealerDuty — パーティーを支える冒険"
	title.add_theme_font_size_override("font_size", 19)
	content.add_child(title)
	_help_scroll = ScrollContainer.new()
	_help_scroll.name = "HelpScroll"
	_help_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_help_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	content.add_child(_help_scroll)
	var guide := Label.new()
	guide.name = "HelpText"
	guide.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	guide.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	guide.text = "4人パーティーで森林を探索します。味方のHP・状態・敵の予兆を見て、回復・防護・浄化を使い、仲間の戦いを支えましょう。\\n\\n移動と対象: WASDで移動、敵を左クリックして選択。地形越しには選べません。F1〜F4で味方、E/Tabで敵を順に選びます。左上の対象情報から選択中の公開情報を開けます。自己と仲間は頭上に公開HP/MP bar、足元に固定サイズの名前を表示します。field上のホイールはcamera zoom、開いたdock/modal上では内容をscrollします。\\n\\n戦闘と仲間: F5で選択中の敵へ交戦、F6で撤退。J Follow / K Wait / G Gather / B Rest、Hで自律狩り、Cで定点Camp / Pでプレイヤー追従へ切替。自律狩りは仲間が行い、プレイヤーの移動やskillは自動操作しません。\\n\\nskill: 上部中央に14枠を表示します。1〜0の10枠とU/M/T/Rの補助4枠を使います。Qも回復skillのaliasです。ヒールは「1」でLv.1、「3」で選択中rankを使い、「3」枠を右クリックすると習得済みrankを循環します。skillの説明にある対象・射程を確認し、CD・MP不足・射程外は画面の理由を見てください。Xで詠唱中断を要求します。Escapeでpause menuを開きます。\\n\\n成長と感知: 勝利後にpause menuまたは下部「育成」から中央modalを開きます。初期表示のskill treeで取得可能nodeをクリックすると習得し、能力配分・所持品/装備・shopはtabで切り替えます。HP感知が未習得の間は味方の状態は定性的に見えます。感知を習得するとMP・状態・敵意・予兆も段階的に詳しく分かります。\\n\\n所持品とshop: Escapeの「所持品・装備」で薬や装備を使います。購入と素材売却は中央の安全なcamp shopの範囲内で行います。\\n\\nsave/load: Escapeの「保存」は非戦闘中に行えます。読込・backup復元・新規開始は現在の未保存進捗を置き換える前に確認し、save slotは新規開始で消えません。壊れたprimaryは「backup復元」を明示してください。pause中はgame tickとworldの時間が止まります。\\n\\n戦闘外はBの休憩で回復できます。画面下の「操作」「メッセージ」「戦闘ログ」tabを切り替え、右端のbuttonで折り畳めます。通常fieldに練習・診断導線はありません。"
	_help_scroll.add_child(guide)
	var close_button := Button.new()
	close_button.name = "CloseButton"
	close_button.text = "案内を閉じる"
	close_button.custom_minimum_size = Vector2(0, 34)
	close_button.focus_mode = Control.FOCUS_NONE
	close_button.pressed.connect(close_open_dock)
	content.add_child(close_button)
	_help_panel.set_meta("backdrop", backdrop)


func _create_save_action_dialog() -> void:
	_save_action_dialog = ConfirmationDialog.new()
	_save_action_dialog.name = "SaveActionConfirmation"
	_save_action_dialog.title = "fieldの切り替え"
	_save_action_dialog.confirmed.connect(_accept_save_action)
	add_child(_save_action_dialog)


func _request_save_action_confirmation(action: String) -> void:
	_pending_save_action = action
	_save_action_dialog.title = "fieldの切り替え確認"
	match action:
		"load":
			_save_action_dialog.dialog_text = "保存slotのfieldへ切り替えます。現在の未保存進捗は失われます。保存slot自体は変更しません。読み込みますか？"
		"backup":
			_save_action_dialog.dialog_text = "直前backupのfieldへ切り替えます。現在の未保存進捗は失われます。成功時はprimaryもbackup内容へ復元します。続けますか？"
		"new_game":
			_save_action_dialog.dialog_text = "新しいfieldへ切り替えます。現在の未保存進捗は失われます。既存save slotとbackupは変更しません。開始しますか？"
		_:
			_pending_save_action = ""
			return
	_save_action_dialog.get_ok_button().text = "続ける"
	var cancel_button := _save_action_dialog.get_cancel_button()
	if cancel_button != null:
		cancel_button.text = "戻る"
	_save_action_dialog.popup_centered(Vector2i(520, 190))


func _accept_save_action() -> void:
	var action := _pending_save_action
	_pending_save_action = ""
	match action:
		"load": load_requested.emit()
		"backup": backup_restore_requested.emit()
		"new_game": new_game_requested.emit()


func show_first_run_help() -> void:
	_set_open_dock("help")


func is_help_open() -> bool:
	return _active_dock == "help"


func open_pause_menu() -> void:
	_pause_menu.call("open_for_pause")


func close_pause_menu() -> void:
	_pause_menu.call("close_pause_menu")


func is_pause_menu_open() -> bool:
	return bool(_pause_menu.call("is_pause_active")) and _pause_menu.visible


func handle_escape() -> bool:
	if _save_action_dialog.visible:
		_save_action_dialog.hide()
		_pending_save_action = ""
		return true
	if not _active_dock.is_empty():
		close_open_dock()
		return true
	if bool(_pause_menu.call("is_pause_active")):
		return bool(_pause_menu.call("handle_escape"))
	return false


func open_external_management(section: String) -> void:
	_pause_menu.call("open_external_view")
	match section:
		"inventory": _open_management_section("inventory")
		"shop": _open_management_section("shop")
		_: _open_management_section("progression")


func set_settings(settings: Dictionary) -> void:
	_hp_warning_threshold = clampi(int(settings.get("hp_warning_threshold", 10)), 5, 30)
	_pause_menu.call("set_settings", settings)
	if not _current_view.is_empty():
		_refresh_cached_entity_widgets()


func _refresh_cached_entity_widgets() -> void:
	var entities: Array = _current_view.get("entities", [])
	var allies: Array[Dictionary] = []
	for entity in entities:
		if entity is Dictionary and str(entity.get("faction", "ally")) == "ally":
			allies.append(entity)
	allies.sort_custom(func(first: Dictionary, second: Dictionary): return _party_sort_key(first) < _party_sort_key(second))
	_update_party_rows(allies, entities)
	_update_self_resources(entities)
	_update_hotbar_layout()
	world_overlay_layer.call("apply_projection", _current_view, _selected_entity_id, _hp_warning_threshold)


func update_world_overlay_positions(camera: Camera3D, actor_nodes_by_id: Dictionary) -> void:
	world_overlay_layer.call("update_positions", camera, actor_nodes_by_id, _world_overlay_reserved_rects())


func spawn_world_combat_number(entity_id: int, text_value: String, tint: Color, sequence: int) -> bool:
	return bool(world_overlay_layer.call("spawn_combat_number", entity_id, text_value, tint, sequence))


func advance_world_combat_numbers(delta: float) -> void:
	world_overlay_layer.call("advance_combat_numbers", delta)


func clear_world_combat_numbers() -> void:
	world_overlay_layer.call("clear_combat_numbers")


func clear_world_combat_numbers_for_actor(entity_id: int, preserve_final_hit: bool = false) -> void:
	world_overlay_layer.call("clear_combat_numbers_for_actor", entity_id, preserve_final_hit)


func mark_world_combat_numbers_final_hit(entity_id: int) -> void:
	world_overlay_layer.call("mark_combat_numbers_final_hit", entity_id)


func world_combat_number_pool_stats() -> Dictionary:
	return world_overlay_layer.call("combat_number_pool_stats")


func refresh_world_overlay_occlusion(camera: Camera3D, actor_nodes_by_id: Dictionary, space_state: PhysicsDirectSpaceState3D) -> void:
	world_overlay_layer.call("refresh_occlusion", camera, actor_nodes_by_id, space_state)


func world_overlay_reserved_rects() -> Array[Rect2]:
	return _world_overlay_reserved_rects()


func _world_overlay_reserved_rects() -> Array[Rect2]:
	var rectangles: Array[Rect2] = []
	for child in ui_root.get_children():
		if child == world_overlay_layer or not child is Control:
			continue
		var control := child as Control
		if not control.is_visible_in_tree():
			continue
		var rect := control.get_global_rect()
		if rect.size.x > 0.0 and rect.size.y > 0.0:
			rectangles.append(rect)
	return rectangles


func set_settings_feedback(message: String) -> void:
	_pause_menu.call("set_settings_feedback", message)


func set_player_routine_state(slots: Array, selected_slot: String, behavior_enabled: bool, movement_enabled: bool, status_text: String) -> void:
	_pause_menu.call("set_routine_state", slots, selected_slot, behavior_enabled, movement_enabled, status_text)


func set_player_growth_routine_state(slots: Array, selected_slot: String, stats_enabled: bool, skills_enabled: bool, status_text: String) -> void:
	_pause_menu.call("set_growth_routine_state", slots, selected_slot, stats_enabled, skills_enabled, status_text)


func set_routine_manager_status(status_text: String) -> void:
	_pause_menu.call("set_routine_manager_status", status_text)


func set_player_routine_indicator(enabled: bool, label_text: String) -> void:
	var indicator := $Layout/PlayerRoutineIndicator as Label
	indicator.text = label_text
	indicator.add_theme_color_override("font_color", Color("#a7e5be") if enabled else Color("#b8c2c8"))


func set_pause_save_state(path: String, has_primary: bool, has_backup: bool, allowed: bool, recovery_available: bool, reason: String, sync_pending: bool, sync_error: String) -> void:
	_pause_menu.call("set_save_state", path, has_primary, has_backup, allowed, recovery_available, reason, sync_pending, sync_error)


func _on_pause_menu_action(action: String) -> void:
	match action:
		"resume": resume_requested.emit()
		"save": save_requested.emit()
		"load": _request_save_action_confirmation("load")
		"backup": _request_save_action_confirmation("backup")
		"new_game": _request_save_action_confirmation("new_game")
		"help":
			_pause_menu.call("open_external_view")
			_set_open_dock("help")
		"progression": open_external_management("progression")
		"routines":
			_pause_menu.call("show_routines")
			routine_management_refresh_requested.emit()
		"inventory": open_external_management("inventory")
		"shop": open_external_management("shop")
		"quit_confirmed": pause_action_requested.emit("quit_confirmed")


func _open_inventory() -> void:
	open_external_management("inventory")


func _open_shop() -> void:
	open_external_management("shop")


func _open_management_section(section: String) -> void:
	_set_open_dock("progression")
	match section:
		"inventory": _select_progression_tab("inventory")
		"shop": _select_progression_tab("shop")
		"stats": _select_progression_tab("stats")
		_: _select_progression_tab("skills")


func _select_self() -> void:
	entity_selected.emit(int(_current_view.get("observer", -1)))


func _toggle_target_info() -> void:
	_toggle_dock("target")


func set_save_slot_state(path: String, has_primary: bool, has_backup: bool, allowed: bool, recovery_available: bool = false, reason: String = "", sync_pending: bool = false, sync_error: String = "") -> void:
	_save_has_primary = has_primary
	_save_has_backup = has_backup
	_pause_menu.call("set_save_state", path, has_primary, has_backup, allowed, recovery_available, reason, sync_pending, sync_error)


func set_save_availability(allowed: bool, recovery_available: bool = false) -> void:
	if _pause_menu != null:
		_pause_menu.call("set_save_state", "", _save_has_primary, _save_has_backup, allowed, recovery_available, "", false, "")


func _configure_progression_controls() -> void:
	var stats := [
		["str", "力 STR"], ["vit", "体力 VIT"], ["agi", "敏捷 AGI"],
		["int", "知力 INT"], ["dex", "器用 DEX"], ["luk", "運 LUK"],
	]
	for definition in stats:
		var index := progression_stat_select.item_count
		progression_stat_select.add_item(str(definition[1]))
		progression_stat_select.set_item_metadata(index, str(definition[0]))
	progression_count.min_value = 1
	progression_count.max_value = 1
	progression_count.value = 1
	progression_base_bar.show_percentage = false
	progression_job_bar.show_percentage = false


func set_practice_fixture_mode(enabled: bool) -> void:
	_practice_fixture_mode = enabled
	practice_toggle.visible = enabled
	var controls := [
		$Layout/PracticePanel/Content/Items/SenseButton,
		$Layout/PracticePanel/Content/Items/PracticeDamageButton,
		$Layout/PracticePanel/Content/Items/PracticePoisonButton,
		$Layout/PracticePanel/Content/Items/ResetButton,
	]
	for control in controls:
		control.disabled = not enabled
		control.tooltip_text = "明示practice fixtureでのみ利用できます。" if not enabled else "練習fixture操作"
	for row_name in PERCEPTION_AXIS_ROWS.values():
		var row := $Layout/PracticePanel/Content/Items/PerceptionAxes.get_node(row_name)
		(row.get_node("Tier") as OptionButton).disabled = not enabled
		(row.get_node("Advance") as Button).disabled = not enabled
		(row.get_node("Reset") as Button).disabled = not enabled
	$Layout/PracticePanel/Content/Items/PerceptionAxes.visible = enabled
	$Layout/PracticePanel/Content/Items/SenseButton.visible = enabled
	_apply_pause_state_to_controls()


func set_gameplay_paused(paused: bool) -> void:
	_gameplay_paused = paused
	_apply_pause_state_to_controls()


func _apply_pause_state_to_controls() -> void:
	var gameplay_roots: Array[Node] = [
		$Layout/SelfPanel,
		$Layout/PartyPanel,
		$Layout/HotbarPanel,
		$Layout/CommandPanel/Content/MainActionRow,
		$Layout/CommandPanel/Content/HuntingRow,
	]
	for root_node in gameplay_roots:
		_set_controls_paused_recursive(root_node, _gameplay_paused)
	var practice_button := $Layout/CommandPanel/Content/UtilityRow/PracticeToggle as Button
	practice_button.disabled = _gameplay_paused or not _practice_fixture_mode
	var boss_button := boss_rechallenge_button
	boss_button.disabled = _gameplay_paused
	$Layout/CommandPanel/Content/UtilityRow/PauseToggle.text = "pause menu Esc" if _gameplay_paused else "ポーズ Esc"
	_update_camp_recovery_reason()


func _set_controls_paused_recursive(node: Node, paused: bool) -> void:
	if node is BaseButton:
		var button := node as BaseButton
		if paused:
			if not button.has_meta("gameplay_disabled_before_pause"):
				button.set_meta("gameplay_disabled_before_pause", button.disabled)
			button.disabled = true
		elif button.has_meta("gameplay_disabled_before_pause"):
			button.disabled = bool(button.get_meta("gameplay_disabled_before_pause"))
			button.remove_meta("gameplay_disabled_before_pause")
	for child in node.get_children():
		_set_controls_paused_recursive(child, paused)


func _create_progression_extra_views() -> void:
	_progression_backdrop = ColorRect.new()
	_progression_backdrop.name = "ProgressionBackdrop"
	_progression_backdrop.color = Color(0.01, 0.018, 0.026, 0.72)
	_progression_backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_progression_backdrop.mouse_filter = Control.MOUSE_FILTER_STOP
	_progression_backdrop.focus_mode = Control.FOCUS_NONE
	_progression_backdrop.hide()
	ui_root.add_child(_progression_backdrop)
	ui_root.move_child(_progression_backdrop, progression_panel.get_index())
	_layout_progression_modal()
	var content := progression_panel.get_node("Content") as VBoxContainer
	var header_title := progression_panel.get_node("Content/Header/Title") as Label
	header_title.text = "育成・管理"
	var summary := VBoxContainer.new()
	summary.name = "ProgressionSummary"
	summary.add_theme_constant_override("separation", 2)
	content.add_child(summary)
	content.move_child(summary, 1)
	var identity := HBoxContainer.new()
	identity.name = "IdentityRow"
	identity.add_theme_constant_override("separation", 12)
	summary.add_child(identity)
	_move_control(progression_class_label, identity)
	progression_class_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_move_control(progression_points_label, identity)
	progression_points_label.add_theme_font_size_override("font_size", 13)
	var xp_row := HBoxContainer.new()
	xp_row.name = "XpRow"
	xp_row.add_theme_constant_override("separation", 6)
	summary.add_child(xp_row)
	_move_control(progression_base_label, xp_row)
	progression_base_label.custom_minimum_size.x = 110.0
	_move_control(progression_base_bar, xp_row)
	progression_base_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_move_control(progression_job_label, xp_row)
	progression_job_label.custom_minimum_size.x = 100.0
	_move_control(progression_job_bar, xp_row)
	progression_job_bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_progression_tabs = HBoxContainer.new()
	_progression_tabs.name = "ProgressionTabs"
	_progression_tabs.add_theme_constant_override("separation", 4)
	content.add_child(_progression_tabs)
	content.move_child(_progression_tabs, 2)
	for tab in [
		["skills", "スキルツリー"],
		["stats", "能力"],
		["inventory", "所持品・装備"],
		["shop", "商店"],
	]:
		var button := Button.new()
		button.name = "ProgressionTab_%s" % str(tab[0])
		button.text = str(tab[1])
		button.toggle_mode = true
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.custom_minimum_size.y = 32.0
		button.focus_mode = Control.FOCUS_NONE
		button.pressed.connect(_select_progression_tab.bind(str(tab[0])))
		_progression_tabs.add_child(button)
		_progression_tab_buttons[str(tab[0])] = button
	progression_items.remove_child(progression_stats_label)
	progression_items.remove_child(progression_stat_select.get_parent())
	progression_items.remove_child(progression_allocation_status)
	progression_items.remove_child(progression_wallet_label)
	progression_items.remove_child(progression_items_label)
	var save_note := progression_items.get_node("SaveNote") as Label
	progression_items.remove_child(save_note)
	_progression_extra_root = VBoxContainer.new()
	_progression_extra_root.name = "Phase7CDControls"
	_progression_extra_root.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_progression_extra_root.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_progression_extra_root.add_theme_constant_override("separation", 6)
	progression_items.add_child(_progression_extra_root)
	var skills_page := VBoxContainer.new()
	skills_page.name = "SkillsPage"
	skills_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	skills_page.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_progression_extra_root.add_child(skills_page)
	_progression_pages["skills"] = skills_page
	_skill_tree_rows = HBoxContainer.new()
	_skill_tree_rows.name = "SkillTreeRows"
	_skill_tree_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_skill_tree_rows.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_skill_tree_rows.add_theme_constant_override("separation", 8)
	skills_page.add_child(_skill_tree_rows)
	_skill_graph_scroll = ScrollContainer.new()
	_skill_graph_scroll.name = "SkillTreeGraphScroll"
	_skill_graph_scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_skill_graph_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_skill_graph_scroll.custom_minimum_size = Vector2(540.0, 400.0)
	_skill_graph_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	_skill_graph_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	_skill_graph_scroll.mouse_filter = Control.MOUSE_FILTER_STOP
	_skill_tree_rows.add_child(_skill_graph_scroll)
	_skill_tree_graph = SkillTreeGraph.new()
	_skill_tree_graph.name = "SkillTreeGraph"
	_skill_graph_scroll.add_child(_skill_tree_graph)
	_skill_tree_graph.node_hovered.connect(_on_skill_node_hovered)
	_skill_tree_graph.node_unhovered.connect(_on_skill_node_unhovered)
	_skill_tree_graph.node_pressed.connect(_on_skill_graph_node_pressed)
	_skill_tree_graph.node_use_requested.connect(_on_skill_graph_node_use_requested)
	var detail_panel := PanelContainer.new()
	detail_panel.name = "SkillNodeDetails"
	detail_panel.custom_minimum_size = Vector2(220.0, 0.0)
	detail_panel.size_flags_vertical = Control.SIZE_EXPAND_FILL
	detail_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	_apply_panel_style(detail_panel)
	_skill_tree_rows.add_child(detail_panel)
	var detail_content := VBoxContainer.new()
	detail_content.name = "SkillNodeDetailContent"
	detail_content.add_theme_constant_override("separation", 8)
	detail_panel.add_child(detail_content)
	_skill_detail_title = Label.new()
	_skill_detail_title.name = "Title"
	_skill_detail_title.text = "スキルツリー"
	_skill_detail_title.add_theme_font_size_override("font_size", 15)
	_skill_detail_title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	detail_content.add_child(_skill_detail_title)
	_skill_detail_body = Label.new()
	_skill_detail_body.name = "Details"
	_skill_detail_body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_skill_detail_body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_skill_detail_body.vertical_alignment = VERTICAL_ALIGNMENT_TOP
	_skill_detail_body.add_theme_font_size_override("font_size", 12)
	_skill_detail_body.text = "取得状況、前提、効果を確認できます。取得可能なnodeをクリックすると習得します。"
	_skill_detail_body.mouse_filter = Control.MOUSE_FILTER_IGNORE
	detail_content.add_child(_skill_detail_body)
	var stats_page := VBoxContainer.new()
	stats_page.name = "StatsPage"
	stats_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	stats_page.add_theme_constant_override("separation", 8)
	_progression_extra_root.add_child(stats_page)
	_progression_pages["stats"] = stats_page
	_move_control(progression_stats_label, stats_page)
	_move_control(progression_stat_select.get_parent(), stats_page)
	_move_control(progression_allocation_status, stats_page)
	var job_transition := VBoxContainer.new()
	job_transition.name = "JobTransition"
	job_transition.add_theme_constant_override("separation", 4)
	stats_page.add_child(job_transition)
	_job_change_status_label = Label.new()
	_job_change_status_label.name = "Status"
	_job_change_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_job_change_status_label.add_theme_font_size_override("font_size", 11)
	_job_change_status_label.text = "職業変更情報を読み込みます。"
	job_transition.add_child(_job_change_status_label)
	_job_change_button = Button.new()
	_job_change_button.name = "PromoteButton"
	_job_change_button.text = "プリーストへ転職…"
	_job_change_button.custom_minimum_size.y = 34.0
	_job_change_button.focus_mode = Control.FOCUS_NONE
	_job_change_button.pressed.connect(_request_job_change_confirmation)
	job_transition.add_child(_job_change_button)
	_job_change_confirmation = ConfirmationDialog.new()
	_job_change_confirmation.name = "JobChangeConfirmation"
	_job_change_confirmation.title = "転職の確認"
	_job_change_confirmation.ok_button_text = "転職する"
	_job_change_confirmation.cancel_button_text = "戻る"
	_job_change_confirmation.confirmed.connect(_emit_job_change_request)
	ui_root.add_child(_job_change_confirmation)
	_move_control(save_note, stats_page)
	var inventory_page := VBoxContainer.new()
	inventory_page.name = "InventoryPage"
	inventory_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inventory_page.add_theme_constant_override("separation", 6)
	_progression_extra_root.add_child(inventory_page)
	_progression_pages["inventory"] = inventory_page
	_move_control(progression_wallet_label, inventory_page)
	_move_control(progression_items_label, inventory_page)
	_inventory_rows = VBoxContainer.new()
	_inventory_rows.name = "InventoryRows"
	_inventory_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inventory_page.add_child(_inventory_rows)
	var shop_page := VBoxContainer.new()
	shop_page.name = "ShopPage"
	shop_page.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	shop_page.add_theme_constant_override("separation", 6)
	_progression_extra_root.add_child(shop_page)
	_progression_pages["shop"] = shop_page
	_shop_rows = VBoxContainer.new()
	_shop_rows.name = "ShopRows"
	_shop_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	shop_page.add_child(_shop_rows)
	_select_progression_tab("skills")


func _move_control(control: Control, destination: Node) -> void:
	var parent := control.get_parent()
	if parent != null:
		parent.remove_child(control)
	destination.add_child(control)


func _layout_progression_modal() -> void:
	if not is_instance_valid(progression_panel):
		return
	progression_panel.anchor_left = 0.075
	progression_panel.anchor_top = 0.075
	progression_panel.anchor_right = 0.925
	progression_panel.anchor_bottom = 0.925
	progression_panel.offset_left = 0.0
	progression_panel.offset_top = 0.0
	progression_panel.offset_right = 0.0
	progression_panel.offset_bottom = 0.0


func _select_progression_tab(tab_id: String) -> void:
	if not _progression_pages.has(tab_id):
		return
	_active_progression_tab = tab_id
	for page_id in _progression_pages:
		(_progression_pages[page_id] as Control).visible = page_id == tab_id
	for page_id in _progression_tab_buttons:
		var button := _progression_tab_buttons[page_id] as Button
		button.button_pressed = page_id == tab_id
		button.tooltip_text = ""
	if progression_panel.visible:
		progression_scroll.scroll_vertical = 0
		progression_scroll.scroll_horizontal = 0


func _add_section_title(parent: VBoxContainer, text_value: String) -> void:
	var title := Label.new()
	title.text = text_value
	title.add_theme_font_size_override("font_size", 15)
	parent.add_child(title)


func _emit_progression_allocation() -> void:
	if progression_stat_select.selected < 0 or progression_allocate_button.disabled:
		return
	var stat := str(progression_stat_select.get_item_metadata(progression_stat_select.selected))
	progression_allocate_requested.emit(stat, int(progression_count.value))


func _request_job_change_confirmation() -> void:
	if not is_instance_valid(_job_change_confirmation) or not _job_change_button.visible:
		return
	_job_change_confirmation.dialog_text = "プリーストへ転職します。アコライトの習得node・技能・point履歴は保持され、Job Lv.とJob XPは1 / 0に切り替わります。転職後はこの操作を繰り返せません。\n\n転職しますか？"
	_job_change_confirmation.popup_centered()


func _emit_job_change_request() -> void:
	job_change_requested.emit()


func apply_progression_view(state: Dictionary) -> void:
	_progression_state = state.duplicate(true)
	progression_toggle.disabled = state.is_empty()
	if state.is_empty():
		self_level.text = "Base Lv.-- / Job Lv.--"
		progression_class_label.text = "成長データなし"
		progression_base_label.text = "Base XP --"
		progression_job_label.text = "Job XP --"
		progression_points_label.text = "ポイント --"
		progression_stats_label.text = ""
		progression_wallet_label.text = "所持金 --"
		progression_items_label.text = "所持品なし"
		_job_change_status_label.text = "職業変更情報を読み込めません。"
		_job_change_button.visible = false
		_refresh_stat_allocation()
		return
	progression_class_label.text = "%s　Base Lv.%d / Job Lv.%d" % [
		str(state.get("job_name", state.get("class_name", state.get("class_id", "")))),
		int(state.get("base_level", 1)),
		int(state.get("job_level", 1)),
	]
	self_level.text = "Base Lv.%d / Job Lv.%d" % [int(state.get("base_level", 1)), int(state.get("job_level", 1))]
	_apply_xp_gauge(
		progression_base_label,
		progression_base_bar,
		"Base",
		int(state.get("base_xp", 0)),
		int(state.get("base_xp_to_next", -1)),
		int(state.get("base_xp_progress", 0)),
		int(state.get("base_xp_level_total", 0)),
	)
	_apply_xp_gauge(
		progression_job_label,
		progression_job_bar,
		"Job",
		int(state.get("job_xp", 0)),
		int(state.get("job_xp_to_next", -1)),
		int(state.get("job_xp_progress", 0)),
		int(state.get("job_xp_level_total", 0)),
	)
	var stat_points := int(state.get("unspent_stat_points", 0))
	var skill_points := int(state.get("unspent_skill_points", 0))
	progression_points_label.text = "未使用ポイント　能力 %d　スキル %d" % [stat_points, skill_points]
	var stats: Dictionary = state.get("stats", {})
	progression_stats_label.text = "STR %d　VIT %d　AGI %d\nINT %d　DEX %d　LUK %d" % [
		int(stats.get("str", 0)), int(stats.get("vit", 0)), int(stats.get("agi", 0)), int(stats.get("int", 0)),
		int(stats.get("dex", 0)), int(stats.get("luk", 0)),
	]
	_refresh_stat_allocation()
	progression_wallet_label.text = "所持金 %d" % int(state.get("wallet", 0))
	var item_lines := PackedStringArray()
	for item in state.get("items", []):
		if item is Dictionary:
			item_lines.append("%s ×%d" % [str(item.get("display_name", item.get("id", "item"))), int(item.get("count", 0))])
	progression_items_label.text = "所持品: " + (" / ".join(item_lines) if not item_lines.is_empty() else "なし")
	_refresh_inventory_controls()
	_refresh_job_change_status(state.get("job_change_status", {}))


func _refresh_job_change_status(value: Variant) -> void:
	var status: Dictionary = value if value is Dictionary else {}
	var current_job := str(status.get("current_job_name", _progression_state.get("job_name", "")))
	var job_level := int(status.get("job_level", _progression_state.get("job_level", 1)))
	var required_job_level := int(status.get("required_job_level", 0))
	var unspent_points := int(status.get("unspent_skill_points", _progression_state.get("unspent_skill_points", 0)))
	var reason := str(status.get("reason", "転職情報を取得できません。"))
	if required_job_level > 0:
		_job_change_status_label.text = "現在: %s Job Lv.%d / 条件: Job Lv.%d以上・未配分スキルpoint 0（現在%d）\n%s" % [
			current_job,
			job_level,
			required_job_level,
			unspent_points,
			reason,
		]
	else:
		_job_change_status_label.text = "現在: %s Job Lv.%d\n%s" % [current_job, job_level, reason]
	_job_change_button.visible = bool(status.get("enabled", false)) and str(status.get("current_job_id", "")) == "acolyte"
	_job_change_button.disabled = not bool(status.get("enabled", false))


func _refresh_stat_allocation() -> void:
	var selected := progression_stat_select.selected
	var quotes: Dictionary = _progression_state.get("stat_allocations", {})
	var stat := str(progression_stat_select.get_item_metadata(selected)) if selected >= 0 else ""
	var quote: Dictionary = quotes.get(stat, {})
	var costs: PackedInt32Array = quote.get("affordable_costs", PackedInt32Array())
	var maximum := costs.size()
	var previous_count := int(progression_count.value)
	var minimum := 1 if maximum > 0 else 0
	progression_count.set_block_signals(true)
	progression_count.min_value = minimum
	progression_count.max_value = maximum
	var count := clampi(previous_count, minimum, maximum)
	progression_count.set_value_no_signal(count)
	progression_count.set_block_signals(false)
	var available := bool(_progression_state.get("allocation_available", false))
	progression_count.editable = available and maximum > 0
	progression_allocate_button.disabled = not progression_count.editable
	var next_cost := int(quote.get("next_cost", -1))
	if _progression_state.is_empty():
		progression_allocation_status.text = ""
	elif not available:
		progression_allocation_status.text = "戦闘中は配分できません"
	elif next_cost < 0:
		progression_allocation_status.text = "能力値は上限です（配分可能 0）"
	elif maximum == 0:
		progression_allocation_status.text = "ポイント不足（必要 %d／配分可能 0）" % next_cost
	else:
		progression_allocation_status.text = "必要 %d 点（配分可能 +%d）" % [costs[count - 1], maximum]


func apply_skill_tree_view(tree: Dictionary, tiers: Dictionary) -> void:
	_skill_tree_view = tree.duplicate(true)
	_skill_tree_tiers = tiers.duplicate(true)
	var signature := JSON.stringify(tree) + JSON.stringify(tiers)
	if signature == _skill_tree_signature:
		return
	_skill_tree_signature = signature
	if tree.is_empty():
		_skill_tree_graph.configure({}, _skills_by_id)
		_skill_detail_title.text = "スキルツリー"
		_skill_detail_body.text = "スキルツリーを読み込めません。"
		return
	_skill_learn_pending_id = ""
	_skill_tree_graph.configure(tree, _skills_by_id)
	if not _selected_skill_node_id.is_empty() and not _skill_tree_graph.node_buttons_by_id.has(_selected_skill_node_id):
		_selected_skill_node_id = ""
	if _selected_skill_node_id.is_empty():
		_skill_detail_title.text = "スキルツリー"
		var practice := bool(tree.get("practice_fixture", false))
		var tier_lines := PackedStringArray()
		for axis in ["hp", "mana", "statuses", "threat", "telegraph"]:
			var tier := str(tiers.get(axis, "untrained" if axis == "hp" else "none"))
			tier_lines.append("%s %s" % [_axis_label(axis), _perception_tier_name(axis, tier)])
		_skill_detail_body.text = "Job Lv.%d　スキルpoint %d\n%s\n\n系統nodeを選ぶと詳細を表示します。" % [
			int(tree.get("job_level", 1)),
			int(tree.get("skill_points", 0)),
			"\n".join(tier_lines) + ("\n練習fixture:全skill使用可・報酬なし" if practice else ""),
		]
	else:
		var selected_button := _skill_tree_graph.node_buttons_by_id.get(_selected_skill_node_id) as Button
		if is_instance_valid(selected_button):
			_render_skill_node_details(selected_button.get_meta("node_data", {}))
	_update_hotbar_layout()


func _tree_node_state(node: Dictionary, practice: bool) -> String:
	if bool(node.get("learned", false)):
		return "習得済み"
	if practice:
		return "練習fixtureでは習得不要"
	if not bool(node.get("prerequisites_met", false)):
		return "前提node未習得"
	if not bool(node.get("level_met", false)):
		return "Job Lv.不足"
	if not bool(node.get("points_met", false)):
		return "スキルpoint不足"
	if not bool(_progression_state.get("allocation_available", false)):
		return "戦闘終了後に習得可能"
	return "習得可能"


func _tree_grant_text(node: Dictionary) -> String:
	if str(node.get("grant_kind", "")) == "perception":
		return "%s感知 %s" % [_axis_label(str(node.get("grant_id", ""))), _perception_tier_name(str(node.get("grant_id", "")), str(node.get("tier", "none")))]
	return "技能 %s" % str(node.get("grant_id", ""))


func _on_skill_node_hovered(node: Dictionary) -> void:
	_render_skill_node_details(node)


func _on_skill_node_unhovered(node_id: String) -> void:
	if node_id == _selected_skill_node_id:
		return
	if _selected_skill_node_id.is_empty():
		_skill_detail_title.text = "スキルツリー"
		_skill_detail_body.text = "Job Lv.%d　スキルpoint %d\n\nnodeを選ぶと効果、前提、取得状況を表示します。" % [
			int(_skill_tree_view.get("job_level", 1)),
			int(_skill_tree_view.get("skill_points", 0)),
		]
	else:
		var selected_button := _skill_tree_graph.node_buttons_by_id.get(_selected_skill_node_id) as Button
		if is_instance_valid(selected_button):
			_render_skill_node_details(selected_button.get_meta("node_data", {}))


func _render_skill_node_details(node: Dictionary) -> void:
	if node.is_empty():
		return
	_skill_detail_title.text = str(node.get("display_name", node.get("id", "")))
	var lines := PackedStringArray()
	var description := str(node.get("description", ""))
	if not description.is_empty():
		lines.append(description)
	lines.append("必要point: %d　Job Lv.%d" % [int(node.get("cost", 0)), int(node.get("required_job_level", 1))])
	var node_by_id: Dictionary = {}
	for branch in _skill_tree_view.get("branches", []):
		if branch is Dictionary:
			for branch_node in branch.get("nodes", []):
				if branch_node is Dictionary:
					node_by_id[str(branch_node.get("id", ""))] = branch_node
	var prerequisites: Array = node.get("prerequisites", [])
	var prerequisite_names := PackedStringArray()
	for prerequisite in prerequisites:
		var prerequisite_node: Dictionary = node_by_id.get(str(prerequisite), {})
		prerequisite_names.append(str(prerequisite_node.get("display_name", prerequisite)))
	lines.append("前提: " + ("、".join(prerequisite_names) if not prerequisite_names.is_empty() else "なし"))
	if bool(node.get("learned", false)):
		lines.append("状態: 習得済み")
	elif bool(_skill_tree_view.get("practice_fixture", false)):
		lines.append("状態: 練習fixtureでは習得不要（全skill使用可）")
	elif bool(node.get("available", false)):
		lines.append("状態: 取得可能。nodeをクリックすると習得します。")
	else:
		lines.append("取得不可: " + _tree_node_state(node, false))
	var grant_kind := str(node.get("grant_kind", ""))
	var grant_id := str(node.get("grant_id", ""))
	if grant_kind == "skill":
		var skill: Dictionary = _skills_by_id.get(grant_id, {})
		if not skill.is_empty():
			var grant_rank := int(node.get("grant_rank", 1))
			var skill_rank_parameters: Dictionary = {}
			var rank_values: Variant = skill.get("rank_parameters", [])
			if rank_values is Array and grant_rank > 0 and grant_rank <= rank_values.size() and rank_values[grant_rank - 1] is Dictionary:
				skill_rank_parameters = rank_values[grant_rank - 1]
			var target_rule := str(skill.get("target_rule", ""))
			if not target_rule.is_empty():
				var target_name := "自分" if target_rule == "self_only" else ("戦闘不能の味方" if target_rule == "friendly_knocked_out" else ("味方 / 不死の敵" if target_rule == "friendly_or_undead_hostile" else ("味方 / 悪魔・不死の敵" if target_rule == "friendly_or_demon_or_undead_hostile" else ("敵" if target_rule == "hostile" else "味方"))))
				if target_rule == "ground_position":
					target_name = "地面（range %sm）" % int(skill.get("range_m", 0))
				lines.append("対象: " + target_name)
			if str(skill.get("activation_kind", "active")) == "passive":
				lines.append("発動: 常時効果・CombatRequestからは使用不可")
				lines.append("習得rank: %d / %d（選択rankではなく習得rankを適用）" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1))])
			for pair in [["mana_cost", "MP", ""], ["range_m", "射程", "m"], ["cast_ticks", "詠唱", "秒"], ["cooldown_ticks", "再使用", "秒"], ["gcd_ticks", "共通CD", "秒"], ["recovery_ticks", "回復", "秒"], ["effect_duration_ticks", "効果時間", "秒"]]:
				var key := str(pair[0])
				if not skill_rank_parameters.has(key) and not skill.has(key):
					continue
				var value := int(skill_rank_parameters.get(key, skill.get(key, 0)))
				if key.ends_with("_ticks"):
					lines.append("%s: %.1f%s" % [str(pair[1]), float(value) / 20.0, str(pair[2])])
				else:
					var detail_name := "SP/MP" if key == "mana_cost" and grant_id == "al_heal" else str(pair[1])
					lines.append("%s: %d%s" % [detail_name, value, str(pair[2])])
			if grant_id == "al_blessing":
				lines.append("STR/INT/DEX: +%d" % grant_rank)
	elif grant_kind == "perception":
		var axis := grant_id
		var current_tier := str(_skill_tree_tiers.get(axis, "untrained" if axis == "hp" else "none"))
		lines.append("感知: %s → %s" % [_perception_tier_name(axis, current_tier), _perception_tier_name(axis, str(node.get("tier", "none")))])
	if str(node.get("execution_state", "implemented")) == "not_implemented" and int(node.get("cost", 0)) > 0:
		lines.append("注意: 効果未実装です。取得するとポイントを消費し、現状は払い戻し機能がありません。")
	_skill_detail_body.text = "\n".join(lines)


func _on_skill_graph_node_pressed(node_id: String) -> void:
	if _skill_learn_pending_id == node_id or not _skill_tree_graph.can_learn(node_id):
		return
	_skill_learn_pending_id = node_id
	_selected_skill_node_id = node_id
	_skill_tree_graph.set_busy(true)
	var button := _skill_tree_graph.node_buttons_by_id.get(node_id) as Button
	if is_instance_valid(button):
		_render_skill_node_details(button.get_meta("node_data", {}))
	skill_node_learn_requested.emit(node_id)
	call_deferred("_clear_skill_learn_pending", node_id)


func _on_skill_graph_node_use_requested(skill_id: String, rank: int) -> void:
	if skill_id.is_empty() or rank < 1:
		return
	skill_rank_use_requested.emit(skill_id, rank)
	close_open_dock()


func _clear_skill_learn_pending(node_id: String) -> void:
	if _skill_learn_pending_id != node_id:
		return
	_skill_learn_pending_id = ""
	_skill_tree_graph.set_busy(false)


func apply_shop_view(shops: Array) -> void:
	_shop_view = shops.duplicate(true)
	_refresh_inventory_controls()


func _refresh_inventory_controls() -> void:
	if _inventory_rows == null or _shop_rows == null:
		return
	var signature := JSON.stringify([_progression_state, _shop_view])
	if signature == _inventory_signature:
		return
	_inventory_signature = signature
	_render_shop()
	_render_inventory(_progression_state)


func _render_inventory(state: Dictionary) -> void:
	if _inventory_rows == null:
		return
	_clear_container(_inventory_rows)
	var can_change_equipment := bool(state.get("allocation_available", false))
	var shop_id := _available_shop_id()
	for item in state.get("items", []):
		if not item is Dictionary:
			continue
		var row := HBoxContainer.new()
		var name := Label.new()
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var detail := _item_detail(item)
		name.text = "%s ×%d%s" % [str(item.get("display_name", item.get("id", "item"))), int(item.get("count", 0)), ("　" + detail) if not detail.is_empty() else ""]
		row.add_child(name)
		if str(item.get("kind", "")) == "consumable":
			var use := Button.new()
			use.set_meta("item_use_id", str(item.get("id", "")))
			use.text = "使う"
			use.tooltip_text = "通常のcore item requestとして使用。回復余地がない場合は消費されません。"
			use.focus_mode = Control.FOCUS_NONE
			use.pressed.connect(_emit_item_use.bind(str(item.get("id", ""))))
			row.add_child(use)
		if int(item.get("sell_price", -1)) >= 0 and not shop_id.is_empty():
			var sell := Button.new()
			sell.text = "1個売る"
			sell.disabled = not bool(_shop_view_available(shop_id))
			sell.pressed.connect(_emit_stack_sell.bind(shop_id, str(item.get("id", "")), 1))
			row.add_child(sell)
		_inventory_rows.add_child(row)
	for instance in state.get("equipment_instances", []):
		if not instance is Dictionary:
			continue
		var row := HBoxContainer.new()
		var label := Label.new()
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		label.text = "%s　%s%s" % [str(instance.get("display_name", instance.get("id", "equipment"))), _equipment_slot_label(str(instance.get("slot", ""))), "　装備中" if bool(instance.get("equipped", false)) else ""]
		label.tooltip_text = _item_detail(instance)
		row.add_child(label)
		var instance_id := int(instance.get("instance_id", -1))
		var item_id := str(instance.get("id", ""))
		if bool(instance.get("equipped", false)):
			var unequip := Button.new()
			unequip.set_meta("equipment_slot", str(instance.get("slot", "")))
			unequip.text = "外す"
			unequip.disabled = not can_change_equipment
			unequip.pressed.connect(_emit_equipment_unequip.bind(str(instance.get("slot", ""))))
			row.add_child(unequip)
		else:
			var equip := Button.new()
			equip.set_meta("equipment_instance_id", instance_id)
			equip.text = "装備"
			equip.disabled = not can_change_equipment
			equip.pressed.connect(_emit_equipment_equip.bind(instance_id))
			row.add_child(equip)
			if not shop_id.is_empty() and int(instance.get("sell_price", -1)) >= 0:
				var sell_equipment := Button.new()
				sell_equipment.text = "売る"
				sell_equipment.disabled = not bool(_shop_view_available(shop_id))
				sell_equipment.pressed.connect(_emit_equipment_sell.bind(shop_id, item_id, instance_id))
				row.add_child(sell_equipment)
		_inventory_rows.add_child(row)
	if state.get("items", []).is_empty() and state.get("equipment_instances", []).is_empty():
		_add_muted_label(_inventory_rows, "所持品・装備なし")
	if not can_change_equipment:
		_add_muted_label(_inventory_rows, "装備変更は戦闘終了後に行えます。")


func _render_shop() -> void:
	_clear_container(_shop_rows)
	if _shop_view.is_empty():
		_add_muted_label(_shop_rows, "利用できるshopはありません。")
		return
	for shop in _shop_view:
		if not shop is Dictionary:
			continue
		var shop_id := str(shop.get("id", ""))
		var available := bool(shop.get("available", false))
		_add_muted_label(_shop_rows, "%s　%s" % [str(shop.get("display_name", shop_id)), "利用範囲内" if available else "中央campから%d m以内・非戦闘時" % int(shop.get("radius_m", 0))])
		for item in shop.get("listings", []):
			if not item is Dictionary:
				continue
			var row := HBoxContainer.new()
			var label := Label.new()
			label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			label.text = "%s　%s" % [str(item.get("display_name", item.get("id", "item"))), _item_detail(item)]
			row.add_child(label)
			var buy_price := int(item.get("buy_price", -1))
			if buy_price >= 0:
				var buy := Button.new()
				buy.set_meta("shop_id", shop_id)
				buy.set_meta("shop_item_id", str(item.get("id", "")))
				buy.text = "買う %d" % buy_price
				buy.disabled = not available or int(_progression_state.get("wallet", 0)) < buy_price or not bool(_progression_state.get("allocation_available", false))
				buy.tooltip_text = "中央安全campの非戦闘時だけ利用できます。購入はcoreが距離・所持金・上限を検証します。"
				buy.pressed.connect(_emit_shop_buy.bind(shop_id, str(item.get("id", "")), 1))
				row.add_child(buy)
			_shop_rows.add_child(row)


func _item_detail(item: Dictionary) -> String:
	match str(item.get("kind", "")):
		"consumable":
			var effect := "HP" if str(item.get("effect", "")) == "restore_hp" else "MP"
			return "%s +%d / item CD %.1f秒" % [effect, int(item.get("effect_amount", 0)), float(item.get("cooldown_ticks", 0)) / 20.0]
		"equipment":
			var parts := PackedStringArray()
			var bonuses: Dictionary = item.get("stat_bonuses", {})
			for stat in ["str", "vit", "agi", "int", "dex", "luk"]:
				if int(bonuses.get(stat, 0)) > 0:
					parts.append("%s +%d" % [stat.to_upper(), int(bonuses.get(stat, 0))])
			var senses: Dictionary = item.get("perception_bonuses", {})
			for axis in ["hp", "mana", "statuses", "threat", "telegraph"]:
				if str(senses.get(axis, "none")) != "none":
					parts.append("%s感知 %s" % [_axis_label(axis), _perception_tier_name(axis, str(senses[axis]))])
			return ", ".join(parts)
		"material": return "素材"
		_: return ""


func _available_shop_id() -> String:
	for shop in _shop_view:
		if shop is Dictionary and bool(shop.get("available", false)):
			return str(shop.get("id", ""))
	return ""


func _shop_view_available(shop_id: String) -> bool:
	for shop in _shop_view:
		if shop is Dictionary and str(shop.get("id", "")) == shop_id:
			return bool(shop.get("available", false))
	return false


func _equipment_slot_label(slot: String) -> String:
	match slot:
		"weapon": return "武器"
		"armor": return "防具"
		"accessory": return "装飾"
		_: return slot


func _axis_label(axis: String) -> String:
	match axis:
		"hp": return "HP"
		"mana": return "MP"
		"statuses": return "状態"
		"threat": return "敵意"
		"telegraph": return "予兆"
		_: return axis


func _clear_container(container: VBoxContainer) -> void:
	for child in container.get_children():
		container.remove_child(child)
		child.queue_free()


func _add_muted_label(container: VBoxContainer, text_value: String) -> void:
	var label := Label.new()
	label.text = text_value
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.add_theme_color_override("font_color", Color(0.76, 0.82, 0.84, 0.9))
	container.add_child(label)


func _emit_skill_node_learn(node_id: String) -> void:
	skill_node_learn_requested.emit(node_id)


func _emit_item_use(item_id: String) -> void:
	item_use_requested.emit(item_id)


func _emit_shop_buy(shop_id: String, item_id: String, quantity: int) -> void:
	shop_buy_requested.emit(shop_id, item_id, quantity)


func _emit_stack_sell(shop_id: String, item_id: String, quantity: int) -> void:
	stack_sell_requested.emit(shop_id, item_id, quantity)


func _emit_equipment_sell(shop_id: String, item_id: String, instance_id: int) -> void:
	equipment_sell_requested.emit(shop_id, item_id, instance_id)


func _emit_equipment_equip(instance_id: int) -> void:
	equipment_equip_requested.emit(instance_id)


func _emit_equipment_unequip(slot: String) -> void:
	equipment_unequip_requested.emit(slot)


func _apply_xp_gauge(label: Label, bar: ProgressBar, name: String, total_xp: int, to_next: int, progress: int, required: int) -> void:
	if to_next < 0:
		label.text = "%s XP %d　上限" % [name, total_xp]
		bar.max_value = 1.0
		bar.value = 1.0
		return
	label.text = "%s XP %d　次Lvまで %d" % [name, total_xp, to_next]
	bar.max_value = maxf(1.0, float(required))
	bar.value = float(progress)


func _configure_perception_controls() -> void:
	for axis in PERCEPTION_AXIS_ROWS:
		var row_path := "Layout/PracticePanel/Content/Items/PerceptionAxes/%s" % PERCEPTION_AXIS_ROWS[axis]
		var row := get_node(row_path)
		var tier_select := row.get_node("Tier") as OptionButton
		var options := ["untrained", "life_sense", "precise"] if axis == "hp" else ["none", "basic", "precise"]
		for tier in options:
			var index := tier_select.item_count
			tier_select.add_item(_perception_tier_name(axis, tier))
			tier_select.set_item_metadata(index, tier)
		tier_select.item_selected.connect(func(index: int, axis_name: String = axis, select: OptionButton = tier_select):
			perception_axis_set.emit(axis_name, str(select.get_item_metadata(index)))
		)
		(row.get_node("Advance") as Button).pressed.connect(func(axis_name: String = axis): perception_axis_advance.emit(axis_name))
		(row.get_node("Reset") as Button).pressed.connect(func(axis_name: String = axis): perception_axis_reset.emit(axis_name))


func sync_perception_tiers(tiers: Dictionary) -> void:
	var parts := PackedStringArray()
	var order := ["hp", "mana", "statuses", "threat", "telegraph"]
	for axis in order:
		var tier := str(tiers.get(axis, "untrained" if axis == "hp" else "none"))
		parts.append("%s:%s" % [_perception_axis_name(axis), _perception_tier_name(axis, tier)])
		var row := get_node("Layout/PracticePanel/Content/Items/PerceptionAxes/%s" % PERCEPTION_AXIS_ROWS[axis])
		var select := row.get_node("Tier") as OptionButton
		for index in range(select.item_count):
			if str(select.get_item_metadata(index)) == tier:
				select.select(index)
				break
	perception_summary.text = "感知 " + " / ".join(parts)


func _perception_axis_name(axis: String) -> String:
	match axis:
		"hp": return "HP"
		"mana": return "MP"
		"statuses": return "状態"
		"threat": return "敵意"
		"telegraph": return "予兆"
		_: return axis


func _perception_tier_name(axis: String, tier: String) -> String:
	match tier:
		"untrained", "none": return "未習得"
		"life_sense": return "生命"
		"basic": return "基本"
		"precise": return "精密"
		_: return tier


func configure_skills(presentations: Array) -> bool:
	if not skill_presentations_are_valid(presentations):
		set_feedback("スキル表示定義に不足、重複、または不正な対象規則があります。")
		return false
	var by_id: Dictionary = {}
	for value in presentations:
		var skill_id := str(value.get("id", ""))
		by_id[skill_id] = value.duplicate(true)
	var groups: Array = [
		[$Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots, NUMBERED_SKILLS + AUXILIARY_SKILLS],
	]
	for group in groups:
		var container := group[0] as Container
		var assignments: Array = group[1]
		for assignment in assignments:
			var slot_key := str(assignment[0])
			var skill_id := str(assignment[1])
			if not by_id.has(skill_id):
				set_feedback("ホットバーに必要なスキル定義がありません: %s" % skill_id)
				return false
			var slot := SKILL_SLOT_SCENE.instantiate() as SkillSlot
			container.add_child(slot)
			var request_rank := int(assignment[2]) if assignment.size() > 2 else 0
			slot.configure(by_id[skill_id], slot_key, request_rank)
			slot.skill_requested.connect(_emit_skill_request)
			slot.skill_rank_use_requested.connect(_emit_skill_rank_use_request)
			slot.skill_rank_selection_requested.connect(_emit_skill_rank_selection)
			_skill_slots.append(slot)
	_skills_by_id = by_id
	_update_teleport_button()
	_update_warp_buttons()
	_update_holy_water_button()
	_update_hotbar_layout()
	return true


func skill_presentations_are_valid(presentations: Array) -> bool:
	var by_id: Dictionary = {}
	for value in presentations:
		if not value is Dictionary:
			return false
		var skill_id := str(value.get("id", ""))
		var target_rule := str(value.get("target_rule", ""))
		var activation_kind := str(value.get("activation_kind", ""))
		if skill_id.is_empty() or by_id.has(skill_id) or activation_kind not in ["active", "passive"] or target_rule not in ["self_only", "friendly", "friendly_or_undead_hostile", "friendly_or_demon_or_undead_hostile", "friendly_knocked_out", "hostile", "ground_position"]:
			return false
		var maximum_rank := int(value.get("max_rank", 0))
		var learned_rank := int(value.get("learned_rank", -1))
		var selected_rank := int(value.get("selected_rank", 0))
		var rank_parameters: Variant = value.get("rank_parameters", null)
		if maximum_rank < 1 or learned_rank < 0 or learned_rank > maximum_rank or selected_rank < 1 or selected_rank > maximum_rank or not rank_parameters is Array or rank_parameters.size() != maximum_rank:
			return false
		if skill_id == "al_teleport":
			var transfer: Variant = value.get("world_transfer", null)
			if not transfer is Dictionary or str(transfer.get("kind", "")) != "teleport" or transfer.get("rank_1_destinations") != PackedStringArray(["random"]) or transfer.get("rank_2_destinations") != PackedStringArray(["random", "save_point"]):
				return false
		if skill_id == "al_warp":
			var transfer: Variant = value.get("world_transfer", null)
			if not transfer is Dictionary or str(transfer.get("kind", "")) != "warp_portal":
				return false
			for rank in range(1, 5):
				var choices: Variant = transfer.get("rank_%d_destinations" % rank, null)
				var expected := PackedStringArray(["save_point"])
				for slot in range(rank - 1):
					expected.append("memo_%d" % slot)
				if choices != expected:
					return false
		if skill_id == "al_holywater":
			var crafting: Variant = value.get("crafting_effect", null)
			if not crafting is Dictionary or str(crafting.get("kind", "")) != "aqua_benedicta" or str(crafting.get("terrain_requirement", "")) != "water" or str(crafting.get("ingredient_item_id", "")) != "empty_bottle" or int(crafting.get("ingredient_quantity", 0)) != 1 or str(crafting.get("product_item_id", "")) != "holy_water" or int(crafting.get("product_quantity", 0)) != 1 or str(crafting.get("request_kind", "")) != "use_skill":
				return false
		for index in range(rank_parameters.size()):
			var parameters: Variant = rank_parameters[index]
			if not parameters is Dictionary or int(parameters.get("rank", 0)) != index + 1 or str(parameters.get("execution_state", "")) not in ["implemented", "legacy_compatible", "not_implemented"]:
				return false
			if str(parameters.get("execution_state")) != "not_implemented" and (int(parameters.get("mana_cost", -1)) < 0 or int(parameters.get("cast_ticks", -1)) < 0 or int(parameters.get("cooldown_ticks", -1)) < 0):
				return false
		by_id[skill_id] = true
	for assignment in NUMBERED_SKILLS + AUXILIARY_SKILLS:
		if not by_id.has(str(assignment[1])):
			return false
	return true


func skill_presentation(skill_id: String) -> Dictionary:
	return _skills_by_id.get(skill_id, {})


func sync_skill_presentations(presentations: Array) -> void:
	var signature := JSON.stringify(presentations)
	if signature == _skill_presentation_signature:
		return
	_skill_presentation_signature = signature
	var updated: Dictionary = {}
	for value in presentations:
		if value is Dictionary:
			updated[str(value.get("id", ""))] = value.duplicate(true)
	_skills_by_id = updated
	_update_teleport_button()
	_update_warp_buttons()
	_update_holy_water_button()
	for slot in _skill_slots:
		var skill_id := str(slot.get("skill_id"))
		if _skills_by_id.has(skill_id):
			slot.call("sync_access", _skills_by_id[skill_id])
	_update_hotbar_layout()
	if is_instance_valid(_skill_tree_graph) and not _skill_tree_view.is_empty():
		_skill_tree_graph.configure(_skill_tree_view, _skills_by_id)
		if not _selected_skill_node_id.is_empty():
			var selected_button := _skill_tree_graph.node_buttons_by_id.get(_selected_skill_node_id) as Button
			if is_instance_valid(selected_button):
				_render_skill_node_details(selected_button.get_meta("node_data", {}))


func _update_teleport_button() -> void:
	var skill: Dictionary = _skills_by_id.get("al_teleport", {})
	var learned := int(skill.get("learned_rank", 0)) > 0 or bool(skill.get("practice_fixture", false))
	teleport_button.visible = not skill.is_empty() and learned
	teleport_button.disabled = skill.is_empty() or not learned


func _update_warp_buttons() -> void:
	var skill: Dictionary = _skills_by_id.get("al_warp", {})
	var learned_rank := int(skill.get("learned_rank", 0))
	var learned := learned_rank > 0 or bool(skill.get("practice_fixture", false))
	warp_button.visible = learned
	warp_button.disabled = not learned
	warp_memo_button.visible = learned_rank >= 2
	warp_memo_button.disabled = learned_rank < 2
	warp_memo_button.tooltip_text = "AL_WARP rank 2以上。現在位置をactor別memoへ登録します。"


func _update_holy_water_button() -> void:
	var skill: Dictionary = _skills_by_id.get("al_holywater", {})
	var crafting: Variant = skill.get("crafting_effect", {})
	var learned := int(skill.get("learned_rank", 0)) > 0 or bool(skill.get("practice_fixture", false))
	holy_water_button.visible = not skill.is_empty() and learned
	holy_water_button.disabled = skill.is_empty() or not learned or not crafting is Dictionary or str(crafting.get("kind", "")) != "aqua_benedicta"
	holy_water_button.tooltip_text = "水場で空き瓶1本とMP10を使い、DEX短縮の詠唱後に聖水を1個作ります。"


func _emit_skill_request(skill_id: String) -> void:
	skill_requested.emit(skill_id)


func _emit_skill_rank_use_request(skill_id: String, rank: int) -> void:
	skill_rank_use_requested.emit(skill_id, rank)


func _emit_skill_rank_selection(skill_id: String, rank: int) -> void:
	skill_rank_selection_requested.emit(skill_id, rank)


func _update_player_combat_status(status: Dictionary, entities: Array, current_tick: int) -> void:
	var observer_id := int(_current_view.get("observer", -1))
	var player: Dictionary = {}
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == observer_id:
			player = entity
			break
	var current_mp := int(player.get("current_mp", 0))
	var current_hp := int(player.get("current_hp", 0))
	for slot in _skill_slots:
		slot.call("apply_status", status, current_mp, current_hp)
	_update_combat_status_summary(status, entities, current_tick)


func _entity_name(entities: Array, entity_id: int) -> String:
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			var role := str(entity.get("role", ""))
			if role == "player":
				return "自分"
			var name := str(entity.get("name", _role_name(role)))
			return "%s (#%d)" % [name, entity_id] if str(entity.get("faction", "")) == "enemy" else name
	return ""


func apply_view(
	view: Dictionary,
	selected_entity_id: int,
	session_summary: Dictionary,
	report: Dictionary,
	party_state: Dictionary,
	player_combat_status: Dictionary,
	current_tick: int
) -> void:
	_current_view = view
	_selected_entity_id = selected_entity_id
	var entities: Array = view.get("entities", [])
	var allies: Array[Dictionary] = []
	for entity in entities:
		if entity is Dictionary and entity.get("faction", "ally") == "ally":
			allies.append(entity)
	allies.sort_custom(func(first: Dictionary, second: Dictionary): return _party_sort_key(first) < _party_sort_key(second))
	_update_party_rows(allies, entities)
	_update_selected_target(entities)
	_update_self_resources(entities)
	_update_combat_and_party_state(session_summary, report, party_state)
	_update_player_combat_status(player_combat_status, entities, current_tick)
	_update_hotbar_layout()
	sync_perception_tiers(view.get("perception_tiers", {}))
	world_overlay_layer.call("apply_projection", view, _selected_entity_id, _hp_warning_threshold)


func apply_diagnostics(actions: Array, current_tick: int) -> void:
	$Layout/PracticePanel/Content/Items/TickLabel.text = "開発tick: %d" % current_tick
	var lines := PackedStringArray()
	for action in actions:
		if not action is Dictionary:
			continue
		var role := str(action.get("role", "NPC"))
		var target := str(action.get("target_role", ""))
		var destination: Variant = action.get("destination", null)
		var details := "%s → %s: %s" % [role, target if not target.is_empty() else "対象なし", str(action.get("reason", ""))]
		if destination is Vector3:
			details += " / 移動(%.1f, %.1f)" % [destination.x, destination.z]
		lines.append(details)
	$Layout/PracticePanel/Content/Items/AIDiagnostics.text = "\n".join(lines) if not lines.is_empty() else "NPC診断なし"


func set_feedback(message: String) -> void:
	append_message("system", "通知", message)


func show_combat_feedback_preview(message: String, duration_seconds: float = 3.5) -> void:
	var safe_message := _sanitize_message(message).strip_edges()
	if safe_message.is_empty():
		clear_combat_feedback_preview()
		return
	combat_feedback_preview.text = "戦闘: %s" % safe_message
	combat_feedback_preview.tooltip_text = safe_message
	_combat_feedback_preview_remaining = maxf(0.1, duration_seconds)
	_update_combat_feedback_preview_visibility()


func clear_combat_feedback_preview() -> void:
	_combat_feedback_preview_remaining = 0.0
	if is_instance_valid(combat_feedback_preview):
		combat_feedback_preview.text = ""
		combat_feedback_preview.tooltip_text = ""
		combat_feedback_preview.visible = false


func advance_combat_feedback_preview(delta: float) -> void:
	if _gameplay_paused or not is_instance_valid(combat_feedback_preview) or _combat_feedback_preview_remaining <= 0.0:
		return
	_combat_feedback_preview_remaining = maxf(0.0, _combat_feedback_preview_remaining - maxf(0.0, delta))
	if _combat_feedback_preview_remaining <= 0.0:
		clear_combat_feedback_preview()
	else:
		_update_combat_feedback_preview_visibility()


func _update_combat_feedback_preview_visibility() -> void:
	if is_instance_valid(combat_feedback_preview):
		combat_feedback_preview.visible = _combat_feedback_preview_remaining > 0.0 and not _command_panel_collapsed


func set_boss_rechallenge_available(available: bool) -> void:
	boss_rechallenge_button.visible = available
	boss_rechallenge_button.disabled = _gameplay_paused


func set_camp_recovery_state(available: bool, reason: String) -> void:
	_camp_recovery_available = available
	_camp_recovery_reason = reason
	var button := $Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton as Button
	button.disabled = not available or _gameplay_paused
	button.tooltip_text = "非戦闘中、戦闘不能の仲間がいる場合に安全なcampへ戻ります。KOはHP1/MP0で復帰し、生存者のHP/MPと進捗は維持します。帰還後はRestになります。"
	if not available and not reason.is_empty():
		button.tooltip_text += "\n" + reason
	_update_camp_recovery_reason()


func _update_camp_recovery_reason() -> void:
	var reason_label := $Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueReason as Label
	if not _camp_recovery_available and not _camp_recovery_reason.is_empty():
		reason_label.text = _camp_recovery_reason
		reason_label.visible = true
	elif _gameplay_paused:
		reason_label.text = "ポーズ中は利用できません。"
		reason_label.visible = true
	else:
		reason_label.text = ""
		reason_label.visible = false


func append_combat_feedback(event: Dictionary) -> String:
	var kind := str(event.get("kind", ""))
	var message := _combat_feedback_text(event)
	if message.is_empty():
		return ""
	var rejection_key := _combat_rejection_key(event)
	var was_following_latest := _log_following_latest and _is_log_near_bottom()
	var scroll_before := combat_log_scroll.scroll_vertical
	if not rejection_key.is_empty() and rejection_key == _last_rejection_key and not _combat_log_messages.is_empty():
		_last_combat_log_repeat += 1
		_combat_log_messages[-1] = "%s ×%d" % [message, _last_combat_log_repeat]
		var last_row := combat_log_rows.get_child(combat_log_rows.get_child_count() - 1) as Label
		last_row.text = _combat_log_messages[-1]
		_after_log_change(was_following_latest, scroll_before, 0.0)
		return message
	_last_combat_log_repeat = 1
	_last_rejection_key = rejection_key
	_combat_log_messages.append(message)
	var row := Label.new()
	row.name = "CombatEvent%d" % _next_log_row_id
	_next_log_row_id += 1
	row.text = message
	row.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	row.add_theme_font_size_override("font_size", 12)
	combat_log_rows.add_child(row)
	var removed_height := 0.0
	while _combat_log_messages.size() > MAX_COMBAT_LOG_ENTRIES:
		_combat_log_messages.pop_front()
		var oldest := combat_log_rows.get_child(0) as Control
		removed_height += oldest.get_combined_minimum_size().y + combat_log_rows.get_theme_constant("separation")
		combat_log_rows.remove_child(oldest)
		oldest.queue_free()
	_after_log_change(was_following_latest, scroll_before, removed_height)
	return message


func clear_combat_log() -> void:
	_combat_log_messages.clear()
	_last_combat_log_repeat = 1
	_last_rejection_key = ""
	_log_following_latest = true
	_log_unread_count = 0
	_update_latest_button()
	for row in combat_log_rows.get_children():
		combat_log_rows.remove_child(row)
		row.queue_free()
	_applying_log_scroll = true
	combat_log_scroll.scroll_vertical = 0
	_applying_log_scroll = false
	_update_command_tab_labels()


func combat_log_messages() -> Array[String]:
	return _combat_log_messages.duplicate()


func scroll_combat_log_to_latest() -> void:
	_log_following_latest = true
	_log_unread_count = 0
	_update_latest_button()
	_update_command_tab_labels()
	_queue_log_scroll_update(true, 0.0)


func _after_log_change(was_following_latest: bool, scroll_before: float, removed_height: float) -> void:
	if was_following_latest:
		_log_following_latest = true
		if _active_command_tab == "combat_log" and not _command_panel_collapsed:
			_log_unread_count = 0
		else:
			_log_unread_count += 1
	else:
		_log_following_latest = false
		_log_unread_count += 1
	_update_latest_button()
	_update_command_tab_labels()
	_queue_log_scroll_update(was_following_latest, maxf(0.0, scroll_before - removed_height))


func _queue_log_scroll_update(follow_latest: bool, restore_value: float) -> void:
	_log_pending_follow = follow_latest
	_log_pending_restore = restore_value
	if _log_scroll_update_pending:
		return
	_log_scroll_update_pending = true
	_apply_pending_log_scroll.call_deferred()


func _apply_pending_log_scroll() -> void:
	await get_tree().process_frame
	# Let ScrollContainer recalculate its range after rows are added or evicted.
	await get_tree().process_frame
	_applying_log_scroll = true
	for _layout_pass in range(2):
		var scroll_bar := combat_log_scroll.get_v_scroll_bar()
		var scroll_limit := maxf(0.0, scroll_bar.max_value - scroll_bar.page)
		if _log_pending_follow:
			combat_log_scroll.scroll_vertical = int(scroll_limit)
		else:
			combat_log_scroll.scroll_vertical = int(minf(_log_pending_restore, scroll_limit))
		await get_tree().process_frame
	_applying_log_scroll = false
	_log_scroll_update_pending = false


func _is_log_near_bottom() -> bool:
	var scroll_bar := combat_log_scroll.get_v_scroll_bar()
	return scroll_bar.max_value - scroll_bar.page - combat_log_scroll.scroll_vertical <= 20.0


func _on_log_scroll_value_changed(value: float) -> void:
	if _applying_log_scroll:
		return
	var scroll_bar := combat_log_scroll.get_v_scroll_bar()
	_log_following_latest = scroll_bar.max_value - scroll_bar.page - value <= 20.0
	_log_pending_follow = _log_following_latest
	_log_pending_restore = value
	if _log_following_latest and _active_command_tab == "combat_log" and not _command_panel_collapsed:
		_log_unread_count = 0
	_update_latest_button()
	_update_command_tab_labels()


func _update_latest_button() -> void:
	log_latest_button.visible = _log_unread_count > 0
	log_latest_button.text = "新着%d件　最新へ" % _log_unread_count


func _combat_rejection_key(event: Dictionary) -> String:
	if str(event.get("kind", "")) != "request_rejected":
		return ""
	return "%s|%s|%s|%s" % [
		str(event.get("source_id", "")),
		str(event.get("skill_id", "")),
		str(event.get("target_id", "")),
		str(event.get("rejection_reason", "")),
	]


func _combat_feedback_text(event: Dictionary) -> String:
	var kind := str(event.get("kind", ""))
	var source := _feedback_actor_name(event, "source")
	var target := _feedback_actor_name(event, "target")
	var amount_text := ""
	if event.has("amount"):
		amount_text = " %d" % int(event["amount"])
	var status_name := str(event.get("status_name", "状態"))
	var skill_name := str(event.get("skill_name", "スキル"))
	match kind:
		"normal_attack":
			var attack_kind := str(event.get("attack_kind", "hit"))
			var attack_text := "通常攻撃"
			match attack_kind:
				"critical_hit": attack_text = "クリティカル攻撃"
				"miss": attack_text = "通常攻撃が外れた"
				"perfect_dodge": attack_text = "攻撃を回避"
				_: attack_text = "通常攻撃"
			if event.has("amount") and attack_kind in ["hit", "critical_hit"]:
				attack_text += " %d" % int(event["amount"])
			return "%sの%s → %s" % [source, attack_text, target]
		"damage": return "%sが%sに%sダメージ" % [source, target, amount_text] if event.has("amount") else "%sが%sから被弾" % [target, source]
		"heal":
			var text := "%sが%sを%s回復" % [source, target, amount_text] if event.has("amount") else "%sが%sを回復" % [source, target]
			if event.has("overheal") and int(event["overheal"]) > 0:
				text += "（過剰%d）" % int(event["overheal"])
			return text
		"shield_absorbed": return "%sの盾が攻撃を吸収%s" % [target, amount_text]
		"status_applied": return "%sに%sを付与%s" % [target, status_name, _status_event_details(event)]
		"status_removed": return "%sの%sが解除%s" % [target, status_name, _status_event_details(event)]
		"cleansed": return "%sの%sを浄化%s" % [target, status_name, _status_event_details(event)]
		"threat_changed": return "%sへの敵意が変化%s" % [target, "（%d）" % int(event["threat_current"]) if event.has("threat_current") else ""]
		"knocked_out": return "%sが戦闘不能" % target
		"revived": return "%sが%sを蘇生" % [source, target]
		"cast_started": return "%sが%sを詠唱" % [source, skill_name]
		"cast_completed":
			if str(event.get("skill_id", "")) == "al_holywater":
				return "%sが聖水を1個作成" % source
			return "%sが%sを発動" % [source, skill_name]
		"cast_cancelled": return "%sの詠唱が中断" % source
		"request_rejected": return "スキル要求: " + _rejection_name(str(event.get("rejection_reason", "")))
		"mana_spent": return "%sがMPを消費%s" % [source, amount_text]
		"mana_restored": return "%sが%sのMPを回復%s" % [source, target, amount_text]
		"boss_phase_changed": return "%sが%sへ移行" % [source, str(event.get("phase_name", "新たな段階"))]
		"attack_blocked": return "%sへの遠距離物理攻撃をニューマが遮断" % target
		"ground_unit_placed": return "%sが%sを設置" % [source, skill_name]
		"warp_memo_registered": return "%sの現在位置をワープmemoへ登録" % source
		_: return ""


func _status_event_details(event: Dictionary) -> String:
	var details := PackedStringArray()
	if event.has("remaining_ticks"):
		details.append("残り%d tick" % int(event["remaining_ticks"]))
	if event.has("stacks"):
		details.append("stack %d" % int(event["stacks"]))
	if event.has("remaining_shield"):
		details.append("盾残量%d" % int(event["remaining_shield"]))
	return "（" + " / ".join(details) + "）" if not details.is_empty() else ""


func _feedback_actor_name(event: Dictionary, prefix: String) -> String:
	var actor_id := int(event.get(prefix + "_id", -1))
	if actor_id >= 0:
		var projected_name := _entity_name(_current_view.get("entities", []), actor_id)
		if not projected_name.is_empty():
			return projected_name
	var role_key := prefix + "_role"
	var role := str(event.get(role_key, ""))
	if role.is_empty():
		return "対象"
	return "自分" if role == "player" else _role_name(role)


func _rejection_name(reason: String) -> String:
	match reason:
		"terrain_query_unavailable": return "足元の地形を確認できません"
		"water_required": return "水場で使用してください"
		"empty_bottle_not_owned": return "空き瓶がありません"
		"inventory_capacity_exceeded": return "聖水の所持上限です"
		"blue_gemstone_not_owned": return "ブルージェムストーンがありません"
		"warp_portal_forbidden": return "このmapではワープポータルを使えません"
		"warp_portal_destination_unavailable": return "選択した転送先をこのsceneでは使えません"
		"warp_memo_registration_forbidden": return "このmapではmemoを登録できません"
		"ground_unit_capacity_reached": return "同時設置できるワープポータルは3つまでです"
		"ground_unit_overlap": return "ほかの地面ユニットと重なります"
		"skill_effect_not_implemented": return "この効果は後続段階で実装します"
		"not_enough_mana": return "MP不足"
		"out_of_range": return "射程外"
		"line_of_sight_blocked": return "視線が通らない"
		"ground_position_unavailable", "line_of_sight_unavailable": return "地面位置を確認できません"
		"invalid_ground": return "設置できない地面です"
		"global_cooldown": return "共通クールダウン中"
		"recovery": return "行動回復中"
		"cooldown": return "クールダウン中"
		"already_casting": return "詠唱中"
		"target_knocked_out": return "対象が戦闘不能"
		"target_requires_alive": return "生存対象が必要"
		_: return "使用できません"


func apply_telegraphs(warnings: Array) -> void:
	if warnings.is_empty():
		telegraph_summary.text = ""
		telegraph_summary.tooltip_text = ""
		return
	var entries := PackedStringArray()
	var details := PackedStringArray()
	for warning in warnings:
		if not warning is Dictionary:
			continue
		var caster := str(warning.get("caster_name", _role_name(str(warning.get("caster_role", "")))))
		var label := "%sの予兆" % caster
		if warning.has("remaining_ticks"):
			label += " 残り%d tick" % int(warning["remaining_ticks"])
		entries.append(label)
		var detail := label
		if warning.has("skill_name"):
			detail += " / " + str(warning["skill_name"])
		if warning.has("base_damage"):
			detail += " / 基礎ダメージ%d（対象の軽減等を適用する前）" % int(warning["base_damage"])
		details.append(detail)
	telegraph_summary.text = "\n".join(entries)
	telegraph_summary.tooltip_text = "\n".join(details)


func is_practice_open() -> bool:
	return practice_panel.visible


func combat_log_is_open() -> bool:
	return not _command_panel_collapsed and _active_command_tab == "combat_log"


func report_is_open() -> bool:
	return report_panel.visible


func party_row_for(entity_id: int) -> Control:
	for row in party_rows.get_children():
		if int(row.get_meta("entity_id", -1)) == entity_id:
			return row
	return null


func _update_party_rows(allies: Array[Dictionary], entities: Array) -> void:
	var companion_entities: Array[Dictionary] = []
	var observer_id := int(_current_view.get("observer", -1))
	var status_tier := str(_current_view.get("perception_tiers", {}).get("statuses", "none"))
	for entity in allies:
		if int(entity.get("id", -1)) != observer_id:
			companion_entities.append(entity)
	while party_rows.get_child_count() > companion_entities.size():
		var old_row := party_rows.get_child(party_rows.get_child_count() - 1)
		party_rows.remove_child(old_row)
		old_row.queue_free()
	while party_rows.get_child_count() < companion_entities.size():
		var row := PARTY_ROW_SCENE.instantiate()
		party_rows.add_child(row)
		row.entity_selected.connect(_on_entity_selected)
	for index in range(companion_entities.size()):
		var row := party_rows.get_child(index)
		var entity := companion_entities[index].duplicate(true)
		var threat_rank := _party_threat_rank(entities, int(entity.get("id", -1)))
		if threat_rank.is_empty():
			entity.erase("threat_rank")
		else:
			entity["threat_rank"] = threat_rank
		row.apply_entity(entity, int(entity.get("id", -1)) == _selected_entity_id, status_tier)
	call_deferred("_update_party_panel_layout")


func _update_selected_target(entities: Array) -> void:
	var selected: Dictionary = {}
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == _selected_entity_id:
			selected = entity
			break
	if selected.is_empty():
		target_name.text = "対象なし"
		target_role.text = ""
		target_life_state.text = ""
		target_health_bar.hide()
		target_health_text.text = ""
		target_mana_row.hide()
		target_mana_bar.value = 0.0
		target_mana_text.text = ""
		target_status.text = ""
		target_status.tooltip_text = ""
		threat_target.text = ""
		threat_target.tooltip_text = ""
		telegraph_summary.text = ""
		treat_threat_target("")
		return
	var role := str(selected.get("role", "entity"))
	var selected_name := str(selected.get("name", _role_name(role)))
	target_name.text = "%s (#%d)" % [selected_name, _selected_entity_id] if str(selected.get("faction", "")) == "enemy" else selected_name
	target_role.text = _role_detail(role)
	var alive := bool(selected.get("alive", true))
	target_life_state.text = "生存" if alive else "戦闘不能"
	target_life_state.add_theme_color_override("font_color", Color("#a8e8c2") if alive else Color("#ffb5a8"))
	_apply_target_health(selected)
	_apply_target_mana(selected)
	var status_display := _status_display(selected)
	target_status.text = str(status_display.get("text", "状態なし"))
	target_status.tooltip_text = str(status_display.get("tooltip", ""))
	var threat_id := int(selected.get("threat_target_id", -1))
	var threat_role := str(selected.get("threat_target_role", ""))
	var threat_name := ""
	if threat_id >= 0:
		for entity in entities:
			if entity is Dictionary and int(entity.get("id", -1)) == threat_id:
				threat_name = str(entity.get("name", _role_name(str(entity.get("role", "")))))
				break
	elif not threat_role.is_empty():
		threat_name = _role_name(threat_role)
	_update_threat_display(selected, entities, threat_name)


func _status_display(entity: Dictionary) -> Dictionary:
	var raw_statuses: Array = entity.get("statuses", [])
	if raw_statuses.is_empty():
		var has_status := bool(entity.get("status_present", false))
		return {
			"text": "状態あり" if has_status else "状態なし",
			"tooltip": "状態の種類は未習得です。" if has_status else "状態なし",
		}
	var unique_statuses: Dictionary = {}
	for status in raw_statuses:
		if not status is Dictionary:
			continue
		var key := str(status.get("id", status.get("display_name", "status")))
		if not unique_statuses.has(key):
			unique_statuses[key] = status
	var names := PackedStringArray()
	var details := PackedStringArray()
	for status_id in unique_statuses:
		var status: Dictionary = unique_statuses[status_id]
		var name := str(status.get("display_name", status_id))
		names.append(name)
		var detail := "%s (%s)" % [name, str(status_id)]
		if status.has("classification"):
			detail += " / " + ("有益" if status["classification"] == "beneficial" else "有害")
		if status.has("description"):
			detail += "\n" + str(status["description"])
		if status.has("remaining_ticks"):
			detail += "\n残り: %.2f秒" % (float(status["remaining_ticks"]) / 20.0)
		if status.has("stacks"):
			detail += " / stack %d" % int(status["stacks"])
		if status.has("remaining_shield"):
			detail += " / 盾残量%d" % int(status["remaining_shield"])
		details.append(detail)
	return {"text": "・".join(names), "tooltip": "\n".join(details)}


func _party_threat_rank(entities: Array, target_id: int) -> Dictionary:
	for entity in entities:
		if not entity is Dictionary or str(entity.get("faction", "")) != "enemy":
			continue
		for rank in entity.get("threat_ranks", []):
			if rank is Dictionary and int(rank.get("target_id", -1)) == target_id:
				return rank.duplicate(true)
	return {}


func _update_threat_display(selected: Dictionary, entities: Array, attention_name: String) -> void:
	var lines := PackedStringArray()
	lines.append("敵の注目: %s" % attention_name if not attention_name.is_empty() else "敵の注目: なし")
	var ranks: Array = selected.get("threat_ranks", [])
	if not ranks.is_empty():
		var ordered := PackedStringArray()
		var tooltip_lines := PackedStringArray(["順位は脅威値の降順。同点はEntityId順です。"])
		for rank in ranks:
			if not rank is Dictionary:
				continue
			var target_name_for_rank := _entity_name(entities, int(rank.get("target_id", -1)))
			if target_name_for_rank.is_empty():
				target_name_for_rank = _role_name(str(rank.get("target_role", "対象")))
			var entry := "%d:%s" % [int(rank.get("rank", 0)), target_name_for_rank]
			if rank.has("threat"):
				entry += "(%d)" % int(rank["threat"])
			ordered.append(entry)
			tooltip_lines.append(entry)
		lines.append("ヘイト順位: " + " > ".join(ordered))
		threat_target.tooltip_text = "\n".join(tooltip_lines)
	else:
		threat_target.tooltip_text = "現在の注目対象と、許可された順位情報を表示します。"
	threat_target.text = "\n".join(lines)


func _apply_target_health(entity: Dictionary) -> void:
	var mode := str(entity.get("health_mode", ""))
	match mode:
		"exact":
			var current_hp := int(entity.get("current_hp", 0))
			var maximum_hp := int(entity.get("maximum_hp", 0))
			target_health_bar.visible = maximum_hp > 0
			target_health_bar.value = 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
			target_health_text.text = "%d / %d" % [current_hp, maximum_hp]
		"percentage":
			target_health_bar.show()
			target_health_bar.value = int(entity.get("rounded_percent", 0))
			target_health_text.text = "生命感知"
		_:
			target_health_bar.value = 0.0
			target_health_bar.hide()
			target_health_text.text = _condition_name(str(entity.get("condition", "unknown")))


func _apply_target_mana(entity: Dictionary) -> void:
	if entity.has("mana_percentage"):
		target_mana_row.show()
		target_mana_bar.value = int(entity["mana_percentage"])
		target_mana_text.text = "魔力感知"
		target_mana_text.tooltip_text = "魔力は丸めた割合barだけで表示しています。"
		return
	if entity.has("current_mp") and entity.has("maximum_mp"):
		var current_mp := int(entity["current_mp"])
		var maximum_mp := int(entity["maximum_mp"])
		target_mana_row.show()
		target_mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
		target_mana_text.text = "%d / %d MP" % [current_mp, maximum_mp]
		target_mana_text.tooltip_text = "許可された精密魔力情報"
		return
	target_mana_row.hide()
	target_mana_bar.value = 0.0
	target_mana_text.text = ""
	target_mana_text.tooltip_text = ""


func _update_self_resources(entities: Array) -> void:
	var player_view: Dictionary = {}
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == int(_current_view.get("observer", -2)):
			player_view = entity
			break
	if player_view.is_empty():
		self_health_bar.value = 0.0
		self_health_bar.hide()
		self_health_text.text = "-- / --"
		self_mana_row.hide()
		self_mana_bar.value = 0.0
		self_mana_text.text = "-- / --"
		self_name.text = "プレイヤー"
		self_status.text = "状態不明"
		return
	self_health_bar.show()
	self_name.text = str(player_view.get("name", _role_name(str(player_view.get("role", "player")))))
	var self_status_projection := _status_display(player_view)
	self_status.text = str(self_status_projection.get("text", "状態なし"))
	self_status.tooltip_text = str(self_status_projection.get("tooltip", ""))
	var current_hp := int(player_view.get("current_hp", 0))
	var maximum_hp := int(player_view.get("maximum_hp", 0))
	var health_percent := 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
	self_health_bar.value = health_percent
	self_health_text.text = "%d / %d" % [current_hp, maximum_hp]
	HealthBarStyle.apply_health(self_health_bar, health_percent, _hp_warning_threshold)
	var has_mana := player_view.has("current_mp") and player_view.has("maximum_mp")
	self_mana_row.visible = has_mana
	self_mana_bar.visible = has_mana
	if has_mana:
		var current_mp := int(player_view["current_mp"])
		var maximum_mp := int(player_view["maximum_mp"])
		self_mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
		self_mana_text.text = "%d / %d" % [current_mp, maximum_mp]
		HealthBarStyle.apply_mana(self_mana_bar)
	else:
		self_mana_bar.value = 0.0
		self_mana_text.text = "-- / --"


func _update_combat_and_party_state(session: Dictionary, report: Dictionary, party: Dictionary) -> void:
	var order_name := str(party.get("order", "follow"))
	if session.get("active", false):
		combat_state.text = "撤退中" if order_name == "retreat" else "戦闘中"
	else:
		match order_name:
			"rest": combat_state.text = "休憩中"
			"wait": combat_state.text = "待機中"
			"gather": combat_state.text = "集合中"
			"follow": combat_state.text = "追従中"
			"retreat": combat_state.text = "撤退中"
			"attack": combat_state.text = "攻撃待機"
			_: combat_state.text = "待機中"
	var order := _order_name(order_name)
	var target_id := int(party.get("target_id", -1))
	if target_id >= 0:
		var target_display := _entity_name(_current_view.get("entities", []), target_id)
		order += " → %s" % (target_display if not target_display.is_empty() else "ID%d" % target_id)
	var mode := "定点" if party.get("hunting_mode", "move_with_player") == "camp" else "移動"
	party_mode.text = "指示: %s　狩り: %s" % [order, mode]
	var hunting_enabled := bool(party.get("autonomous_hunting", false))
	var hunting_state := str(party.get("hunting_state", "idle"))
	var hunting_target := int(party.get("hunting_target_id", -1))
	var hunting_target_name := _entity_name(_current_view.get("entities", []), hunting_target) if hunting_target >= 0 else ""
	hunting_status.text = "自律狩り: %s / %s%s" % ["ON" if hunting_enabled else "OFF", hunting_state, " → " + hunting_target_name if not hunting_target_name.is_empty() else ""]
	hunting_status.tooltip_text = str(party.get("hunting_reason", ""))
	$Layout/CommandPanel/Content/HuntingRow/HuntingControl/AutonomousHuntingButton.text = "自律狩り停止 H" if hunting_enabled else "自律狩り開始 H"
	var previous_report_key := str(report_panel.call("report_key"))
	var report_changed := bool(report_panel.call("apply_report", report))
	if report.is_empty():
		if _active_dock == "report":
			_set_open_dock("")
		_report_seen_key = ""
	else:
		report_toggle.visible = true
		if report_changed and str(report_panel.call("report_key")) != previous_report_key:
			_report_seen_key = ""
	_update_command_tab_labels()
	_refresh_dock_buttons()


func _on_entity_selected(entity_id: int) -> void:
	entity_selected.emit(entity_id)


func _emit_order(order: String) -> void:
	party_order_requested.emit(order)


func _emit_hunting_mode(mode: String) -> void:
	hunting_mode_requested.emit(mode)


func _toggle_practice() -> void:
	_toggle_dock("practice")


func _toggle_report() -> void:
	_toggle_dock("report")


func _toggle_progression() -> void:
	if _active_dock == "progression":
		close_open_dock()
		return
	if _progression_state.is_empty():
		return
	_progression_auto_resume = not _gameplay_paused
	if _progression_auto_resume:
		pause_requested.emit()
		_pause_menu.call("open_external_view")
	elif bool(_pause_menu.call("is_pause_active")):
		_pause_menu.call("open_external_view")
	_set_open_dock("progression")
	_select_progression_tab("skills")


func _toggle_dock(name: String) -> void:
	if _active_dock == name:
		close_open_dock()
	else:
		_set_open_dock(name)


func _set_open_dock(name: String) -> void:
	if name == "log":
		select_command_tab("combat_log")
		return
	if name == "report" and not bool(report_panel.call("has_report")):
		name = ""
	if name == "progression" and _progression_state.is_empty():
		name = ""
	if name == "practice" and not _practice_fixture_mode:
		name = ""
	_active_dock = name
	practice_panel.visible = name == "practice"
	report_panel.visible = name == "report"
	progression_panel.visible = name == "progression"
	_progression_backdrop.visible = name == "progression"
	target_panel.visible = name == "target"
	_help_panel.visible = name == "help"
	var help_backdrop := _help_panel.get_meta("backdrop") as ColorRect
	if help_backdrop != null:
		help_backdrop.visible = name == "help"
	if name == "report":
		_report_seen_key = str(report_panel.call("report_key"))
	if name == "progression":
		_layout_progression_modal()
	_refresh_dock_buttons()


func _close_report() -> void:
	if _active_dock == "report":
		close_open_dock()


func close_open_dock() -> bool:
	if _active_dock.is_empty():
		return false
	var was_progression := _active_dock == "progression"
	_set_open_dock("")
	if was_progression and _progression_auto_resume:
		_progression_auto_resume = false
		resume_requested.emit()
		return true
	if bool(_pause_menu.call("is_pause_active")):
		_pause_menu.call("return_to_pause_menu")
	return true


func handle_scroll_wheel(event: InputEvent) -> bool:
	if not event is InputEventMouseButton or not event.pressed or event.button_index not in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		return false
	var scroll_controls: Array[ScrollContainer] = [
		$Layout/PracticePanel/Content,
		report_panel.get_node("Content/ReportScroll"),
		message_scroll,
		combat_log_scroll,
		_skill_graph_scroll,
		progression_scroll,
		_help_scroll,
	]
	for scroll in scroll_controls:
		if not scroll.is_visible_in_tree() or not scroll.get_global_rect().has_point(event.position):
			continue
		var scroll_bar := scroll.get_v_scroll_bar()
		var scroll_limit := maxi(0, int(scroll_bar.max_value - scroll_bar.page))
		var direction := -1 if event.button_index == MOUSE_BUTTON_WHEEL_UP else 1
		scroll.scroll_vertical = clampi(scroll.scroll_vertical + direction * 48, 0, scroll_limit)
		return true
	return false


func _refresh_dock_buttons() -> void:
	practice_toggle.text = "閉じる" if _active_dock == "practice" else "練習"
	progression_toggle.text = "閉じる" if _active_dock == "progression" else "育成"
	$Layout/SelfPanel/Content/SelectionRow/TargetInfoButton.text = "対象情報を閉じる" if _active_dock == "target" else "対象情報"
	var current_report_key := str(report_panel.call("report_key"))
	if current_report_key.is_empty():
		report_toggle.text = "結果"
		report_toggle.visible = false
	elif _active_dock == "report":
		report_toggle.text = "閉じる"
		report_toggle.visible = true
	elif _report_seen_key != current_report_key:
		report_toggle.text = "新着"
		report_toggle.visible = true
	else:
		report_toggle.text = "結果"
		report_toggle.visible = true
	_update_command_tab_labels()


func _apply_panel_style(panel: PanelContainer) -> void:
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.035, 0.055, 0.075, 0.78)
	style.border_color = Color(0.54, 0.7, 0.73, 0.66)
	style.set_border_width_all(1)
	style.set_corner_radius_all(7)
	style.content_margin_left = 9.0
	style.content_margin_right = 9.0
	style.content_margin_top = 7.0
	style.content_margin_bottom = 7.0
	panel.add_theme_stylebox_override("panel", style)


func _apply_hud_theme() -> void:
	var hud_theme := Theme.new()
	var normal := StyleBoxFlat.new()
	normal.bg_color = Color(0.075, 0.12, 0.15, 0.9)
	normal.border_color = Color(0.4, 0.58, 0.62, 0.72)
	normal.set_border_width_all(1)
	normal.set_corner_radius_all(5)
	normal.content_margin_left = 7.0
	normal.content_margin_right = 7.0
	normal.content_margin_top = 4.0
	normal.content_margin_bottom = 4.0
	var hover := normal.duplicate() as StyleBoxFlat
	hover.bg_color = Color(0.12, 0.2, 0.23, 0.96)
	hover.border_color = Color(0.68, 0.84, 0.82, 0.9)
	var pressed := normal.duplicate() as StyleBoxFlat
	pressed.bg_color = Color(0.04, 0.09, 0.11, 0.96)
	var disabled := normal.duplicate() as StyleBoxFlat
	disabled.bg_color = Color(0.045, 0.07, 0.085, 0.82)
	disabled.border_color = Color(0.23, 0.31, 0.33, 0.55)
	hud_theme.set_stylebox("normal", "Button", normal)
	hud_theme.set_stylebox("hover", "Button", hover)
	hud_theme.set_stylebox("pressed", "Button", pressed)
	hud_theme.set_stylebox("disabled", "Button", disabled)
	hud_theme.set_color("font_color", "Button", Color(0.9, 0.95, 0.94, 1.0))
	hud_theme.set_color("font_hover_color", "Button", Color(1.0, 1.0, 1.0, 1.0))
	hud_theme.set_color("font_pressed_color", "Button", Color(0.78, 0.91, 0.88, 1.0))
	hud_theme.set_color("font_disabled_color", "Button", Color(0.55, 0.62, 0.62, 0.86))
	ui_root.theme = hud_theme


func _disable_focus(node: Node) -> void:
	if node is Control:
		node.focus_mode = Control.FOCUS_NONE
	for child in node.get_children():
		_disable_focus(child)


func _party_sort_key(entity: Dictionary) -> int:
	var role := str(entity.get("role", ""))
	match role:
		"player": return 0
		"tank": return 1
		"melee_dps", "melee": return 2
		"magic_dps", "mage": return 3
		_: return 100 + int(entity.get("id", 0))


func _role_name(role: String) -> String:
	match role:
		"player": return "ヒーラー"
		"tank": return "Tank"
		"melee", "melee_dps": return "Melee"
		"mage", "magic_dps": return "Mage"
		"enemy", "training_enemy": return "訓練敵"
		_: return role


func _role_detail(role: String) -> String:
	match role:
		"player": return "自分"
		"tank": return "前衛"
		"melee", "melee_dps": return "近接"
		"mage", "magic_dps": return "魔法"
		"enemy", "training_enemy": return "敵"
		_: return ""


func _condition_name(condition: String) -> String:
	match condition:
		"healthy": return "健康"
		"wounded": return "負傷"
		"critical": return "危険"
		_: return "状態不明"


func _order_name(order: String) -> String:
	match order:
		"follow": return "Follow"
		"wait": return "Wait"
		"gather": return "Gather"
		"attack": return "Attack"
		"retreat": return "Retreat"
		"rest": return "Rest"
		_: return order


func _outcome_text(outcome: String) -> String:
	match outcome:
		"victory": return "勝利"
		"defeat": return "全滅"
		"retreat": return "撤退"
		"interrupted": return "中断"
		_: return outcome


func treat_threat_target(name: String) -> void:
	threat_target.text = "敵の注目: %s" % name if not name.is_empty() else "敵の注目: なし"
