extends CanvasLayer

signal entity_selected(entity_id: int)
signal sense_requested
signal practice_damage_requested
signal practice_poison_requested
signal training_reset_requested
signal combat_start_requested
signal combat_retreat_requested
signal party_order_requested(order: String)
signal hunting_mode_requested(mode: String)
signal skill_requested(skill_id: String)

const PARTY_ROW_SCENE := preload("res://scenes/ui/party_member_row.tscn")
const SKILL_SLOT_SCENE := preload("res://scenes/ui/skill_slot.tscn")
const SkillSlot = preload("res://scripts/ui/skill_slot.gd")
const NUMBERED_SKILLS := [
	["1", "basic_heal"], ["2", "quick_heal"], ["3", "greater_heal"], ["4", "magic_bolt"],
	["5", "regen"], ["6", "barrier"], ["7", "blessing"], ["8", "protection"],
	["9", "poison"], ["0", "cleanse"],
]
const AUXILIARY_SKILLS := [["U", "resurrection"], ["M", "meditation"], ["T", "taunt"], ["R", "fade"]]

@onready var ui_root: Control = $Layout
@onready var party_panel: PanelContainer = $Layout/PartyPanel
@onready var party_rows: VBoxContainer = $Layout/PartyPanel/Content/PartyRows
@onready var target_panel: PanelContainer = $Layout/TargetPanel
@onready var target_name: Label = $Layout/TargetPanel/Content/IdentityRow/TargetName
@onready var target_role: Label = $Layout/TargetPanel/Content/IdentityRow/TargetRole
@onready var target_life_state: Label = $Layout/TargetPanel/Content/IdentityRow/TargetLifeState
@onready var target_health_bar: ProgressBar = $Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar
@onready var target_health_text: Label = $Layout/TargetPanel/Content/TargetHealthRow/TargetHealthText
@onready var target_status: Label = $Layout/TargetPanel/Content/TargetStatus
@onready var threat_target: Label = $Layout/TargetPanel/Content/ThreatTarget
@onready var combat_state: Label = $Layout/CommandPanel/Content/CombatState
@onready var party_mode: Label = $Layout/CommandPanel/Content/PartyMode
@onready var practice_panel: PanelContainer = $Layout/PracticePanel
@onready var report_panel: PanelContainer = $Layout/ReportPanel
@onready var report_toggle: Button = $Layout/CommandPanel/Content/UtilityRow/ReportToggle
@onready var report_title: Label = $Layout/ReportPanel/Content/ResultTitle
@onready var report_text: Label = $Layout/ReportPanel/Content/ReportText
@onready var self_health_bar: ProgressBar = $Layout/HotbarPanel/Content/SelfHealthRow/SelfHealthBar
@onready var self_health_text: Label = $Layout/HotbarPanel/Content/SelfHealthRow/SelfHealthText
@onready var self_mana_bar: ProgressBar = $Layout/HotbarPanel/Content/SelfManaRow/SelfManaBar
@onready var self_mana_text: Label = $Layout/HotbarPanel/Content/SelfManaRow/SelfManaText
@onready var cast_status: Label = $Layout/HotbarPanel/Content/CastRow/CastStatus
@onready var cast_progress: ProgressBar = $Layout/HotbarPanel/Content/CastRow/CastProgress
@onready var cooldown_summary: Label = $Layout/HotbarPanel/Content/CooldownSummary
@onready var feedback_label: Label = $Layout/HotbarPanel/Content/Feedback

var _current_view: Dictionary = {}
var _selected_entity_id := -1
var _skills_by_id: Dictionary = {}
var _skill_slots: Array[Control] = []


func _ready() -> void:
	_disable_focus(ui_root)
	ui_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	practice_panel.hide()
	report_panel.hide()
	report_toggle.hide()
	target_health_bar.show_percentage = false
	self_health_bar.show_percentage = false
	self_mana_bar.show_percentage = false
	cast_progress.show_percentage = false
	cast_progress.hide()
	_apply_panel_style(party_panel)
	_apply_panel_style(target_panel)
	_apply_panel_style($Layout/CommandPanel)
	_apply_panel_style($Layout/HotbarPanel)
	_apply_panel_style(practice_panel)
	_apply_panel_style(report_panel)
	_connect_controls()


func _connect_controls() -> void:
	$Layout/CommandPanel/Content/CombatButtons/StartCombatButton.pressed.connect(func(): combat_start_requested.emit())
	$Layout/CommandPanel/Content/CombatButtons/RetreatButton.pressed.connect(func(): combat_retreat_requested.emit())
	$Layout/CommandPanel/Content/Orders/FollowButton.pressed.connect(_emit_order.bind("follow"))
	$Layout/CommandPanel/Content/Orders/WaitButton.pressed.connect(_emit_order.bind("wait"))
	$Layout/CommandPanel/Content/Orders/GatherButton.pressed.connect(_emit_order.bind("gather"))
	$Layout/CommandPanel/Content/Orders/RestButton.pressed.connect(_emit_order.bind("rest"))
	$Layout/CommandPanel/Content/HuntingModes/CampButton.pressed.connect(_emit_hunting_mode.bind("camp"))
	$Layout/CommandPanel/Content/HuntingModes/MobileButton.pressed.connect(_emit_hunting_mode.bind("move_with_player"))
	$Layout/CommandPanel/Content/UtilityRow/PracticeToggle.pressed.connect(_toggle_practice)
	report_toggle.pressed.connect(_toggle_report)
	$Layout/PracticePanel/Content/SenseButton.pressed.connect(func(): sense_requested.emit())
	$Layout/PracticePanel/Content/PracticeDamageButton.pressed.connect(func(): practice_damage_requested.emit())
	$Layout/PracticePanel/Content/PracticePoisonButton.pressed.connect(func(): practice_poison_requested.emit())
	$Layout/PracticePanel/Content/ResetButton.pressed.connect(func(): training_reset_requested.emit())
	$Layout/ReportPanel/Content/CloseReportButton.pressed.connect(_toggle_report)


func configure_skills(presentations: Array) -> bool:
	var by_id: Dictionary = {}
	for value in presentations:
		if not value is Dictionary:
			set_feedback("スキル表示定義の形式が不正です。")
			return false
		var skill_id := str(value.get("id", ""))
		var target_rule := str(value.get("target_rule", ""))
		if skill_id.is_empty() or by_id.has(skill_id) or target_rule not in ["self_only", "friendly", "friendly_knocked_out", "hostile"]:
			set_feedback("スキル表示定義にID重複または不正な対象規則があります。")
			return false
		by_id[skill_id] = value.duplicate(true)
	var groups: Array = [
		[$Layout/HotbarPanel/Content/SkillSlots, NUMBERED_SKILLS],
		[$Layout/HotbarPanel/Content/AuxiliarySlots, AUXILIARY_SKILLS],
	]
	for group in groups:
		var container := group[0] as HBoxContainer
		var assignments: Array = group[1]
		for assignment in assignments:
			var slot_key := str(assignment[0])
			var skill_id := str(assignment[1])
			if not by_id.has(skill_id):
				set_feedback("ホットバーに必要なスキル定義がありません: %s" % skill_id)
				return false
			var slot := SKILL_SLOT_SCENE.instantiate() as SkillSlot
			container.add_child(slot)
			slot.configure(by_id[skill_id], slot_key)
			slot.skill_requested.connect(_emit_skill_request)
			_skill_slots.append(slot)
	_skills_by_id = by_id
	return true


func skill_presentation(skill_id: String) -> Dictionary:
	return _skills_by_id.get(skill_id, {})


func _emit_skill_request(skill_id: String) -> void:
	skill_requested.emit(skill_id)


func _update_player_combat_status(status: Dictionary, entities: Array, current_tick: int) -> void:
	var observer_id := int(_current_view.get("observer", -1))
	var player: Dictionary = {}
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == observer_id:
			player = entity
			break
	var current_mp := int(player.get("current_mp", 0))
	for slot in _skill_slots:
		slot.call("apply_status", status, current_mp)
	var gcd_remaining := int(status.get("gcd_remaining_ticks", 0))
	var recovery_remaining := int(status.get("recovery_remaining_ticks", 0))
	cooldown_summary.text = "共通CD %.1f秒　回復 %.1f秒" % [
		float(gcd_remaining) / 20.0,
		float(recovery_remaining) / 20.0,
	]
	var cast: Dictionary = status.get("cast", {})
	if cast.is_empty():
		cast_status.text = "詠唱なし"
		cast_progress.value = 0.0
		cast_progress.hide()
		return
	var started_tick := int(cast.get("started_at_tick", current_tick))
	var finishes_tick := int(cast.get("completes_at_tick", started_tick))
	var duration := maxi(1, finishes_tick - started_tick)
	var remaining := maxi(0, finishes_tick - current_tick)
	cast_progress.value = clampf(100.0 * float(current_tick - started_tick) / float(duration), 0.0, 100.0)
	cast_progress.show()
	var skill_id := str(cast.get("skill_id", ""))
	var skill_name := str(skill_presentation(skill_id).get("display_name", skill_id))
	var target_name_for_cast := _entity_name(entities, int(cast.get("target", -1)))
	cast_status.text = "詠唱: %s → %s　残り%.1f秒" % [
		skill_name,
		target_name_for_cast if not target_name_for_cast.is_empty() else "対象",
		float(remaining) / 20.0,
	]


func _entity_name(entities: Array, entity_id: int) -> String:
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			return str(entity.get("name", _role_name(str(entity.get("role", "")))))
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
	_update_party_rows(allies)
	_update_selected_target(entities)
	_update_self_resources(entities)
	_update_combat_and_party_state(session_summary, report, party_state)
	_update_player_combat_status(player_combat_status, entities, current_tick)


func apply_diagnostics(actions: Array, current_tick: int) -> void:
	$Layout/PracticePanel/Content/TickLabel.text = "開発tick: %d" % current_tick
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
	$Layout/PracticePanel/Content/AIDiagnostics.text = "\n".join(lines) if not lines.is_empty() else "NPC診断なし"


func set_feedback(message: String) -> void:
	feedback_label.text = message
	feedback_label.visible = not message.is_empty()


func is_practice_open() -> bool:
	return practice_panel.visible


func party_row_for(entity_id: int) -> Control:
	for row in party_rows.get_children():
		if int(row.get_meta("entity_id", -1)) == entity_id:
			return row
	return null


func _update_party_rows(allies: Array[Dictionary]) -> void:
	while party_rows.get_child_count() > allies.size():
		var old_row := party_rows.get_child(party_rows.get_child_count() - 1)
		party_rows.remove_child(old_row)
		old_row.queue_free()
	while party_rows.get_child_count() < allies.size():
		var row := PARTY_ROW_SCENE.instantiate()
		party_rows.add_child(row)
		row.entity_selected.connect(_on_entity_selected)
	for index in range(allies.size()):
		var row := party_rows.get_child(index)
		var entity := allies[index]
		row.apply_entity(entity, int(entity.get("id", -1)) == _selected_entity_id)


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
		target_status.text = ""
		treat_threat_target("")
		return
	var role := str(selected.get("role", "entity"))
	target_name.text = str(selected.get("name", _role_name(role)))
	target_role.text = _role_detail(role)
	var alive := bool(selected.get("alive", true))
	target_life_state.text = "生存" if alive else "戦闘不能"
	target_life_state.add_theme_color_override("font_color", Color("#a8e8c2") if alive else Color("#ffb5a8"))
	_apply_target_health(selected)
	target_status.text = "状態あり" if selected.get("status_present", false) else "状態なし"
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
	treat_threat_target(threat_name)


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


func _update_self_resources(entities: Array) -> void:
	var player_view: Dictionary = {}
	for entity in entities:
		if entity is Dictionary and int(entity.get("id", -1)) == int(_current_view.get("observer", -2)):
			player_view = entity
			break
	if player_view.is_empty():
		self_health_bar.value = 0.0
		self_health_text.text = "HP --"
		self_mana_bar.hide()
		self_mana_text.text = "MP --"
		return
	var current_hp := int(player_view.get("current_hp", 0))
	var maximum_hp := int(player_view.get("maximum_hp", 0))
	self_health_bar.value = 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
	self_health_text.text = "HP %d / %d" % [current_hp, maximum_hp]
	var has_mana := player_view.has("current_mp") and player_view.has("maximum_mp")
	self_mana_bar.visible = has_mana
	if has_mana:
		var current_mp := int(player_view["current_mp"])
		var maximum_mp := int(player_view["maximum_mp"])
		self_mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
		self_mana_text.text = "MP %d / %d" % [current_mp, maximum_mp]
	else:
		self_mana_bar.value = 0.0
		self_mana_text.text = "MP --"


func _update_combat_and_party_state(session: Dictionary, report: Dictionary, party: Dictionary) -> void:
	if session.get("active", false):
		combat_state.text = "戦闘中"
	elif not report.is_empty():
		combat_state.text = "戦闘終了: %s" % _outcome_text(str(report.get("outcome", "unknown")))
	else:
		combat_state.text = "戦闘待機"
	var order := _order_name(str(party.get("order", "follow")))
	var mode := "定点" if party.get("hunting_mode", "move_with_player") == "camp" else "移動"
	party_mode.text = "指示: %s　狩り: %s" % [order, mode]
	report_toggle.visible = not report.is_empty()
	if report.is_empty():
		report_panel.hide()
		report_toggle.text = "戦闘結果"
		return
	report_title.text = "結果: %s　%.1f秒" % [
		_outcome_text(str(report.get("outcome", "unknown"))),
		float(report.get("duration_seconds", 0.0)),
	]
	var lines := PackedStringArray()
	for actor in report.get("actors", []):
		if not actor is Dictionary:
			continue
		var role := "ID%d" % int(actor.get("actor_id", 0))
		for entity in _current_view.get("entities", []):
			if entity is Dictionary and int(entity.get("id", -1)) == int(actor.get("actor_id", -2)):
				role = _role_name(str(entity.get("role", role)))
				break
		lines.append("%s  与%d / 回復%d(+%d) / 蘇生%d / 状態浄化%d" % [
			role,
			int(actor.get("damage_dealt", 0)),
			int(actor.get("healing_effective", 0)),
			int(actor.get("overheal", 0)),
			int(actor.get("revives", 0)),
			int(actor.get("cleansed_status_count", 0)),
		])
	report_text.text = "\n".join(lines)


func _on_entity_selected(entity_id: int) -> void:
	entity_selected.emit(entity_id)


func _emit_order(order: String) -> void:
	party_order_requested.emit(order)


func _emit_hunting_mode(mode: String) -> void:
	hunting_mode_requested.emit(mode)


func _toggle_practice() -> void:
	practice_panel.visible = not practice_panel.visible
	if practice_panel.visible:
		report_panel.hide()


func _toggle_report() -> void:
	if report_toggle.visible:
		report_panel.visible = not report_panel.visible
		if report_panel.visible:
			practice_panel.hide()
		report_toggle.text = "結果を閉じる" if report_panel.visible else "戦闘結果"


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
