extends PanelContainer

const HealthBarStyle = preload("res://scripts/ui/health_bar_style.gd")

@onready var health_bar: ProgressBar = $Content/HealthBar
@onready var mana_bar: ProgressBar = $Content/ManaBar

var entity_id := -1
var selected_enemy := false
var transparent_background := true
var _health_mode := ""


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_set_mouse_ignore(self)
	health_bar.show_percentage = false
	mana_bar.show_percentage = false
	var panel := StyleBoxFlat.new()
	panel.bg_color = Color(0.0, 0.0, 0.0, 0.0)
	panel.border_color = Color(0.0, 0.0, 0.0, 0.0)
	panel.set_border_width_all(0)
	panel.content_margin_left = 0.0
	panel.content_margin_right = 0.0
	panel.content_margin_top = 0.0
	panel.content_margin_bottom = 0.0
	add_theme_stylebox_override("panel", panel)


func apply_projection(entity: Dictionary, hp_warning_threshold: int, is_selected_enemy: bool) -> void:
	entity_id = int(entity.get("id", -1))
	selected_enemy = is_selected_enemy
	var alive := bool(entity.get("alive", true))
	_apply_health(entity, hp_warning_threshold, alive)
	_apply_mana(entity, alive and not selected_enemy)


func clear_projection() -> void:
	entity_id = -1
	selected_enemy = false
	_health_mode = ""
	health_bar.value = 0.0
	health_bar.hide()
	health_bar.tooltip_text = ""
	mana_bar.value = 0.0
	mana_bar.hide()
	mana_bar.tooltip_text = ""


func _apply_health(entity: Dictionary, threshold: int, alive: bool) -> void:
	_health_mode = str(entity.get("health_mode", "qualitative"))
	if not alive:
		health_bar.value = 0.0
		health_bar.show()
		health_bar.tooltip_text = ""
		_apply_bar_style(health_bar, Color("#78818a"))
		return
	match _health_mode:
		"percentage":
			var percent := clampf(float(entity.get("rounded_percent", 0)), 0.0, 100.0)
			health_bar.value = percent
			health_bar.show()
			health_bar.tooltip_text = ""
			HealthBarStyle.apply_health(health_bar, percent, threshold)
		"exact":
			var current_hp := int(entity.get("current_hp", 0))
			var maximum_hp := int(entity.get("maximum_hp", 0))
			var percent := 100.0 * float(current_hp) / float(maximum_hp) if maximum_hp > 0 else 0.0
			health_bar.value = clampf(percent, 0.0, 100.0)
			health_bar.visible = maximum_hp > 0
			health_bar.tooltip_text = ""
			HealthBarStyle.apply_health(health_bar, percent, threshold)
		_:
			var condition := str(entity.get("condition", "unknown"))
			if condition not in ["healthy", "wounded", "critical"]:
				health_bar.value = 0.0
				health_bar.hide()
				health_bar.tooltip_text = ""
				return
			health_bar.value = 100.0
			health_bar.show()
			health_bar.tooltip_text = ""
			var fill_color := Color("#48d58e") if condition == "healthy" else (Color("#e5b955") if condition == "wounded" else Color("#f0646b"))
			_apply_bar_style(health_bar, fill_color)


func _apply_mana(entity: Dictionary, allowed: bool) -> void:
	if not allowed:
		mana_bar.hide()
		mana_bar.value = 0.0
		mana_bar.tooltip_text = ""
		return
	if entity.has("current_mp") and entity.has("maximum_mp"):
		var current_mp := int(entity["current_mp"])
		var maximum_mp := int(entity["maximum_mp"])
		mana_bar.value = 100.0 * float(current_mp) / float(maximum_mp) if maximum_mp > 0 else 0.0
		mana_bar.visible = maximum_mp > 0
		mana_bar.tooltip_text = ""
		HealthBarStyle.apply_mana(mana_bar)
		return
	if entity.has("mana_percentage"):
		mana_bar.value = clampf(float(entity["mana_percentage"]), 0.0, 100.0)
		mana_bar.show()
		mana_bar.tooltip_text = ""
		HealthBarStyle.apply_mana(mana_bar)
		return
	mana_bar.hide()
	mana_bar.value = 0.0
	mana_bar.tooltip_text = ""


func _apply_bar_style(bar: ProgressBar, fill_color: Color) -> void:
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_color
	fill.set_border_width_all(0)
	fill.set_corner_radius_all(2)
	var background := StyleBoxFlat.new()
	background.bg_color = Color("#0a1119")
	background.border_color = Color("#05080c")
	background.set_border_width_all(1)
	background.set_corner_radius_all(2)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", background)


func _set_mouse_ignore(node: Node) -> void:
	if node is Control:
		(node as Control).mouse_filter = Control.MOUSE_FILTER_IGNORE
		(node as Control).focus_mode = Control.FOCUS_NONE
	for child in node.get_children():
		_set_mouse_ignore(child)
