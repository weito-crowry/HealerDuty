extends Button

signal entity_selected(entity_id: int)

const ROLE_LABELS := {
	"player": "ヒーラー",
	"tank": "タンク",
	"melee_dps": "近接",
	"magic_dps": "魔法",
	"training_enemy": "敵",
}

var entity_id := -1

@onready var name_role_label: Label = $Content/IdentityRow/NameRole
@onready var life_state_label: Label = $Content/IdentityRow/LifeState
@onready var level_label: Label = $Content/SupportRow/Level
@onready var status_icons: HBoxContainer = $Content/SupportRow/StatusIcons
@onready var threat_rank_label: Label = $Content/SupportRow/ThreatMark


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	pressed.connect(_on_pressed)


func apply_entity(entity: Dictionary, selected: bool, status_tier: String = "none") -> void:
	entity_id = int(entity.get("id", -1))
	set_meta("entity_id", entity_id)
	var role := str(entity.get("role", "entity"))
	name_role_label.text = "%s  %s" % [str(entity.get("name", _role_name(role))), _role_detail(role)]
	if entity.has("base_level") and entity.has("job_level"):
		level_label.text = "Lv%d/%d" % [int(entity["base_level"]), int(entity["job_level"])]
		level_label.tooltip_text = "Base Lv%d / Job Lv%d" % [int(entity["base_level"]), int(entity["job_level"])]
		level_label.show()
	else:
		level_label.text = ""
		level_label.tooltip_text = ""
		level_label.hide()
	var alive := bool(entity.get("alive", true))
	life_state_label.text = "生存" if alive else "KO"
	life_state_label.add_theme_color_override("font_color", Color("#a8e8c2") if alive else Color("#ffb5a8"))
	status_icons.call("apply_projection", entity, status_tier, 16, true)
	_apply_threat_rank(entity)
	_apply_selection_style(selected)


func _apply_threat_rank(entity: Dictionary) -> void:
	var rank: Dictionary = entity.get("threat_rank", {})
	threat_rank_label.visible = not rank.is_empty()
	threat_rank_label.text = "敵意" if not rank.is_empty() else ""
	threat_rank_label.tooltip_text = ""
	if rank.is_empty():
		return
	threat_rank_label.tooltip_text = "敵意順位 %d" % int(rank.get("rank", 0))
	if rank.has("threat"):
		threat_rank_label.tooltip_text += " / 脅威 %d" % int(rank["threat"])


func _apply_selection_style(selected: bool) -> void:
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.12, 0.2, 0.24, 0.8) if selected else Color(0.08, 0.11, 0.14, 0.58)
	style.border_color = Color("#8de5d2") if selected else Color(0.54, 0.63, 0.68, 0.42)
	style.set_border_width_all(2 if selected else 1)
	style.set_corner_radius_all(5)
	style.content_margin_left = 7.0
	style.content_margin_right = 7.0
	style.content_margin_top = 3.0
	style.content_margin_bottom = 3.0
	add_theme_stylebox_override("normal", style)
	add_theme_stylebox_override("hover", style)
	add_theme_stylebox_override("pressed", style)


func _on_pressed() -> void:
	if entity_id >= 0:
		entity_selected.emit(entity_id)


func _role_name(role: String) -> String:
	match role:
		"player": return "自分"
		"tank": return "Tank"
		"melee", "melee_dps": return "Melee"
		"mage", "magic_dps": return "Mage"
		"enemy", "training_enemy": return "敵"
		_: return role


func _role_detail(role: String) -> String:
	return str(ROLE_LABELS.get(role, ""))
