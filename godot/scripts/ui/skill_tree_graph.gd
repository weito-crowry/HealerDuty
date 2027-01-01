extends Control

signal node_hovered(node: Dictionary)
signal node_unhovered(node_id: String)
signal node_pressed(node_id: String)
signal node_use_requested(skill_id: String, rank: int)

const IconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")
const BRANCH_WIDTH := 164.0
const CARD_WIDTH := 150.0
const CARD_HEIGHT := 84.0
const ROW_STEP := 102.0
const TOP := 78.0

var node_buttons_by_id: Dictionary = {}
var node_rects_by_id: Dictionary = {}
var branch_columns: Dictionary = {}
var prerequisite_edges: Array[Dictionary] = []
var _tree: Dictionary = {}
var _nodes_by_id: Dictionary = {}
var _skills_by_id: Dictionary = {}
var _depth_cache: Dictionary = {}
var _busy := false


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	focus_mode = Control.FOCUS_NONE


func configure(tree: Dictionary, skill_presentations: Dictionary) -> void:
	_tree = tree.duplicate(true)
	_skills_by_id = skill_presentations.duplicate(true)
	_busy = false
	for child in get_children():
		remove_child(child)
		child.queue_free()
	node_buttons_by_id.clear()
	node_rects_by_id.clear()
	branch_columns.clear()
	prerequisite_edges.clear()
	_depth_cache.clear()
	if tree.is_empty():
		custom_minimum_size = Vector2(620.0, 180.0)
		return
	var branches: Array = tree.get("branches", [])
	var nodes_by_id: Dictionary = {}
	for branch in branches:
		if branch is Dictionary:
			for node in branch.get("nodes", []):
				if node is Dictionary:
					nodes_by_id[str(node.get("id", ""))] = node
	_nodes_by_id = nodes_by_id.duplicate(true)
	for branch_index in branches.size():
		var branch: Dictionary = branches[branch_index]
		var branch_id := str(branch.get("id", ""))
		branch_columns[branch_id] = branch_index
		var title := Label.new()
		title.text = str(branch.get("display_name", branch_id))
		title.tooltip_text = str(branch.get("description", ""))
		title.position = Vector2(float(branch_index) * BRANCH_WIDTH + 5.0, 5.0)
		title.size = Vector2(CARD_WIDTH, 28.0)
		title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		title.add_theme_font_size_override("font_size", 13)
		title.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(title)
		var branch_nodes: Array = branch.get("nodes", []).duplicate()
		branch_nodes.sort_custom(func(first: Dictionary, second: Dictionary) -> bool:
			var first_depth := _node_depth(first, nodes_by_id)
			var second_depth := _node_depth(second, nodes_by_id)
			if first_depth != second_depth:
				return first_depth < second_depth
			return str(first.get("id", "")) < str(second.get("id", ""))
		)
		for row_index in branch_nodes.size():
			var node: Dictionary = branch_nodes[row_index].duplicate(true)
			node["branch_id"] = branch_id
			var node_id := str(node.get("id", ""))
			var node_position := Vector2(float(branch_index) * BRANCH_WIDTH + 7.0, TOP + float(row_index) * ROW_STEP)
			var button := _build_node_button(node)
			button.position = node_position
			button.size = Vector2(CARD_WIDTH, CARD_HEIGHT)
			add_child(button)
			node_buttons_by_id[node_id] = button
			node_rects_by_id[node_id] = Rect2(node_position, Vector2(CARD_WIDTH, CARD_HEIGHT))
			branch_columns["__row_%s" % node_id] = row_index
	for node in nodes_by_id.values():
		for prerequisite in node.get("prerequisites", []):
			if nodes_by_id.has(str(prerequisite)):
				prerequisite_edges.append({
					"from": str(prerequisite),
					"to": str(node.get("id", "")),
					"learned": bool(nodes_by_id[str(prerequisite)].get("learned", false)) and bool(node.get("learned", false)),
					"available": bool(node.get("available", false)),
				})
	var max_rows := 1
	for branch in branches:
		if branch is Dictionary:
			max_rows = maxi(max_rows, (branch.get("nodes", []) as Array).size())
	custom_minimum_size = Vector2(BRANCH_WIDTH * branches.size(), TOP + float(max_rows) * ROW_STEP + 12.0)
	size = custom_minimum_size
	queue_redraw()


func set_busy(busy: bool) -> void:
	_busy = busy
	for node_id in node_buttons_by_id:
		var button := node_buttons_by_id[node_id] as Button
		button.disabled = busy


func can_learn(node_id: String) -> bool:
	var button := node_buttons_by_id.get(node_id) as Button
	return is_instance_valid(button) and bool(button.get_meta("available", false)) and not _busy


func can_use(node_id: String) -> bool:
	var button := node_buttons_by_id.get(node_id) as Button
	if not is_instance_valid(button) or not bool(button.get_meta("learned", false)) or _busy:
		return false
	var node: Dictionary = button.get_meta("node_data", {})
	return str(node.get("grant_kind", "")) == "skill" and str(node.get("execution_state", "implemented")) != "not_implemented"


func _build_node_button(node: Dictionary) -> Button:
	var node_id := str(node.get("id", ""))
	var grant_kind := str(node.get("grant_kind", ""))
	var grant_id := str(node.get("grant_id", ""))
	var is_practice := bool(_tree.get("practice_fixture", false))
	var learned := bool(node.get("learned", false))
	var available := bool(node.get("available", false)) and not is_practice
	var button := Button.new()
	button.name = "SkillNode_%s" % node_id
	button.set_meta("skill_node_id", node_id)
	button.set_meta("available", available)
	button.set_meta("learned", learned)
	button.set_meta("node_data", node.duplicate(true))
	button.flat = false
	button.focus_mode = Control.FOCUS_NONE
	var usable := learned and grant_kind == "skill" and str(node.get("execution_state", "implemented")) != "not_implemented"
	button.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if available or usable else Control.CURSOR_ARROW
	button.text = ""
	button.tooltip_text = _tooltip(node)
	var icon := TextureRect.new()
	icon.name = "NodeIcon"
	icon.position = Vector2(7.0, 25.0)
	icon.size = Vector2(34.0, 34.0)
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	icon.texture = IconRegistry.skill_icon(grant_id) if grant_kind == "skill" else IconRegistry.perception_icon(grant_id, str(node.get("tier", "basic")))
	icon.modulate = Color.WHITE if learned or available else Color(0.48, 0.52, 0.56, 0.72)
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(icon)
	var title := Label.new()
	title.name = "NodeTitle"
	title.position = Vector2(45.0, 7.0)
	title.size = Vector2(CARD_WIDTH - 51.0, 36.0)
	title.text = str(node.get("display_name", node_id))
	title.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	title.clip_text = false
	title.add_theme_font_size_override("font_size", 11)
	title.add_theme_color_override("font_color", Color(0.54, 0.59, 0.63, 1.0) if not learned and not available else Color(0.93, 0.96, 0.93, 1.0))
	title.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(title)
	var meta := Label.new()
	meta.name = "NodeCost"
	meta.position = Vector2(45.0, 51.0)
	meta.size = Vector2(CARD_WIDTH - 51.0, 22.0)
	meta.text = "%dpt / Job Lv.%d%s" % [int(node.get("cost", 0)), int(node.get("required_job_level", 1)), "　✓" if learned else ("　◆" if available else "")]
	meta.add_theme_font_size_override("font_size", 10)
	meta.add_theme_color_override("font_color", Color("#a9efc7") if learned else (Color("#ffd884") if available else Color("#899096")))
	meta.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(meta)
	button.add_theme_stylebox_override("normal", _card_style(learned, available, false))
	button.add_theme_stylebox_override("hover", _card_style(learned, available, true))
	button.add_theme_stylebox_override("pressed", _card_style(learned, available, true))
	button.add_theme_stylebox_override("disabled", _card_style(learned, available, false))
	button.mouse_entered.connect(func(): node_hovered.emit(node.duplicate(true)))
	button.mouse_exited.connect(func(): node_unhovered.emit(node_id))
	button.pressed.connect(_on_node_pressed.bind(node_id, button))
	return button


func _on_node_pressed(node_id: String, pressed_button: Button) -> void:
	if node_buttons_by_id.get(node_id) != pressed_button:
		return
	if can_use(node_id):
		var node: Dictionary = pressed_button.get_meta("node_data", {})
		node_use_requested.emit(str(node.get("grant_id", "")), int(node.get("grant_rank", 0)))
	elif can_learn(node_id):
		node_pressed.emit(node_id)


func _tooltip(node: Dictionary) -> String:
	var lines := PackedStringArray([
		str(node.get("display_name", node.get("id", ""))),
		str(node.get("description", "")),
		"必要pt %d / Job Lv.%d" % [int(node.get("cost", 0)), int(node.get("required_job_level", 1))],
	])
	var prerequisites: Array = node.get("prerequisites", [])
	var prerequisite_names := PackedStringArray()
	for prerequisite in prerequisites:
		var prerequisite_node: Dictionary = _nodes_by_id.get(str(prerequisite), {})
		prerequisite_names.append(str(prerequisite_node.get("display_name", prerequisite)))
	lines.append("前提: " + ("、".join(prerequisite_names) if not prerequisite_names.is_empty() else "なし"))
	if bool(node.get("learned", false)):
		if str(node.get("grant_kind", "")) == "skill":
			if str(node.get("execution_state", "implemented")) == "not_implemented":
				lines.append("習得済み。効果は未実装のため使用できません。")
			else:
				lines.append("習得済み。クリックでLv.%dを使用" % int(node.get("grant_rank", 1)))
		else:
			lines.append("習得済み")
	elif bool(_tree.get("practice_fixture", false)):
		lines.append("練習fixtureでは全skillが利用可能です。習得は行いません。")
	elif bool(node.get("available", false)):
		lines.append("クリックで習得")
	else:
		var reasons := PackedStringArray()
		if str(node.get("acquisition", "skill_points")) == "quest":
			reasons.append("クエスト取得技能（取得経路は未実装）")
		if not bool(node.get("prerequisites_met", true)):
			reasons.append("前提未習得")
		if not bool(node.get("level_met", true)):
			reasons.append("Job Lv.不足")
		if not bool(node.get("points_met", true)):
			reasons.append("スキルpoint不足")
		if not bool(_tree.get("allocation_available", true)):
			reasons.append("戦闘終了後に取得可能")
		lines.append("取得不可: " + ("、".join(reasons) if not reasons.is_empty() else "現在は取得できません"))
	if str(node.get("execution_state", "implemented")) == "not_implemented" and int(node.get("cost", 0)) > 0:
		lines.append("注意: 効果未実装です。取得するとポイントを消費し、現状は払い戻し機能がありません。")
	var grant_kind := str(node.get("grant_kind", ""))
	var grant_id := str(node.get("grant_id", ""))
	if grant_kind == "skill" and _skills_by_id.has(grant_id):
		var skill: Dictionary = _skills_by_id[grant_id]
		var grant_rank := int(node.get("grant_rank", 1))
		var rank_parameters: Dictionary = {}
		var rank_values: Variant = skill.get("rank_parameters", [])
		if rank_values is Array and grant_rank > 0 and grant_rank <= rank_values.size() and rank_values[grant_rank - 1] is Dictionary:
			rank_parameters = rank_values[grant_rank - 1]
		var mana_cost := int(rank_parameters.get("mana_cost", skill.get("mana_cost", 0)))
		var passive := str(skill.get("activation_kind", "active")) == "passive"
		if passive:
			lines.append("発動: 常時効果・CombatRequestからは使用不可")
			lines.append("習得rank: %d / %d（選択rankではなく習得rankを適用）" % [int(skill.get("learned_rank", 0)), int(skill.get("max_rank", 1))])
		elif mana_cost > 0:
			lines.append("SP: %d" % mana_cost if grant_id in ["al_heal", "al_incagi", "al_decagi", "al_holylight", "al_ruwach"] else "MP: %d" % mana_cost)
		if skill.has("target_rule"):
			var target_rule := str(skill["target_rule"])
			lines.append("対象: " + ("地面" if target_rule == "ground_position" else ("自分" if target_rule == "self_only" else ("戦闘不能の味方" if target_rule == "friendly_knocked_out" else ("味方 / 不死の敵" if target_rule == "friendly_or_undead_hostile" else ("味方 / 悪魔・不死の敵" if target_rule == "friendly_or_demon_or_undead_hostile" else ("敵" if target_rule == "hostile" else "味方")))))))
		var range_m := int(rank_parameters.get("range_m", skill.get("range_m", 0)))
		if range_m > 0:
			lines.append("射程: %dm" % range_m)
		if not passive:
			lines.append("詠唱: %.1f秒" % (float(rank_parameters.get("cast_ticks", skill.get("cast_ticks", 0))) / 20.0))
			lines.append("CD: %.1f秒" % (float(rank_parameters.get("cooldown_ticks", skill.get("cooldown_ticks", 0))) / 20.0))
		var catalog_costs: Variant = skill.get("catalog_item_costs", [])
		if catalog_costs is Array:
			for catalog_cost in catalog_costs:
				if catalog_cost is Dictionary:
					lines.append("原典触媒: %s ×%d（技能未実装のため消費されません）" % [str(catalog_cost.get("item_id", "")), int(catalog_cost.get("amount", 0))])
	var execution_state := str(node.get("execution_state", "implemented"))
	if execution_state == "not_implemented":
		lines.append("効果は後続段階で実装します。習得しても現時点では使用できません。")
	elif execution_state == "legacy_compatible":
		lines.append("既存効果互換。RO準拠効果は後続段階で実装します。")
	return "\n".join(lines)


func _node_depth(node: Dictionary, nodes_by_id: Dictionary) -> int:
	var node_id := str(node.get("id", ""))
	if _depth_cache.has(node_id):
		return int(_depth_cache[node_id])
	var depth := 0
	for prerequisite in node.get("prerequisites", []):
		if nodes_by_id.has(str(prerequisite)):
			depth = maxi(depth, _node_depth(nodes_by_id[str(prerequisite)], nodes_by_id) + 1)
	_depth_cache[node_id] = depth
	return depth


func _card_style(learned: bool, available: bool, hovered: bool) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.09, 0.2, 0.16, 0.98) if learned else (Color(0.22, 0.16, 0.07, 0.98) if available else Color(0.075, 0.085, 0.095, 0.92))
	style.border_color = Color("#7bddaa") if learned else (Color("#e7b95c") if available else Color("#42484d"))
	if hovered:
		style.bg_color = style.bg_color.lightened(0.18)
		style.border_color = Color("#fff0bc") if available else style.border_color.lightened(0.14)
	style.set_border_width_all(2 if learned or available else 1)
	style.set_corner_radius_all(5)
	style.content_margin_left = 2.0
	style.content_margin_right = 2.0
	style.content_margin_top = 2.0
	style.content_margin_bottom = 2.0
	return style


func _draw() -> void:
	for edge in prerequisite_edges:
		var from_id := str(edge.get("from", ""))
		var to_id := str(edge.get("to", ""))
		if not node_rects_by_id.has(from_id) or not node_rects_by_id.has(to_id):
			continue
		var from_rect: Rect2 = node_rects_by_id[from_id]
		var to_rect: Rect2 = node_rects_by_id[to_id]
		var from_node: Dictionary = (node_buttons_by_id[from_id] as Button).get_meta("node_data", {})
		var to_node: Dictionary = (node_buttons_by_id[to_id] as Button).get_meta("node_data", {})
		var from_branch := str(from_node.get("branch_id", from_node.get("branch", "")))
		var to_branch := str(to_node.get("branch_id", to_node.get("branch", "")))
		var source_column := int(branch_columns.get(from_branch, 0))
		var target_column := int(branch_columns.get(to_branch, 0))
		var color := Color("#75cf9d") if bool(edge.get("learned", false)) else (Color("#d3aa58") if bool(edge.get("available", false)) else Color(0.36, 0.42, 0.46, 0.66))
		var destination: Vector2
		if source_column == target_column:
			var gutter_x := float(source_column + 1) * BRANCH_WIDTH - 3.0
			var source := Vector2(from_rect.end.x, from_rect.position.y + from_rect.size.y * 0.5)
			destination = Vector2(to_rect.end.x, to_rect.position.y + to_rect.size.y * 0.5)
			draw_line(source, Vector2(gutter_x, source.y), color, 1.7, true)
			draw_line(Vector2(gutter_x, source.y), Vector2(gutter_x, destination.y), color, 1.7, true)
			draw_line(Vector2(gutter_x, destination.y), destination, color, 1.7, true)
		else:
			var edge_index := prerequisite_edges.find(edge)
			var rail_y := 42.0 + float(edge_index % 14) * 2.0
			var source := Vector2(from_rect.end.x, from_rect.position.y + from_rect.size.y * 0.5)
			var source_gutter := Vector2(float(source_column + 1) * BRANCH_WIDTH - 3.0, source.y)
			var destination_gutter := Vector2(float(target_column) * BRANCH_WIDTH + 2.0, to_rect.position.y + to_rect.size.y * 0.5)
			destination = Vector2(to_rect.position.x, destination_gutter.y)
			draw_line(source, source_gutter, color, 1.7, true)
			draw_line(source_gutter, Vector2(source_gutter.x, rail_y), color, 1.7, true)
			draw_line(Vector2(source_gutter.x, rail_y), Vector2(destination_gutter.x, rail_y), color, 1.7, true)
			draw_line(Vector2(destination_gutter.x, rail_y), destination_gutter, color, 1.7, true)
			draw_line(destination_gutter, destination, color, 1.7, true)
		draw_circle(destination, 2.4, color)
