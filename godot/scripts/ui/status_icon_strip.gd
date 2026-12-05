extends HBoxContainer

const IconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")

var _icons: Array[TextureRect] = []


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_theme_constant_override("separation", 2)


func apply_projection(entity: Dictionary, tier: String, icon_size: int = 18, allow_tooltip: bool = true) -> void:
	var entries: Array[Dictionary] = IconRegistry.status_entries(entity, tier)
	while _icons.size() < entries.size():
		var icon := TextureRect.new()
		icon.name = "StatusIcon%d" % _icons.size()
		icon.custom_minimum_size = Vector2(icon_size, icon_size)
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
		icon.focus_mode = Control.FOCUS_NONE
		add_child(icon)
		_icons.append(icon)
	for index in _icons.size():
		var icon := _icons[index]
		if index >= entries.size():
			icon.texture = null
			icon.tooltip_text = ""
			icon.hide()
			continue
		var entry: Dictionary = entries[index]
		icon.texture = entry.get("texture") as Texture2D
		icon.tooltip_text = str(entry.get("tooltip", "")) if allow_tooltip else ""
		icon.custom_minimum_size = Vector2(icon_size, icon_size)
		icon.mouse_filter = Control.MOUSE_FILTER_PASS if allow_tooltip else Control.MOUSE_FILTER_IGNORE
		icon.show()
