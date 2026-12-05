extends Control

const OVERHEAD_SCENE := preload("res://scenes/ui/actor_overhead.tscn")

const WORLD_COLLISION_MASK := 1
const OCCLUSION_RECHECK_MSEC := 140
const OCCLUSION_ACTOR_MOVE_DISTANCE := 0.45
const OCCLUSION_CAMERA_MOVE_DISTANCE := 0.7
const PLACEMENT_OFFSETS := [
	Vector2.ZERO,
	Vector2(0.0, -22.0),
	Vector2(0.0, -44.0),
	Vector2(0.0, -66.0),
	Vector2(-34.0, 0.0),
	Vector2(34.0, 0.0),
	Vector2(0.0, 22.0),
	Vector2(0.0, 44.0),
]

var _entries: Dictionary = {}
var _projected_entities: Dictionary = {}
var _occlusion: Dictionary = {}
var _selected_entity_id := -1
var _occlusion_query_count := 0


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	focus_mode = Control.FOCUS_NONE
	process_mode = Node.PROCESS_MODE_ALWAYS


func apply_projection(view: Dictionary, selected_entity_id: int, hp_warning_threshold: int) -> void:
	_selected_entity_id = selected_entity_id
	var observer_id := int(view.get("observer", -1))
	var desired: Dictionary = {}
	for value in view.get("entities", []):
		if not value is Dictionary:
			continue
		var entity_id := int(value.get("id", -1))
		var faction := str(value.get("faction", ""))
		var is_companion := faction == "ally" and entity_id != observer_id
		var is_selected_enemy := faction == "enemy" and entity_id == selected_entity_id
		if entity_id >= 0 and (is_companion or is_selected_enemy):
			desired[entity_id] = {
				"entity": value.duplicate(true),
				"selected_enemy": is_selected_enemy,
				"selected_entity": entity_id == selected_entity_id,
			}
	for existing_id in _entries.keys():
		if desired.has(existing_id):
			continue
		var old_entry := _entries[existing_id] as Control
		if is_instance_valid(old_entry):
			old_entry.call("clear_projection")
			old_entry.queue_free()
		_entries.erase(existing_id)
		_occlusion.erase(existing_id)
	_projected_entities = desired
	for entity_id in desired:
		var entry: Control = _entries.get(entity_id)
		if not is_instance_valid(entry):
			entry = OVERHEAD_SCENE.instantiate() as Control
			entry.name = "ActorOverhead_%d" % int(entity_id)
			add_child(entry)
			_entries[entity_id] = entry
		var record: Dictionary = desired[entity_id]
		entry.call("apply_projection", record["entity"], hp_warning_threshold, bool(record["selected_enemy"]))


func update_positions(camera: Camera3D, actor_nodes_by_id: Dictionary, reserved_rects: Array[Rect2]) -> void:
	if camera == null or not is_instance_valid(camera):
		return
	var viewport_rect := get_viewport().get_visible_rect()
	var occupied := reserved_rects.duplicate()
	var ordered_ids: Array = _entries.keys()
	ordered_ids.sort_custom(func(first: int, second: int) -> bool:
		var first_selected := bool(_projected_entities.get(first, {}).get("selected_entity", false))
		var second_selected := bool(_projected_entities.get(second, {}).get("selected_entity", false))
		if first_selected != second_selected:
			return first_selected
		return first < second
	)
	for value in ordered_ids:
		var entity_id := int(value)
		var entry := _entries[entity_id] as Control
		var body: Variant = actor_nodes_by_id.get(entity_id)
		if not is_instance_valid(body) or not body is Node3D:
			entry.hide()
			_set_role_label_visible(body, entity_id, false)
			continue
		var anchor := _world_head_anchor(body as Node3D)
		if camera.is_position_behind(anchor) or not viewport_rect.has_point(camera.unproject_position(anchor)) or not bool(_occlusion.get(entity_id, {}).get("visible", true)):
			entry.hide()
			_set_role_label_visible(body, entity_id, false)
			continue
		var screen_position := camera.unproject_position(anchor)
		var entry_size := entry.get_combined_minimum_size()
		if entry_size.x <= 0.0 or entry_size.y <= 0.0:
			entry_size = Vector2(190.0, 60.0)
		entry.size = entry_size
		var placed := false
		var placed_rect := Rect2()
		for offset in PLACEMENT_OFFSETS:
			var candidate_position: Vector2 = screen_position - Vector2(entry_size.x * 0.5, entry_size.y + 8.0) + offset
			candidate_position.x = clampf(candidate_position.x, viewport_rect.position.x + 4.0, viewport_rect.end.x - entry_size.x - 4.0)
			candidate_position.y = clampf(candidate_position.y, viewport_rect.position.y + 4.0, viewport_rect.end.y - entry_size.y - 4.0)
			var candidate_rect := Rect2(candidate_position, entry_size)
			if _rect_overlaps_any(candidate_rect, occupied):
				continue
			placed_rect = candidate_rect
			placed = true
			break
		entry.visible = placed
		if placed:
			entry.position = placed_rect.position
			occupied.append(placed_rect)
		_set_role_label_visible(body, entity_id, not placed)


func refresh_occlusion(camera: Camera3D, actor_nodes_by_id: Dictionary, space_state: PhysicsDirectSpaceState3D) -> void:
	if camera == null or not is_instance_valid(camera) or space_state == null:
		return
	var now := Time.get_ticks_msec()
	_occlusion_query_count = 0
	for value in _projected_entities.keys():
		var entity_id := int(value)
		var body: Variant = actor_nodes_by_id.get(entity_id)
		if not is_instance_valid(body) or not body is Node3D:
			_occlusion.erase(entity_id)
			continue
		var anchor := _world_head_anchor(body as Node3D)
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


func entry_ids() -> Array:
	var ids: Array = _entries.keys()
	ids.sort()
	return ids


func occlusion_query_count() -> int:
	return _occlusion_query_count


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
		var low := bounds.position
		var high := bounds.end
		for x in [low.x, high.x]:
			for y in [low.y, high.y]:
				for z in [low.z, high.z]:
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


func _set_role_label_visible(body: Variant, entity_id: int, visible: bool) -> void:
	if not is_instance_valid(body) or not body is Node3D:
		return
	var record: Dictionary = _projected_entities.get(entity_id, {})
	var entity: Dictionary = record.get("entity", {})
	var label := (body as Node3D).get_node_or_null("RoleLabel") as Label3D
	if label == null:
		return
	if str(entity.get("faction", "")) == "ally":
		label.hide()
	elif entity_id == _selected_entity_id:
		label.visible = visible
