extends Button

signal skill_requested(skill_id: String)

var skill_id := ""
var slot_key := ""
var presentation: Dictionary = {}
var locked := false

@onready var key_label: Label = $Content/TopRow/KeyLabel
@onready var cost_label: Label = $Content/TopRow/CostLabel
@onready var name_label: Label = $Content/SkillName
@onready var hint_label: Label = $Content/BottomRow/HintLabel
@onready var cooldown_label: Label = $Content/BottomRow/CooldownLabel
@onready var cooldown_fill: ProgressBar = $CooldownFill


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	pressed.connect(_on_pressed)
	cooldown_fill.show_percentage = false
	cooldown_fill.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_apply_slot_style()


func configure(skill: Dictionary, key: String) -> void:
	skill_id = str(skill.get("id", ""))
	slot_key = key
	key_label.text = key
	sync_access(skill)


func sync_access(skill: Dictionary) -> void:
	presentation = skill.duplicate(true)
	locked = bool(skill.get("locked", false))
	cost_label.text = "MP %d" % int(skill.get("mana_cost", 0))
	var skill_name := str(skill.get("display_name", skill_id))
	name_label.text = ("未習得 " if locked else "") + skill_name
	if not locked and bool(skill.get("practice_fixture", false)) and not bool(skill.get("learned", false)):
		name_label.text = "練習 " + skill_name
	name_label.add_theme_color_override("font_color", Color(0.73, 0.77, 0.79) if locked else Color(0.95, 0.97, 0.98))
	tooltip_text = _tooltip(skill) + ("\n未習得: treeで正式習得すると通常fieldで使えます。" if locked else ("\n練習fixture: 全skillを使用できます。" if bool(skill.get("practice_fixture", false)) and not bool(skill.get("learned", false)) else ""))
	disabled = false


func apply_status(status: Dictionary, current_mp: int) -> void:
	var cooldowns: Dictionary = status.get("cooldowns", {})
	var skill_cooldown := maxi(0, int(cooldowns.get(skill_id, 0)))
	var gcd_remaining := maxi(0, int(status.get("gcd_remaining_ticks", 0)))
	var remaining := maxi(skill_cooldown, gcd_remaining)
	var maximum := maxi(1, maxi(int(presentation.get("cooldown_ticks", 0)), int(presentation.get("gcd_ticks", 0))))
	cooldown_fill.visible = remaining > 0
	cooldown_fill.value = clampf(100.0 * float(remaining) / float(maximum), 0.0, 100.0)
	if skill_cooldown >= gcd_remaining and skill_cooldown > 0:
		cooldown_label.text = "CD %.1f秒" % (float(skill_cooldown) / 20.0)
		cooldown_label.visible = true
	elif gcd_remaining > 0:
		cooldown_label.text = "共通 %.1f秒" % (float(gcd_remaining) / 20.0)
		cooldown_label.visible = true
	else:
		cooldown_label.text = ""
		cooldown_label.visible = false
	var mana_cost := int(presentation.get("mana_cost", 0))
	hint_label.text = "未習得" if locked else ("MP不足" if current_mp < mana_cost else "")
	hint_label.visible = not hint_label.text.is_empty()
	disabled = false


func _on_pressed() -> void:
	if not skill_id.is_empty():
		skill_requested.emit(skill_id)


func _tooltip(skill: Dictionary) -> String:
	var target_name := "自分" if skill.get("target_rule") == "self_only" else ("戦闘不能の味方" if skill.get("target_rule") == "friendly_knocked_out" else ("敵" if skill.get("target_rule") == "hostile" else "味方"))
	var lines := PackedStringArray([
		str(skill.get("display_name", skill.get("id", ""))),
		str(skill.get("description", "")),
		"対象: %s" % target_name,
		"MP: %d" % int(skill.get("mana_cost", 0)),
		"詠唱: %s" % _seconds(int(skill.get("cast_ticks", 0))),
		"再使用: %s" % _seconds(int(skill.get("cooldown_ticks", 0))),
		"共通CD: %s" % _seconds(int(skill.get("gcd_ticks", 0))),
		"回復: %s" % _seconds(int(skill.get("recovery_ticks", 0))),
		"射程: %dm" % int(skill.get("range_m", 0)),
		"視線: %s" % ("必要" if skill.get("requires_line_of_sight", false) else "不要"),
	])
	return "\n".join(lines)


func _seconds(ticks: int) -> String:
	return "%.1f秒" % (float(ticks) / 20.0)


func _apply_slot_style() -> void:
	var normal := StyleBoxFlat.new()
	normal.bg_color = Color(0.07, 0.1, 0.14, 0.86)
	normal.border_color = Color(0.48, 0.62, 0.68, 0.76)
	normal.set_border_width_all(1)
	normal.set_corner_radius_all(5)
	normal.content_margin_left = 3.0
	normal.content_margin_right = 3.0
	normal.content_margin_top = 2.0
	normal.content_margin_bottom = 3.0
	var hover := normal.duplicate() as StyleBoxFlat
	hover.bg_color = Color(0.13, 0.22, 0.27, 0.94)
	add_theme_stylebox_override("normal", normal)
	add_theme_stylebox_override("hover", hover)
	add_theme_stylebox_override("pressed", hover)
