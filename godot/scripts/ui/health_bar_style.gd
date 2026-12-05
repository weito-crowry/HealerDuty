extends RefCounted

const HEALTH_GOOD := Color("#48d58e")
const HEALTH_LOW := Color("#f0646b")
const MANA_FILL := Color("#4f9fee")


static func apply_health(bar: ProgressBar, percent: float, threshold: int) -> void:
	var fill := StyleBoxFlat.new()
	fill.bg_color = HEALTH_LOW if percent < float(threshold) else HEALTH_GOOD
	fill.set_corner_radius_all(3)
	var background := _bar_background()
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", background)


static func apply_mana(bar: ProgressBar) -> void:
	var fill := StyleBoxFlat.new()
	fill.bg_color = MANA_FILL
	fill.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", _bar_background())


static func _bar_background() -> StyleBoxFlat:
	var background := StyleBoxFlat.new()
	background.bg_color = Color("#0a1119")
	background.border_color = Color("#05080c")
	background.set_border_width_all(1)
	background.set_corner_radius_all(3)
	return background
