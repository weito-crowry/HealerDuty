extends Button

signal skill_requested(skill_id: String)
signal skill_rank_selection_requested(skill_id: String, rank: int)

const IconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")

var skill_id := ""
var slot_key := ""
var presentation: Dictionary = {}
var locked := false
var _practice_access := false

@onready var key_label: Label = $KeyLabel
@onready var icon_texture: TextureRect = $Icon
@onready var icon_shade: ColorRect = $IconShade
@onready var cost_label: Label = $CostLabel
@onready var name_label: Label = $SkillName
@onready var hint_label: Label = $HintLabel
@onready var cooldown_label: Label = $CooldownLabel
@onready var cooldown_fill: ProgressBar = $CooldownFill


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	pressed.connect(_on_pressed)
	cooldown_fill.show_percentage = false
	cooldown_fill.mouse_filter = Control.MOUSE_FILTER_IGNORE
	icon_texture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	icon_shade.mouse_filter = Control.MOUSE_FILTER_IGNORE
	key_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cost_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	name_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hint_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cooldown_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_apply_slot_style()


func configure(skill: Dictionary, key: String) -> void:
	skill_id = str(skill.get("id", ""))
	slot_key = key
	key_label.text = key
	sync_access(skill)


func sync_access(skill: Dictionary) -> void:
	presentation = skill.duplicate(true)
	locked = bool(skill.get("locked", false))
	_practice_access = bool(skill.get("practice_fixture", false))
	var can_show := not locked or _practice_access
	visible = can_show
	if not can_show:
		icon_texture.texture = null
		icon_texture.tooltip_text = ""
		tooltip_text = ""
		cost_label.text = ""
		name_label.text = ""
		hint_label.text = ""
		hint_label.hide()
		cooldown_label.text = ""
		cooldown_label.hide()
		cooldown_fill.value = 0.0
		cooldown_fill.hide()
		icon_shade.hide()
		return
	cost_label.text = "L%d/%d" % [int(skill.get("selected_rank", 1)), int(skill.get("max_rank", 1))]
	name_label.text = str(skill.get("display_name", skill_id))
	icon_texture.texture = IconRegistry.skill_icon(skill_id)
	icon_texture.tooltip_text = name_label.text
	tooltip_text = _tooltip(skill) + ("\n練習fixture: 全skillを使用できます。" if _practice_access and not bool(skill.get("learned", false)) else "")
	_apply_slot_style()


func apply_status(status: Dictionary, current_mp: int) -> void:
	if not visible or presentation.is_empty():
		return
	var cooldowns: Dictionary = status.get("cooldowns", {})
	var skill_cooldown := maxi(0, int(cooldowns.get(skill_id, 0)))
	var gcd_remaining := maxi(0, int(status.get("gcd_remaining_ticks", 0)))
	var remaining := maxi(skill_cooldown, gcd_remaining)
	var maximum := maxi(1, maxi(int(presentation.get("cooldown_ticks", 0)), int(presentation.get("gcd_ticks", 0))))
	cooldown_fill.visible = remaining > 0
	cooldown_fill.value = clampf(100.0 * float(remaining) / float(maximum), 0.0, 100.0)
	var recovery_remaining := maxi(0, int(status.get("recovery_remaining_ticks", 0)))
	var cast: Dictionary = status.get("cast", {})
	var cast_skill_id := str(cast.get("skill_id", ""))
	var mana_cost := int(presentation.get("mana_cost", 0))
	var mana_short := current_mp < mana_cost
	hint_label.text = "MP不足" if mana_short else ""
	hint_label.visible = mana_short
	if not cast.is_empty():
		cooldown_label.text = "詠唱中" if cast_skill_id == skill_id else "詠唱待ち"
		cooldown_label.show()
	elif recovery_remaining > 0:
		cooldown_label.text = "回復 %.1f" % (float(recovery_remaining) / 20.0)
		cooldown_label.show()
	elif skill_cooldown > 0:
		cooldown_label.text = "CD %.1f" % (float(skill_cooldown) / 20.0)
		cooldown_label.show()
	elif gcd_remaining > 0:
		cooldown_label.text = "共通 %.1f" % (float(gcd_remaining) / 20.0)
		cooldown_label.show()
	else:
		cooldown_label.text = ""
		cooldown_label.hide()
	icon_shade.visible = remaining > 0 or recovery_remaining > 0 or not cast.is_empty() or mana_short
	icon_texture.modulate = Color(0.5, 0.54, 0.58, 1.0) if icon_shade.visible else Color.WHITE


func _on_pressed() -> void:
	if not skill_id.is_empty():
		skill_requested.emit(skill_id)


func _gui_input(event: InputEvent) -> void:
	if not event is InputEventMouseButton or not event.pressed or event.button_index != MOUSE_BUTTON_RIGHT:
		return
	var learned_rank := int(presentation.get("learned_rank", 0))
	if learned_rank < 2:
		return
	var selected_rank := int(presentation.get("selected_rank", 1))
	var next_rank := selected_rank % learned_rank + 1
	skill_rank_selection_requested.emit(skill_id, next_rank)
	accept_event()


func _tooltip(skill: Dictionary) -> String:
	var target_name := "自分" if skill.get("target_rule") == "self_only" else ("戦闘不能の味方" if skill.get("target_rule") == "friendly_knocked_out" else ("敵" if skill.get("target_rule") == "hostile" else "味方"))
	var lines := PackedStringArray([
		str(skill.get("display_name", skill.get("id", ""))),
		str(skill.get("description", "")),
		"習得ランク: %d / %d　使用ランク: %d（右クリックで変更）" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1)), int(skill.get("selected_rank", 1))],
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
	normal.bg_color = Color(0.07, 0.1, 0.14, 0.88)
	normal.border_color = Color(0.48, 0.62, 0.68, 0.82)
	normal.set_border_width_all(1)
	normal.set_corner_radius_all(5)
	normal.content_margin_left = 2.0
	normal.content_margin_right = 2.0
	normal.content_margin_top = 2.0
	normal.content_margin_bottom = 2.0
	var hover := normal.duplicate() as StyleBoxFlat
	hover.bg_color = Color(0.15, 0.26, 0.31, 0.98)
	add_theme_stylebox_override("normal", normal)
	add_theme_stylebox_override("hover", hover)
	add_theme_stylebox_override("pressed", hover)
