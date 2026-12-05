extends RefCounted
class_name ActorVisualAdapter

static func initialize_actor(actor: CharacterBody3D) -> void:
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual == null:
		return
	var pose := visual.get_node_or_null("ModelPose") as Node3D
	if pose != null:
		pose.set_meta("base_position", pose.position)
		pose.set_meta("base_rotation", pose.rotation)
		pose.set_meta("base_scale", pose.scale)
	var materials: Array = visual.get_meta("visual_materials", [])
	for material_value in materials:
		var material := material_value as StandardMaterial3D
		if material != null:
			material.set_meta("visual_base_color", material.albedo_color)
	actor.set_meta("visual_flash_remaining", 0.0)
	actor.set_meta("visual_flash_color", Color.WHITE)
	actor.set_meta("visual_knocked_out", false)
	var label := actor.get_node_or_null("RoleLabel") as Label3D
	if label != null:
		label.set_meta("visual_base_text", label.text)
	_update_label(actor)


static func flash(actor: CharacterBody3D, tint: Color, duration_seconds: float = 0.36) -> void:
	if actor == null or not is_instance_valid(actor):
		return
	actor.set_meta("visual_flash_remaining", maxf(float(actor.get_meta("visual_flash_remaining", 0.0)), duration_seconds))
	actor.set_meta("visual_flash_color", tint)
	_apply_materials(actor)


static func advance(actor: CharacterBody3D, delta: float) -> void:
	if actor == null or not is_instance_valid(actor) or actor.is_queued_for_deletion():
		return
	if actor.is_inside_tree() and actor.get_tree().paused:
		return
	var remaining := maxf(0.0, float(actor.get_meta("visual_flash_remaining", 0.0)) - maxf(0.0, delta))
	actor.set_meta("visual_flash_remaining", remaining)
	_apply_materials(actor)


static func set_knocked_out(actor: CharacterBody3D, knocked_out: bool) -> void:
	if actor == null or not is_instance_valid(actor):
		return
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual == null:
		return
	var pose := visual.get_node_or_null("ModelPose") as Node3D
	if pose != null:
		pose.position = pose.get_meta("base_position", Vector3.ZERO)
		pose.rotation = pose.get_meta("base_rotation", Vector3.ZERO)
		pose.scale = pose.get_meta("base_scale", Vector3.ONE)
		if knocked_out:
			pose.position.y += 0.36
			pose.rotation.z = PI / 2.0
	actor.set_meta("visual_knocked_out", knocked_out)
	_apply_materials(actor)
	_update_label(actor)


static func face_velocity(actor: CharacterBody3D) -> void:
	if actor == null or not is_instance_valid(actor) or actor.is_queued_for_deletion():
		return
	if actor.is_inside_tree() and actor.get_tree().paused:
		return
	var horizontal := Vector2(actor.velocity.x, actor.velocity.z)
	if horizontal.length_squared() < 0.01:
		return
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual != null:
		visual.rotation.y = atan2(-actor.velocity.x, -actor.velocity.z)


static func _apply_materials(actor: CharacterBody3D) -> void:
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual == null:
		return
	var flash_remaining := float(actor.get_meta("visual_flash_remaining", 0.0))
	var flash_color: Color = actor.get_meta("visual_flash_color", Color.WHITE)
	var knocked_out := bool(actor.get_meta("visual_knocked_out", false))
	for material_value in visual.get_meta("visual_materials", []):
		var material := material_value as StandardMaterial3D
		if material == null:
			continue
		var base_color: Color = material.get_meta("visual_base_color", material.albedo_color)
		if knocked_out:
			var subdued := Color(base_color.r * 0.45 + 0.16, base_color.g * 0.45 + 0.16, base_color.b * 0.45 + 0.16, base_color.a)
			material.albedo_color = subdued.lerp(flash_color, 0.45) if flash_remaining > 0.0 else subdued
		elif flash_remaining > 0.0:
			material.albedo_color = base_color.lerp(flash_color, 0.70)
		else:
			material.albedo_color = base_color


static func _update_label(actor: CharacterBody3D) -> void:
	var label := actor.get_node_or_null("RoleLabel") as Label3D
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if label == null or visual == null:
		return
	var anchor := visual.find_child("HeadAnchor", true, false) as Node3D
	var pose := visual.get_node_or_null("ModelPose") as Node3D
	if anchor != null and pose != null:
		label.position = visual.transform * (pose.transform * anchor.position) + Vector3.UP * 0.22
	var base_text := str(label.get_meta("visual_base_text", label.text))
	label.text = "%s [KO]" % base_text if bool(actor.get_meta("visual_knocked_out", false)) else base_text
