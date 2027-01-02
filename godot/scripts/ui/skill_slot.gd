extends Button

signal skill_requested(skill_id: String)
signal skill_rank_use_requested(skill_id: String, rank: int)
signal skill_rank_selection_requested(skill_id: String, rank: int)

const IconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")

var skill_id := ""
var slot_key := ""
var request_rank := 0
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


func configure(skill: Dictionary, key: String, explicit_rank: int = 0) -> void:
	skill_id = str(skill.get("id", ""))
	slot_key = key
	request_rank = explicit_rank
	key_label.text = key
	sync_access(skill)


func sync_access(skill: Dictionary) -> void:
	presentation = skill.duplicate(true)
	_practice_access = bool(skill.get("practice_fixture", false))
	var effective_rank := request_rank if request_rank > 0 else int(skill.get("selected_rank", 1))
	var rank_parameters := _rank_parameters(skill, effective_rank)
	var rank_state := str(rank_parameters.get("execution_state", "implemented"))
	var passive := str(skill.get("activation_kind", "active")) == "passive"
	locked = int(skill.get("learned_rank", 0)) < effective_rank
	disabled = rank_state == "not_implemented" or passive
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
	cost_label.text = "常時" if passive else "L%d/%d" % [effective_rank, int(skill.get("max_rank", 1))]
	name_label.text = str(rank_parameters.get("display_name", skill.get("display_name", skill_id)))
	icon_texture.texture = IconRegistry.skill_icon(skill_id, effective_rank)
	icon_texture.tooltip_text = name_label.text
	tooltip_text = _tooltip(skill, effective_rank) + ("\n練習fixture: 全skillを使用できます。" if _practice_access and not bool(skill.get("learned", false)) else "")
	if disabled:
		hint_label.text = "常時効果" if passive else "効果未実装"
		hint_label.show()
	_apply_slot_style()


func apply_status(status: Dictionary, current_mp: int, current_hp: int) -> void:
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
	var effective_rank := request_rank if request_rank > 0 else int(presentation.get("selected_rank", 1))
	var rank_parameters := _rank_parameters(presentation, effective_rank)
	var rank_state := str(rank_parameters.get("execution_state", "implemented"))
	if rank_state == "not_implemented":
		hint_label.text = "効果未実装"
		hint_label.show()
		cooldown_label.text = "使用不可"
		cooldown_label.show()
		icon_shade.show()
		icon_texture.modulate = Color(0.5, 0.54, 0.58, 1.0)
		return
	var mana_cost := int(rank_parameters.get("mana_cost", 0))
	var hp_cost := int(rank_parameters.get("hp_cost", 0))
	var mana_short := current_mp < mana_cost
	var health_short := hp_cost > 0 and current_hp <= hp_cost
	hint_label.text = "HP不足" if health_short else ("MP不足" if mana_short else "")
	hint_label.visible = health_short or mana_short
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
	icon_shade.visible = remaining > 0 or recovery_remaining > 0 or not cast.is_empty() or mana_short or health_short
	icon_texture.modulate = Color(0.5, 0.54, 0.58, 1.0) if icon_shade.visible else Color.WHITE


func _on_pressed() -> void:
	if not skill_id.is_empty() and str(presentation.get("activation_kind", "active")) != "passive":
		if request_rank > 0:
			skill_rank_use_requested.emit(skill_id, request_rank)
		else:
			skill_requested.emit(skill_id)


func _gui_input(event: InputEvent) -> void:
	if not event is InputEventMouseButton or not event.pressed or event.button_index != MOUSE_BUTTON_RIGHT:
		return
	var learned_rank := int(presentation.get("learned_rank", 0))
	if request_rank > 0 or learned_rank < 2 or str(presentation.get("activation_kind", "active")) == "passive":
		return
	var selected_rank := int(presentation.get("selected_rank", 1))
	var next_rank := selected_rank % learned_rank + 1
	skill_rank_selection_requested.emit(skill_id, next_rank)
	accept_event()


func _tooltip(skill: Dictionary, effective_rank: int) -> String:
	if str(skill.get("activation_kind", "active")) == "passive":
		var passive_lines := PackedStringArray([
			str(skill.get("display_name", skill.get("id", ""))),
			str(skill.get("description", "")),
			"常時効果・CombatRequestからの発動不可",
			"習得rank: %d / %d" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1))],
			"選択rank: %d（効果量に不使用）" % int(skill.get("selected_rank", 1)),
		])
		if skill_id == "mg_srecovery":
			passive_lines.append("自然SP回復ごとに %d + %d×最大MP/500 を加算（8秒ごと）" % [3 * effective_rank, effective_rank])
		elif skill_id == "pr_macemastery":
			passive_lines.append("メイス / 両手メイス装備中: 通常攻撃weapon ATK +%d" % (3 * effective_rank))
		return "\n".join(passive_lines)
	var target_name := "自分" if skill.get("target_rule") == "self_only" else ("戦闘不能の味方" if skill.get("target_rule") == "friendly_knocked_out" else ("味方 / 不死の敵" if skill.get("target_rule") == "friendly_or_undead_hostile" else ("味方 / 悪魔・不死の敵" if skill.get("target_rule") == "friendly_or_demon_or_undead_hostile" else ("敵" if skill.get("target_rule") == "hostile" else "味方"))))
	var party_area := str(skill.get("effect_scope", "single_target")) == "party_area"
	if party_area:
		target_name = "現在のparty roster全員"
	if skill.get("target_rule") == "ground_position":
		target_name = "地面（range %sm / 3×3m）" % int(skill.get("range_m", 0))
	var rank_parameters := _rank_parameters(skill, effective_rank)
	var rank_display_name := str(rank_parameters.get("display_name", skill.get("display_name", skill.get("id", ""))))
	if str(rank_parameters.get("execution_state", "implemented")) == "not_implemented":
		return "\n".join(PackedStringArray([
			rank_display_name,
			str(skill.get("description", "")),
			"習得ランク: %d / %d　要求ランク: %d" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1)), effective_rank],
			"効果は後続段階で実装します。現時点では使用できません。",
		]))
	var cast_label := "詠唱: %s" % _seconds(int(rank_parameters.get("cast_ticks", skill.get("cast_ticks", 0))))
	if bool(skill.get("dex_cast_reduction", false)):
		cast_label = "基準詠唱: %s（DEX短縮）" % _seconds(int(rank_parameters.get("cast_ticks", skill.get("cast_ticks", 0))))
	var lines := PackedStringArray([
		rank_display_name,
		str(skill.get("description", "")),
		"習得ランク: %d / %d　使用ランク: %d（右クリックで変更）" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1)), int(skill.get("selected_rank", 1))],
		"対象: %s" % target_name,
		("SP: %d" % int(rank_parameters.get("mana_cost", skill.get("mana_cost", 0)))) if skill_id in ["al_heal", "al_incagi", "al_decagi", "al_holylight", "al_ruwach", "al_teleport"] else ("MP: %d" % int(rank_parameters.get("mana_cost", skill.get("mana_cost", 0)))),
		cast_label,
		"再使用: %s" % _seconds(int(rank_parameters.get("cooldown_ticks", skill.get("cooldown_ticks", 0)))),
		"共通CD: %s" % _seconds(int(rank_parameters.get("gcd_ticks", skill.get("gcd_ticks", 0)))),
		"回復: %s" % _seconds(int(rank_parameters.get("recovery_ticks", skill.get("recovery_ticks", 0)))),
		("対象範囲: 現在のparty roster全員" if party_area else "射程: %dm" % int(rank_parameters.get("range_m", skill.get("range_m", 0)))),
		"視線: %s" % ("必要" if skill.get("requires_line_of_sight", false) else "不要"),
	])
	if int(rank_parameters.get("hp_cost", 0)) > 0:
		lines.append("HP: %d" % int(rank_parameters.get("hp_cost", 0)))
	if skill_id == "al_blessing":
		lines.append("STR/INT/DEX: +%d" % effective_rank)
		lines.append("効果時間: %s" % _seconds(int(rank_parameters.get("effect_duration_ticks", 0))))
	if skill_id == "pr_impositio":
		lines.append("武器ATK / 魔法ATK: +%d" % (5 * effective_rank))
		lines.append("効果時間: %s" % _seconds(int(rank_parameters.get("effect_duration_ticks", 0))))
	if skill_id == "pr_magnificat":
		lines.append("自然SP回復: +100%（現在のparty roster全員）")
		lines.append("効果時間: %s" % _seconds(int(rank_parameters.get("effect_duration_ticks", 0))))
	if skill_id == "pr_gloria":
		lines.append("LUK: +30（現在のparty roster全員）")
		lines.append("効果時間: %s" % _seconds(int(rank_parameters.get("effect_duration_ticks", 0))))
	if skill.get("damage_element") == "holy":
		lines.append("属性: 聖")
		lines.append("効果倍率: %.0f%%" % (float(rank_parameters.get("effect_power_basis_points", 0)) / 100.0))
	if skill_id == "al_ruwach":
		lines.append("効果時間: %s" % _seconds(int(rank_parameters.get("effect_duration_ticks", 0))))
	if str(rank_parameters.get("execution_state", "implemented")) == "legacy_compatible":
		lines.append("既存効果互換。RO準拠のrank effectは後続段階で実装します。")
	return "\n".join(lines)


func _rank_parameters(skill: Dictionary, rank: int) -> Dictionary:
	var values: Variant = skill.get("rank_parameters", [])
	if values is Array and rank > 0 and rank <= values.size() and values[rank - 1] is Dictionary:
		return values[rank - 1]
	return {}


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
