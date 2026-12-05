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
		for child in pose.get_children():
			if child is Node3D:
				var part := child as Node3D
				part.set_meta("visual_base_position", part.position)
				part.set_meta("visual_base_rotation", part.rotation)
				part.set_meta("visual_base_scale", part.scale)
	var materials: Array = visual.get_meta("visual_materials", [])
	for material_value in materials:
		var material := material_value as StandardMaterial3D
		if material != null:
			material.set_meta("visual_base_color", material.albedo_color)
	actor.set_meta("visual_flash_remaining", 0.0)
	actor.set_meta("visual_flash_color", Color.WHITE)
	actor.set_meta("visual_knocked_out", false)
	actor.set_meta("visual_motion_time", 0.0)
	actor.set_meta("visual_motion_kind", "")
	actor.set_meta("visual_motion_remaining", 0.0)
	actor.set_meta("visual_motion_elapsed", 0.0)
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
	var frame_delta := maxf(0.0, delta)
	var remaining := maxf(0.0, float(actor.get_meta("visual_flash_remaining", 0.0)) - frame_delta)
	actor.set_meta("visual_flash_remaining", remaining)
	_apply_materials(actor)
	_advance_motion(actor, frame_delta)
	_update_label(actor)


static func start_feedback_motion(actor: CharacterBody3D, event_kind: String) -> void:
	if actor == null or not is_instance_valid(actor) or bool(actor.get_meta("visual_knocked_out", false)):
		return
	var motion := ""
	var duration := 0.0
	match event_kind:
		"cast_started":
			motion = "cast"
			duration = 0.34
		"cast_completed":
			motion = "strike"
			duration = 0.24
		"damage":
			motion = "hit"
			duration = 0.18
		"cast_cancelled":
			clear_motion(actor)
			return
		_:
			return
	actor.set_meta("visual_motion_kind", motion)
	actor.set_meta("visual_motion_remaining", duration)
	actor.set_meta("visual_motion_elapsed", 0.0)


static func clear_motion(actor: CharacterBody3D, restore_pose: bool = true) -> void:
	if actor == null or not is_instance_valid(actor):
		return
	actor.set_meta("visual_motion_kind", "")
	actor.set_meta("visual_motion_remaining", 0.0)
	actor.set_meta("visual_motion_elapsed", 0.0)
	if restore_pose and not bool(actor.get_meta("visual_knocked_out", false)):
		_restore_model_pose(actor)


static func clear_transient(actor: CharacterBody3D) -> void:
	if actor == null or not is_instance_valid(actor):
		return
	clear_motion(actor, true)
	actor.set_meta("visual_flash_remaining", 0.0)
	_apply_materials(actor)


static func set_knocked_out(actor: CharacterBody3D, knocked_out: bool) -> void:
	if actor == null or not is_instance_valid(actor):
		return
	if bool(actor.get_meta("visual_knocked_out", false)) == knocked_out:
		return
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual == null:
		return
	var pose := visual.get_node_or_null("ModelPose") as Node3D
	if pose != null:
		_restore_model_pose(actor)
		if knocked_out:
			pose.position.y += 0.36
			pose.rotation.z += PI / 2.0
	clear_motion(actor, false)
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
	if bool(actor.get_meta("visual_knocked_out", false)):
		return
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	if visual != null:
		visual.rotation.y = atan2(-actor.velocity.x, -actor.velocity.z)
		_update_label(actor)


static func _advance_motion(actor: CharacterBody3D, delta: float) -> void:
	if bool(actor.get_meta("visual_knocked_out", false)):
		return
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	var pose := visual.get_node_or_null("ModelPose") as Node3D if visual != null else null
	if pose == null:
		return
	_restore_model_pose(actor)
	var motion_time := float(actor.get_meta("visual_motion_time", 0.0)) + delta
	actor.set_meta("visual_motion_time", motion_time)
	var motion_kind := str(actor.get_meta("visual_motion_kind", ""))
	var motion_remaining := maxf(0.0, float(actor.get_meta("visual_motion_remaining", 0.0)) - delta)
	var motion_elapsed := float(actor.get_meta("visual_motion_elapsed", 0.0)) + delta
	actor.set_meta("visual_motion_remaining", motion_remaining)
	actor.set_meta("visual_motion_elapsed", motion_elapsed)
	if motion_remaining <= 0.0:
		motion_kind = ""
		actor.set_meta("visual_motion_kind", "")
	var speed := Vector2(actor.velocity.x, actor.velocity.z).length()
	var moving := speed > 0.2
	var appearance := str(visual.get_meta("visual_archetype", ""))
	if appearance == "slime":
		var pulse := sin(motion_time * (9.0 if moving else 2.2))
		var base_scale: Vector3 = pose.get_meta("base_scale", Vector3.ONE)
		pose.scale = base_scale * Vector3(1.0 + absf(pulse) * 0.012, 1.0 + pulse * (0.045 if moving else 0.018), 1.0 + absf(pulse) * 0.012)
	elif appearance == "poison_spider":
		_animate_spider(pose, motion_time, moving, motion_kind, motion_elapsed)
	else:
		_animate_humanoid(pose, motion_time, moving, speed, motion_kind, motion_elapsed, appearance == "forest_wolf")


static func _animate_humanoid(pose: Node3D, motion_time: float, moving: bool, speed: float, motion_kind: String, motion_elapsed: float, quadruped: bool) -> void:
	var phase := motion_time * (9.0 if moving else 2.1)
	if not moving:
		var torso := pose.get_node_or_null("Torso") as Node3D
		if torso != null:
			var base: Vector3 = torso.get_meta("visual_base_position", torso.position)
			torso.position.y = base.y + sin(phase) * (0.012 if quadruped else 0.009)
			if quadruped:
				var tail := pose.get_node_or_null("Tail") as Node3D
				if tail != null:
					var tail_base: Vector3 = tail.get_meta("visual_base_rotation", tail.rotation)
					tail.rotation.x = tail_base.x + sin(phase * 0.7) * 0.05
	else:
		var gait := clampf(speed / 4.0, 0.3, 1.0)
		for part_name in ["LeftLeg", "RightLeg", "LeftArm", "RightArm"]:
			var part := pose.get_node_or_null(part_name) as Node3D
			if part == null:
				continue
			var is_left: bool = part_name.begins_with("Left")
			var is_leg: bool = part_name.contains("Leg")
			var phase_offset := PI if is_left != is_leg else 0.0
			if quadruped:
				phase_offset = 0.0 if part_name in ["LeftArm", "RightLeg"] else PI
			var swing := sin(phase + phase_offset) * (0.30 if is_leg else 0.22) * gait
			var base_rotation: Vector3 = part.get_meta("visual_base_rotation", part.rotation)
			part.rotation.x = base_rotation.x + swing
		if not quadruped:
			var torso := pose.get_node_or_null("Torso") as Node3D
			if torso != null:
				var base_position: Vector3 = torso.get_meta("visual_base_position", torso.position)
				torso.position.y = base_position.y + absf(sin(phase * 2.0)) * 0.024
	var weapon := pose.get_node_or_null("WeaponAnchor") as Node3D
	if weapon != null:
		var base_rotation: Vector3 = weapon.get_meta("visual_base_rotation", weapon.rotation)
		match motion_kind:
			"cast": weapon.rotation.z = base_rotation.z - 0.22
			"strike": weapon.rotation.z = base_rotation.z + sin(clampf(motion_elapsed / 0.24, 0.0, 1.0) * PI) * 0.72
			_: pass
	var arm := pose.get_node_or_null("RightArm") as Node3D
	if arm != null and motion_kind in ["cast", "strike"]:
		var base_arm_rotation: Vector3 = arm.get_meta("visual_base_rotation", arm.rotation)
		arm.rotation.z = base_arm_rotation.z - (0.25 if motion_kind == "cast" else 0.38)
	if motion_kind == "hit":
		var base_pose_rotation: Vector3 = pose.get_meta("base_rotation", Vector3.ZERO)
		pose.rotation.z = base_pose_rotation.z + sin(clampf(motion_elapsed / 0.18, 0.0, 1.0) * PI) * 0.07


static func _animate_spider(pose: Node3D, motion_time: float, moving: bool, motion_kind: String, motion_elapsed: float) -> void:
	var phase := motion_time * (8.0 if moving else 1.8)
	var leg_index := 0
	for child in pose.get_children():
		if not child is Node3D or not str(child.name).begins_with("SpiderLeg"):
			continue
		var leg := child as Node3D
		var base_rotation: Vector3 = leg.get_meta("visual_base_rotation", leg.rotation)
		var side := -1.0 if str(leg.name).begins_with("SpiderLeg-1") else 1.0
		leg.rotation.z = base_rotation.z + side * sin(phase + float(leg_index) * PI * 0.25) * (0.20 if moving else 0.045)
		leg_index += 1
	var head := pose.get_node_or_null("Head") as Node3D
	if head != null:
		var base_position: Vector3 = head.get_meta("visual_base_position", head.position)
		head.position.y = base_position.y + sin(phase * 2.0) * 0.018
	if motion_kind == "hit":
		var base_pose_rotation: Vector3 = pose.get_meta("base_rotation", Vector3.ZERO)
		pose.rotation.z = base_pose_rotation.z + sin(clampf(motion_elapsed / 0.18, 0.0, 1.0) * PI) * 0.06


static func _restore_model_pose(actor: CharacterBody3D) -> void:
	var visual := actor.get_node_or_null("ProfessionBody") as Node3D
	var pose := visual.get_node_or_null("ModelPose") as Node3D if visual != null else null
	if pose == null:
		return
	pose.position = pose.get_meta("base_position", Vector3.ZERO)
	pose.rotation = pose.get_meta("base_rotation", Vector3.ZERO)
	pose.scale = pose.get_meta("base_scale", Vector3.ONE)
	for child in pose.get_children():
		if not child is Node3D:
			continue
		var part := child as Node3D
		part.position = part.get_meta("visual_base_position", part.position)
		part.rotation = part.get_meta("visual_base_rotation", part.rotation)
		part.scale = part.get_meta("visual_base_scale", part.scale)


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
