extends Control

const OVERHEAD_SCENE := preload("res://scenes/ui/actor_overhead.tscn")
const WORLD_COLLISION_MASK := 1
const OCCLUSION_RECHECK_MSEC := 140
const OCCLUSION_ACTOR_MOVE_DISTANCE := 0.45
const OCCLUSION_CAMERA_MOVE_DISTANCE := 0.7
const BAR_ANCHOR_GAP_PX := 8.0
const COMBAT_NUMBER_BAR_GAP_PX := 3.0
const COMBAT_NUMBER_LIFETIME := 1.0
const COMBAT_NUMBER_RISE_PX := 36.0
const MAX_COMBAT_NUMBER_POOL := 128
const NAME_OFFSETS := [Vector2.ZERO, Vector2(0.0, 8.0), Vector2(0.0, 24.0), Vector2(-30.0, 0.0), Vector2(30.0, 0.0), Vector2(-30.0, 12.0), Vector2(30.0, 12.0), Vector2(0.0, 42.0)]

var _entries: Dictionary = {}
var _name_labels: Dictionary = {}
var _projected_entities: Dictionary = {}
var _occlusion: Dictionary = {}
var _actor_nodes_by_id: Dictionary = {}
var _combat_number_pool: Array[Dictionary] = []
var _last_head_anchors: Dictionary = {}
var _selected_entity_id := -1
var _observer_id := -1
var _occlusion_query_count := 0
var _combat_number_pool_exhaustions := 0


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	focus_mode = Control.FOCUS_NONE
	process_mode = Node.PROCESS_MODE_ALWAYS


func apply_projection(view: Dictionary, selected_entity_id: int, hp_warning_threshold: int) -> void:
	_selected_entity_id = selected_entity_id
	_observer_id = int(view.get("observer", -1))
	var desired: Dictionary = {}
	for value in view.get("entities", []):
		if not value is Dictionary:
			continue
		var entity_id := int(value.get("id", -1))
		var faction := str(value.get("faction", ""))
		var is_self := entity_id == _observer_id and faction == "ally"
		var is_companion := faction == "ally" and not is_self
		var is_selected_enemy := faction == "enemy" and entity_id == selected_entity_id
		if entity_id >= 0 and (is_self or is_companion or is_selected_enemy):
			desired[entity_id] = {
				"entity": value.duplicate(true),
				"selected_enemy": is_selected_enemy,
				"selected_entity": entity_id == selected_entity_id,
				"is_self": is_self,
				"is_companion": is_companion,
			}
	for existing_id in _entries.keys():
		if desired.has(existing_id):
			continue
		var old_entry := _entries[existing_id] as Control
		if is_instance_valid(old_entry):
			old_entry.call("clear_projection")
			old_entry.queue_free()
		_entries.erase(existing_id)
		var old_label := _name_labels.get(existing_id) as Label
		if is_instance_valid(old_label):
			old_label.text = ""
			old_label.tooltip_text = ""
			old_label.queue_free()
		_name_labels.erase(existing_id)
		_occlusion.erase(existing_id)
	_projected_entities = desired
	for entity_id in desired:
		var entry: Control = _entries.get(entity_id)
		if not is_instance_valid(entry):
			entry = OVERHEAD_SCENE.instantiate() as Control
			entry.name = "ActorOverhead_%d" % int(entity_id)
			add_child(entry)
			_entries[entity_id] = entry
		var foot_label: Label = _name_labels.get(entity_id)
		if not is_instance_valid(foot_label):
			foot_label = _make_foot_label(int(entity_id))
			add_child(foot_label)
			_name_labels[entity_id] = foot_label
		var record: Dictionary = desired[entity_id]
		var entity: Dictionary = record["entity"]
		entry.call("apply_projection", entity, hp_warning_threshold, bool(record["selected_enemy"]))
		foot_label.text = str(entity.get("name", "")) + ("（KO）" if not bool(entity.get("alive", true)) else "")
		foot_label.tooltip_text = ""
		foot_label.visible = false


func update_positions(camera: Camera3D, actor_nodes_by_id: Dictionary, reserved_rects: Array[Rect2]) -> void:
	if camera == null or not is_instance_valid(camera):
		return
	_actor_nodes_by_id = actor_nodes_by_id
	for body in actor_nodes_by_id.values():
		_set_role_label_for_body(body, false)
	var viewport_rect := get_viewport().get_visible_rect()
	var name_occupied := reserved_rects.duplicate()
	var ordered_ids := _ordered_entity_ids()
	var visible_bodies: Dictionary = {}
	for value in ordered_ids:
		var entity_id := int(value)
		var entry := _entries[entity_id] as Control
		var body: Variant = actor_nodes_by_id.get(entity_id)
		if not is_instance_valid(body) or not body is Node3D:
			entry.hide()
			_name_labels[entity_id].hide()
			continue
		var anchor := _world_head_anchor(body as Node3D)
		if camera.is_position_behind(anchor) or not viewport_rect.has_point(camera.unproject_position(anchor)) or not bool(_occlusion.get(entity_id, {}).get("visible", true)):
			entry.hide()
			_name_labels[entity_id].hide()
			continue
		visible_bodies[entity_id] = body
		var screen_position := camera.unproject_position(anchor)
		var entry_size := entry.get_combined_minimum_size()
		if entry_size.x <= 0.0 or entry_size.y <= 0.0:
			entry_size = Vector2(62.0, 15.0)
		entry.size = entry_size
		var bar_rect := _fixed_bar_rect(screen_position, entry_size, BAR_ANCHOR_GAP_PX)
		entry.position = bar_rect.position
		entry.show()
		if bool(_projected_entities.get(entity_id, {}).get("selected_entity", false)):
			move_child(entry, get_child_count() - 1)
		name_occupied.append(bar_rect)
	for value in ordered_ids:
		var entity_id := int(value)
		var foot_label := _name_labels[entity_id] as Label
		if not visible_bodies.has(entity_id):
			foot_label.hide()
			continue
		var body := visible_bodies[entity_id] as Node3D
		var foot_anchor := body.global_position + Vector3.UP * 0.08
		if camera.is_position_behind(foot_anchor):
			foot_label.hide()
			continue
		var label_size := foot_label.get_combined_minimum_size()
		if label_size.x <= 0.0 or label_size.y <= 0.0 or label_size.x > viewport_rect.size.x - 8.0:
			foot_label.hide()
			continue
		foot_label.size = label_size
		var placed_name := _place_control(foot_label, camera.unproject_position(foot_anchor), label_size, viewport_rect, name_occupied, NAME_OFFSETS, 0.0, false)
		foot_label.visible = not placed_name.size.is_zero_approx()
		if foot_label.visible:
			name_occupied.append(placed_name)
	_update_combat_number_positions(camera, actor_nodes_by_id)


func _fixed_bar_rect(screen_position: Vector2, size: Vector2, anchor_gap: float) -> Rect2:
	return Rect2(screen_position - Vector2(size.x * 0.5, size.y + anchor_gap), size)


func _place_control(control: Control, screen_position: Vector2, size: Vector2, viewport_rect: Rect2, occupied: Array, offsets: Array, anchor_gap: float, place_above: bool) -> Rect2:
	var min_x := viewport_rect.position.x + 4.0
	var max_x := viewport_rect.end.x - size.x - 4.0
	var min_y := viewport_rect.position.y + 4.0
	var max_y := viewport_rect.end.y - size.y - 4.0
	if place_above:
		max_y = minf(max_y, screen_position.y - size.y - anchor_gap)
	else:
		min_y = maxf(min_y, screen_position.y)
	if max_x < min_x or max_y < min_y:
		return Rect2()
	for offset in offsets:
		var base := screen_position - Vector2(size.x * 0.5, size.y + anchor_gap) if place_above else screen_position - Vector2(size.x * 0.5, 0.0)
		var candidate_position: Vector2 = base + offset
		candidate_position.x = clampf(candidate_position.x, min_x, max_x)
		candidate_position.y = clampf(candidate_position.y, min_y, max_y)
		var candidate_rect := Rect2(candidate_position, size)
		if _rect_overlaps_any(candidate_rect, occupied):
			continue
		control.position = candidate_position
		return candidate_rect
	return Rect2()


func _ordered_entity_ids() -> Array:
	var ids: Array = _entries.keys()
	ids.sort_custom(func(first: int, second: int) -> bool:
		var first_record: Dictionary = _projected_entities.get(first, {})
		var second_record: Dictionary = _projected_entities.get(second, {})
		var first_selected := bool(first_record.get("selected_entity", false))
		var second_selected := bool(second_record.get("selected_entity", false))
		if first_selected != second_selected:
			return first_selected
		var first_self := bool(first_record.get("is_self", false))
		var second_self := bool(second_record.get("is_self", false))
		if first_self != second_self:
			return first_self
		return first < second
	)
	return ids


func refresh_occlusion(camera: Camera3D, actor_nodes_by_id: Dictionary, space_state: PhysicsDirectSpaceState3D) -> void:
	if camera == null or not is_instance_valid(camera) or space_state == null:
		return
	var now := Time.get_ticks_msec()
	_occlusion_query_count = 0
	var query_ids: Dictionary = {}
	for value in _projected_entities.keys():
		query_ids[int(value)] = true
	for record in _combat_number_pool:
		if bool(record.get("active", false)):
			query_ids[int(record.get("actor_id", -1))] = true
	for value in query_ids.keys():
		var entity_id := int(value)
		var body: Variant = actor_nodes_by_id.get(entity_id)
		var anchor := Vector3.ZERO
		if is_instance_valid(body) and body is Node3D:
			anchor = _world_head_anchor(body as Node3D)
			_last_head_anchors[entity_id] = anchor
		elif _has_active_orphan_number(entity_id) and _last_head_anchors.has(entity_id):
			anchor = _last_head_anchors[entity_id]
		else:
			_occlusion.erase(entity_id)
			continue
		var camera_position := camera.global_position
		var previous: Dictionary = _occlusion.get(entity_id, {})
		var needs_query := previous.is_empty()
		if not needs_query:
			needs_query = now - int(previous.get("checked_at", 0)) >= OCCLUSION_RECHECK_MSEC \
				or (anchor - (previous.get("anchor", anchor) as Vector3)).length() >= OCCLUSION_ACTOR_MOVE_DISTANCE \
				or (camera_position - (previous.get("camera", camera_position) as Vector3)).length() >= OCCLUSION_CAMERA_MOVE_DISTANCE
		if not needs_query:
			continue
		var query := PhysicsRayQueryParameters3D.create(camera_position, anchor, WORLD_COLLISION_MASK)
		query.collide_with_areas = false
		query.collide_with_bodies = true
		var result := space_state.intersect_ray(query)
		_occlusion_query_count += 1
		_occlusion[entity_id] = {
			"visible": result.is_empty(),
			"checked_at": now,
			"anchor": anchor,
			"camera": camera_position,
		}


func entry_for(entity_id: int) -> Control:
	return _entries.get(entity_id) as Control


func name_label_for(entity_id: int) -> Label:
	return _name_labels.get(entity_id) as Label


func entry_ids() -> Array:
	var ids: Array = _entries.keys()
	ids.sort()
	return ids


func occlusion_query_count() -> int:
	return _occlusion_query_count


func spawn_combat_number(entity_id: int, text_value: String, tint: Color, sequence: int) -> bool:
	if entity_id < 0 or text_value.is_empty():
		return false
	var body: Variant = _actor_nodes_by_id.get(entity_id)
	if not is_instance_valid(body) or not body is Node3D:
		return false
	var pool_index := _inactive_combat_number_index()
	if pool_index < 0:
		if _combat_number_pool.size() >= MAX_COMBAT_NUMBER_POOL:
			_combat_number_pool_exhaustions += 1
			return false
		pool_index = _combat_number_pool.size()
		_combat_number_pool.append(_make_combat_number_record(pool_index))
	var anchor := _world_head_anchor(body as Node3D)
	_last_head_anchors[entity_id] = anchor
	var record: Dictionary = _combat_number_pool[pool_index]
	var label := record["label"] as Label
	label.text = text_value
	label.add_theme_color_override("font_color", tint)
	label.modulate = Color.WHITE
	label.visible = true
	record["active"] = true
	record["actor_id"] = entity_id
	record["elapsed"] = 0.0
	record["sequence"] = sequence
	record["anchor"] = anchor
	record["allow_orphan"] = false
	_combat_number_pool[pool_index] = record
	return true


func advance_combat_numbers(delta: float) -> void:
	for index in _combat_number_pool.size():
		var record: Dictionary = _combat_number_pool[index]
		if not bool(record.get("active", false)):
			continue
		var entity_id := int(record.get("actor_id", -1))
		var body: Variant = _actor_nodes_by_id.get(entity_id)
		if is_instance_valid(body) and body is Node3D:
			var anchor := _world_head_anchor(body as Node3D)
			record["anchor"] = anchor
			_last_head_anchors[entity_id] = anchor
		elif not bool(record.get("allow_orphan", false)):
			_deactivate_combat_number(record)
			_combat_number_pool[index] = record
			continue
		var elapsed := float(record.get("elapsed", 0.0)) + maxf(0.0, delta)
		if elapsed >= COMBAT_NUMBER_LIFETIME:
			_deactivate_combat_number(record)
			_combat_number_pool[index] = record
			continue
		record["elapsed"] = elapsed
		var label := record["label"] as Label
		label.modulate = Color(1.0, 1.0, 1.0, clampf(1.0 - elapsed / COMBAT_NUMBER_LIFETIME, 0.0, 1.0))
		_combat_number_pool[index] = record


func clear_combat_numbers() -> void:
	for index in _combat_number_pool.size():
		var record: Dictionary = _combat_number_pool[index]
		_deactivate_combat_number(record)
		_combat_number_pool[index] = record
	_last_head_anchors.clear()


func clear_combat_numbers_for_actor(entity_id: int, preserve_final_hit: bool = false) -> void:
	for index in _combat_number_pool.size():
		var record: Dictionary = _combat_number_pool[index]
		if not bool(record.get("active", false)) or int(record.get("actor_id", -1)) != entity_id:
			continue
		if preserve_final_hit and bool(record.get("allow_orphan", false)):
			continue
		_deactivate_combat_number(record)
		_combat_number_pool[index] = record
	if not preserve_final_hit or not _has_active_orphan_number(entity_id):
		_last_head_anchors.erase(entity_id)
		_occlusion.erase(entity_id)


func mark_combat_numbers_final_hit(entity_id: int) -> void:
	for index in _combat_number_pool.size():
		var record: Dictionary = _combat_number_pool[index]
		if bool(record.get("active", false)) and int(record.get("actor_id", -1)) == entity_id:
			record["allow_orphan"] = true
			_combat_number_pool[index] = record


func combat_number_pool_stats() -> Dictionary:
	var active := 0
	for record in _combat_number_pool:
		if bool(record.get("active", false)):
			active += 1
	return {"active": active, "allocated": _combat_number_pool.size(), "capacity": MAX_COMBAT_NUMBER_POOL, "exhaustions": _combat_number_pool_exhaustions}


func _make_combat_number_record(index: int) -> Dictionary:
	var label := Label.new()
	label.name = "CombatNumber_%03d" % index
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.focus_mode = Control.FOCUS_NONE
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.add_theme_font_size_override("font_size", 20)
	label.add_theme_constant_override("outline_size", 2)
	label.add_theme_color_override("font_outline_color", Color("#131820"))
	label.add_theme_color_override("font_color", Color.WHITE)
	var font := SystemFont.new()
	font.font_names = PackedStringArray(["Yu Gothic UI", "Meiryo UI", "Noto Sans CJK JP", "Arial"])
	font.font_weight = 700
	label.add_theme_font_override("font", font)
	label.hide()
	add_child(label)
	return {"label": label, "active": false, "actor_id": -1, "elapsed": 0.0, "sequence": 0, "anchor": Vector3.ZERO, "allow_orphan": false}


func _inactive_combat_number_index() -> int:
	for index in _combat_number_pool.size():
		if not bool(_combat_number_pool[index].get("active", false)):
			return index
	return -1


func _deactivate_combat_number(record: Dictionary) -> void:
	var previous_entity_id := int(record.get("actor_id", -1))
	var label := record.get("label") as Label
	if is_instance_valid(label):
		label.text = ""
		label.modulate = Color.WHITE
		label.hide()
	record["active"] = false
	record["actor_id"] = -1
	record["elapsed"] = 0.0
	record["allow_orphan"] = false
	if previous_entity_id >= 0 and not _projected_entities.has(previous_entity_id) and not _has_active_combat_number(previous_entity_id):
		_last_head_anchors.erase(previous_entity_id)
		_occlusion.erase(previous_entity_id)


func _update_combat_number_positions(camera: Camera3D, actor_nodes_by_id: Dictionary) -> void:
	var viewport_rect := get_viewport().get_visible_rect()
	for record in _combat_number_pool:
		if not bool(record.get("active", false)):
			continue
		var label := record["label"] as Label
		label.hide()
		var entity_id := int(record.get("actor_id", -1))
		var body: Variant = actor_nodes_by_id.get(entity_id)
		var anchor: Vector3 = record.get("anchor", Vector3.ZERO)
		if is_instance_valid(body) and body is Node3D:
			anchor = _world_head_anchor(body as Node3D)
			record["anchor"] = anchor
			_last_head_anchors[entity_id] = anchor
		elif not bool(record.get("allow_orphan", false)):
			_deactivate_combat_number(record)
			continue
		var known_occlusion: Dictionary = _occlusion.get(entity_id, {})
		if known_occlusion.is_empty() or not bool(known_occlusion.get("visible", false)):
			continue
		if camera.is_position_behind(anchor):
			continue
		var screen_position := camera.unproject_position(anchor)
		if not viewport_rect.has_point(screen_position):
			continue
		var label_size := label.get_combined_minimum_size()
		if label_size.x <= 0.0 or label_size.y <= 0.0:
			label_size = Vector2(42.0, 26.0)
		label.size = label_size
		var sequence := int(record.get("sequence", 0))
		var horizontal_offset := float((posmod(sequence, 3) - 1) * 5)
		var elapsed := float(record.get("elapsed", 0.0))
		var rise := COMBAT_NUMBER_RISE_PX * elapsed / COMBAT_NUMBER_LIFETIME
		var bar_height := 15.0
		var head_offset := bar_height + BAR_ANCHOR_GAP_PX + COMBAT_NUMBER_BAR_GAP_PX
		label.position = screen_position + Vector2(horizontal_offset - label_size.x * 0.5, -head_offset - label_size.y - rise)
		label.show()


func _has_active_orphan_number(entity_id: int) -> bool:
	for record in _combat_number_pool:
		if bool(record.get("active", false)) and int(record.get("actor_id", -1)) == entity_id and bool(record.get("allow_orphan", false)):
			return true
	return false


func _has_active_combat_number(entity_id: int) -> bool:
	for record in _combat_number_pool:
		if bool(record.get("active", false)) and int(record.get("actor_id", -1)) == entity_id:
			return true
	return false


func _make_foot_label(entity_id: int) -> Label:
	var label := Label.new()
	label.name = "ActorFootName_%d" % entity_id
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.focus_mode = Control.FOCUS_NONE
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.autowrap_mode = TextServer.AUTOWRAP_OFF
	label.clip_text = false
	label.add_theme_font_size_override("font_size", 15)
	label.add_theme_color_override("font_color", Color("#f8fbff"))
	label.add_theme_color_override("font_outline_color", Color("#111820"))
	label.add_theme_constant_override("outline_size", 2)
	var system_font := SystemFont.new()
	system_font.font_names = PackedStringArray(["Yu Gothic UI", "Meiryo UI", "Noto Sans CJK JP", "Arial"])
	label.add_theme_font_override("font", system_font)
	return label


func _world_head_anchor(body: Node3D) -> Vector3:
	var explicit_anchor := body.find_child("HeadAnchor", true, false) as Node3D
	if explicit_anchor != null:
		return explicit_anchor.global_position
	var profession_body := body.get_node_or_null("ProfessionBody") as Node3D
	if profession_body != null:
		var profession_top := _subtree_top_y(profession_body)
		if is_finite(profession_top):
			return Vector3(profession_body.global_position.x, profession_top + 0.16, profession_body.global_position.z)
	var highest_y := -INF
	var highest_position := body.global_position
	var stack: Array[Node] = [body]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		for child in node.get_children():
			stack.append(child)
		if not node is MeshInstance3D:
			continue
		var mesh_instance := node as MeshInstance3D
		if not mesh_instance.visible or mesh_instance.mesh == null:
			continue
		var bounds := mesh_instance.get_aabb()
		for x in [bounds.position.x, bounds.end.x]:
			for y in [bounds.position.y, bounds.end.y]:
				for z in [bounds.position.z, bounds.end.z]:
					var world_position := mesh_instance.to_global(Vector3(x, y, z))
					if world_position.y > highest_y:
						highest_y = world_position.y
						highest_position = world_position
	if is_inf(highest_y):
		return body.global_position + Vector3.UP * 1.8
	return Vector3(highest_position.x, highest_y + 0.16, highest_position.z)


func _subtree_top_y(root_node: Node3D) -> float:
	var highest_y := -INF
	var stack: Array[Node] = [root_node]
	while not stack.is_empty():
		var node: Node = stack.pop_back()
		for child in node.get_children():
			stack.append(child)
		if not node is MeshInstance3D:
			continue
		var mesh_instance := node as MeshInstance3D
		if not mesh_instance.visible or mesh_instance.mesh == null:
			continue
		var bounds := mesh_instance.get_aabb()
		for x in [bounds.position.x, bounds.end.x]:
			for y in [bounds.position.y, bounds.end.y]:
				for z in [bounds.position.z, bounds.end.z]:
					highest_y = maxf(highest_y, mesh_instance.to_global(Vector3(x, y, z)).y)
	return highest_y


func _rect_overlaps_any(candidate: Rect2, rectangles: Array) -> bool:
	for value in rectangles:
		if value is Rect2 and candidate.intersects(value):
			return true
	return false


func _set_role_label_for_body(body: Variant, visible: bool) -> void:
	if not is_instance_valid(body) or not body is Node3D:
		return
	var label := (body as Node3D).get_node_or_null("RoleLabel") as Label3D
	if label != null:
		label.visible = visible
