extends Button

signal entity_selected(entity_id: int)

var entity_id := -1

@onready var name_role_label: Label = $Content/IdentityRow/NameRole
@onready var life_state_label: Label = $Content/IdentityRow/LifeState
@onready var health_bar: ProgressBar = $Content/HealthRow/HealthBar
@onready var health_text: Label = $Content/HealthRow/HealthText
@onready var mana_row: HBoxContainer = $Content/ManaRow
@onready var mana_bar: ProgressBar = $Content/ManaRow/ManaBar
@onready var mana_text: Label = $Content/ManaRow/ManaText
@onready var status_label: Label = $Content/IdentityRow/Status


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	pressed.connect(_on_pressed)
	health_bar.show_percentage = false
	mana_bar.show_percentage = false


func apply_entity(entity: Dictionary, selected: bool) -> void:
	entity_id = int(entity.get("id", -1))
	set_meta("entity_id", entity_id)
	var role := str(entity.get("role", "entity"))
	name_role_label.text = "%s  %s" % [str(entity.get("name", _role_name(role))), _role_detail(role)]
	var alive := bool(entity.get("alive", true))
	life_state_label.text = "生存" if alive else "KO"
	life_state_label.add_theme_color_override("font_color", Color("#a8e8c2") if alive else Color("#ffb5a8"))
	status_label.text = "状態あり" if entity.get("status_present", false) else "状態なし"
	_apply_health(entity)
	_apply_mana(entity)
	_apply_selection_style(selected)


func _apply_health(entity: Dictionary) -> void:
	var mode := str(entity.get("health_mode", ""))
	var maximum_hp := int(entity.get("maximum_hp", 0))
	var current_hp := int(entity.get("current_hp", 0))
	match mode:
		"exact":
			health_bar.visible = maximum_hp > 0
			health_bar.value = 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
			health_text.text = "%d / %d" % [current_hp, maximum_hp]
		"percentage":
			health_bar.visible = true
			health_bar.value = int(entity.get("rounded_percent", 0))
			health_text.text = "生命感知"
		_:
			health_bar.value = 0.0
			health_bar.visible = false
			health_text.text = _condition_name(str(entity.get("condition", "unknown")))


func _apply_mana(entity: Dictionary) -> void:
	var has_observed_mana := entity.has("current_mp") and entity.has("maximum_mp")
	mana_row.visible = has_observed_mana
	if not has_observed_mana:
		mana_bar.value = 0.0
		mana_text.text = ""
		return
	var current_mp := int(entity["current_mp"])
	var maximum_mp := int(entity["maximum_mp"])
	mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
	mana_text.text = "%d / %d MP" % [current_mp, maximum_mp]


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
		"enemy", "training_enemy": return "訓練敵"
		_: return role


func _role_detail(role: String) -> String:
	match role:
		"player": return "ヒーラー"
		"tank": return "タンク"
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
