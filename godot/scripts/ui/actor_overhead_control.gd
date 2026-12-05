extends PanelContainer

const HealthBarStyle = preload("res://scripts/ui/health_bar_style.gd")

@onready var name_label: Label = $Content/IdentityRow/Name
@onready var life_state: Label = $Content/IdentityRow/LifeState
@onready var health_bar: ProgressBar = $Content/HealthRow/HealthBar
@onready var health_text: Label = $Content/HealthRow/HealthText
@onready var mana_row: HBoxContainer = $Content/ManaRow
@onready var mana_bar: ProgressBar = $Content/ManaRow/ManaBar
@onready var mana_text: Label = $Content/ManaRow/ManaText

var entity_id := -1
var selected_enemy := false


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_set_mouse_ignore(self)
	health_bar.show_percentage = false
	mana_bar.show_percentage = false
	var panel := StyleBoxFlat.new()
	panel.bg_color = Color(0.015, 0.025, 0.04, 0.94)
	panel.border_color = Color("#05070a")
	panel.set_border_width_all(2)
	panel.set_corner_radius_all(5)
	panel.content_margin_left = 6.0
	panel.content_margin_right = 6.0
	panel.content_margin_top = 3.0
	panel.content_margin_bottom = 3.0
	add_theme_stylebox_override("panel", panel)


func apply_projection(entity: Dictionary, hp_warning_threshold: int, is_selected_enemy: bool) -> void:
	entity_id = int(entity.get("id", -1))
	selected_enemy = is_selected_enemy
	var role := str(entity.get("role", "entity"))
	name_label.text = str(entity.get("name", _role_name(role)))
	var alive := bool(entity.get("alive", true))
	life_state.text = "生存" if alive else "KO"
	life_state.add_theme_color_override("font_color", Color("#a8e8c2") if alive else Color("#ffb5a8"))
	_apply_health(entity, hp_warning_threshold, alive)
	_apply_mana(entity, alive and not selected_enemy)


func clear_projection() -> void:
	entity_id = -1
	name_label.text = ""
	life_state.text = ""
	health_bar.value = 0.0
	health_bar.hide()
	health_text.text = ""
	health_text.tooltip_text = ""
	mana_row.hide()
	mana_bar.value = 0.0
	mana_text.text = ""
	mana_text.tooltip_text = ""


func _apply_health(entity: Dictionary, threshold: int, alive: bool) -> void:
	if not alive:
		health_bar.value = 0.0
		health_bar.hide()
		health_text.text = ""
		health_text.tooltip_text = ""
		return
	var mode := str(entity.get("health_mode", "qualitative"))
	match mode:
		"percentage":
			var percent := clampf(float(entity.get("rounded_percent", 0)), 0.0, 100.0)
			health_bar.value = percent
			health_bar.show()
			health_text.text = "生命感知"
			health_text.tooltip_text = "許可された丸め割合のHP barです。"
			HealthBarStyle.apply_health(health_bar, percent, threshold)
		"exact":
			var current_hp := int(entity.get("current_hp", 0))
			var maximum_hp := int(entity.get("maximum_hp", 0))
			var percent := 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
			health_bar.value = clampf(percent, 0.0, 100.0)
			health_bar.visible = maximum_hp > 0
			health_text.text = "%d/%d" % [current_hp, maximum_hp] if maximum_hp > 0 else ""
			health_text.tooltip_text = "許可された精密HP情報" if maximum_hp > 0 else ""
			HealthBarStyle.apply_health(health_bar, percent, threshold)
		_:
			health_bar.value = 0.0
			health_bar.hide()
			health_text.text = _condition_name(str(entity.get("condition", "unknown")))
			health_text.tooltip_text = "許可された定性的HP状態"


func _apply_mana(entity: Dictionary, allowed: bool) -> void:
	if not allowed:
		mana_row.hide()
		mana_bar.value = 0.0
		mana_text.text = ""
		mana_text.tooltip_text = ""
		return
	if entity.has("current_mp") and entity.has("maximum_mp"):
		var current_mp := int(entity["current_mp"])
		var maximum_mp := int(entity["maximum_mp"])
		mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
		mana_row.show()
		mana_text.text = "%d/%d" % [current_mp, maximum_mp]
		mana_text.tooltip_text = "許可された精密MP情報"
		HealthBarStyle.apply_mana(mana_bar)
		return
	if entity.has("mana_percentage"):
		mana_bar.value = clampf(float(entity["mana_percentage"]), 0.0, 100.0)
		mana_row.show()
		mana_text.text = "魔力感知"
		mana_text.tooltip_text = "許可された割合MP barです。"
		HealthBarStyle.apply_mana(mana_bar)
		return
	mana_row.hide()
	mana_bar.value = 0.0
	mana_text.text = ""
	mana_text.tooltip_text = ""


func _condition_name(condition: String) -> String:
	match condition:
		"healthy": return "健康"
		"wounded": return "負傷"
		"critical": return "危険"
		_: return "状態不明"


func _role_name(role: String) -> String:
	match role:
		"player": return "ヒーラー"
		"tank": return "タンク"
		"melee_dps": return "近接"
		"magic_dps": return "魔法"
		_: return role


func _set_mouse_ignore(node: Node) -> void:
	if node is Control:
		(node as Control).mouse_filter = Control.MOUSE_FILTER_IGNORE
		(node as Control).focus_mode = Control.FOCUS_NONE
	for child in node.get_children():
		_set_mouse_ignore(child)
