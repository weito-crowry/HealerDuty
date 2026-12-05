extends RefCounted
class_name ActorVisualFactory

## Procedural low-poly actor visuals. No external model files or imported assets are used.
const VisualAdapter = preload("res://scripts/actor_visual_adapter.gd")

static func create_party_visual(actor: CharacterBody3D, role: String) -> Node3D:
	var archetype := _party_archetype(role)
	var visual := _create_visual_root(actor, archetype)
	var pose := visual.get_node("ModelPose") as Node3D
	var palette := {}
	var head_height := 1.82
	match role:
		"player":
			_build_humanoid(pose, palette, Color("#f4eee1"), Color("#3a76a0"), Color("#c9a44d"), Color("#edc69b"), Color("#d7d9df"), true)
			_add_staff(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#a87947"), Color("#d7bd69"), Color("#64c8e9"))
		"tank":
			_build_humanoid(pose, palette, Color("#65717e"), Color("#aeb8c0"), Color("#d2ad55"), Color("#d7b18b"), Color("#454e58"), false)
			_add_helmet(pose, palette, Color("#aeb8c0"), Color("#d2ad55"))
			_add_sword(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#d4d9e0"), Color("#c89c43"))
			_add_shield(visual.get_node("ModelPose/OffhandAnchor"), palette, Color("#315a81"), Color("#d5ad58"))
		"melee_dps":
			_build_humanoid(pose, palette, Color("#8d6548"), Color("#75523d"), Color("#b94436"), Color("#edc49d"), Color("#754d32"), false)
			_add_hair(pose, palette, Color("#765039"))
			_add_box(pose, "RedScarf", Vector3(0.0, 1.22, -0.23), Vector3(0.58, 0.15, 0.10), Color("#b94436"), palette)
			_add_sword(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#e2d9c7"), Color("#975d32"))
		"magic_dps":
			head_height = 2.02
			_build_humanoid(pose, palette, Color("#64458b"), Color("#49316d"), Color("#4da3cf"), Color("#f0c49b"), Color("#332744"), false)
			_add_pointed_hat(pose, palette, Color("#754fa2"), Color("#d6c66d"))
			_add_staff(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#59466d"), Color("#458bb9"), Color("#72c9ea"))
		"training_enemy":
			_build_humanoid(pose, palette, Color("#9b3226"), Color("#6a241d"), Color("#d4b257"), Color("#b77b5a"), Color("#352a25"), false)
			_add_box(pose, "TrainingMark", Vector3(0.0, 1.28, -0.2), Vector3(0.20, 0.20, 0.06), Color("#e9d36a"), palette)
		_:
			_build_humanoid(pose, palette, Color("#777777"), Color("#5d5d5d"), Color("#aaaaaa"), Color("#c39a7d"), Color("#454545"), false)
	_set_head_anchor(visual, head_height)
	visual.set_meta("visual_materials", palette.values())
	return visual


static func create_monster_visual(actor: CharacterBody3D, appearance_key: String) -> Node3D:
	var visual := _create_visual_root(actor, appearance_key if appearance_key in ["slime", "forest_wolf", "poison_spider", "forest_caster", "forest_guardian"] else "fallback")
	var pose := visual.get_node("ModelPose") as Node3D
	var palette := {}
	match appearance_key:
		"slime":
			_add_box(pose, "Torso", Vector3(0.0, 0.45, 0.0), Vector3(0.78, 0.70, 0.72), Color("#39b957"), palette)
			_add_box(pose, "Head", Vector3(0.0, 0.83, -0.02), Vector3(0.52, 0.28, 0.49), Color("#55d66d"), palette)
			_add_box(pose, "LeftArm", Vector3(-0.43, 0.43, 0.0), Vector3(0.18, 0.28, 0.30), Color("#47c860"), palette)
			_add_box(pose, "RightArm", Vector3(0.43, 0.43, 0.0), Vector3(0.18, 0.28, 0.30), Color("#47c860"), palette)
			_add_box(pose, "LeftLeg", Vector3(-0.22, 0.13, 0.0), Vector3(0.18, 0.20, 0.22), Color("#299d49"), palette)
			_add_box(pose, "RightLeg", Vector3(0.22, 0.13, 0.0), Vector3(0.18, 0.20, 0.22), Color("#299d49"), palette)
			_add_eyes(pose, palette, 0.64, -0.38, Color("#16191b"))
			_set_head_anchor(visual, 1.06)
		"forest_wolf":
			_add_box(pose, "Torso", Vector3(0.0, 0.56, 0.12), Vector3(0.56, 0.52, 0.94), Color("#886044"), palette)
			_add_box(pose, "Head", Vector3(0.0, 0.72, -0.53), Vector3(0.43, 0.42, 0.44), Color("#9a704e"), palette)
			_add_box(pose, "Muzzle", Vector3(0.0, 0.60, -0.83), Vector3(0.27, 0.19, 0.26), Color("#c39a78"), palette)
			_add_box(pose, "LeftArm", Vector3(-0.24, 0.25, -0.22), Vector3(0.20, 0.42, 0.23), Color("#79543c"), palette)
			_add_box(pose, "RightArm", Vector3(0.24, 0.25, -0.22), Vector3(0.20, 0.42, 0.23), Color("#79543c"), palette)
			_add_box(pose, "LeftLeg", Vector3(-0.24, 0.25, 0.47), Vector3(0.20, 0.42, 0.23), Color("#79543c"), palette)
			_add_box(pose, "RightLeg", Vector3(0.24, 0.25, 0.47), Vector3(0.20, 0.42, 0.23), Color("#79543c"), palette)
			_add_box(pose, "Tail", Vector3(0.0, 0.62, 0.76), Vector3(0.18, 0.20, 0.48), Color("#79543c"), palette, Vector3(-22.0, 0.0, 0.0))
			_add_box(pose, "EarLeft", Vector3(-0.16, 1.00, -0.50), Vector3(0.14, 0.30, 0.16), Color("#79543c"), palette, Vector3(0.0, 0.0, -12.0))
			_add_box(pose, "EarRight", Vector3(0.16, 1.00, -0.50), Vector3(0.14, 0.30, 0.16), Color("#79543c"), palette, Vector3(0.0, 0.0, 12.0))
			_add_eyes(pose, palette, 0.76, -0.76, Color("#211c1a"))
			_set_head_anchor(visual, 1.34, Vector3(0.0, 1.34, -0.53))
		"poison_spider":
			_add_box(pose, "Torso", Vector3(0.0, 0.57, 0.16), Vector3(0.84, 0.66, 0.78), Color("#633b78"), palette)
			_add_box(pose, "Head", Vector3(0.0, 0.82, -0.42), Vector3(0.49, 0.46, 0.44), Color("#805095"), palette)
			_add_eyes(pose, palette, 0.88, -0.65, Color("#c7e950"))
			var named_legs := {"-1_0": "LeftArm", "1_0": "RightArm", "-1_1": "LeftLeg", "1_1": "RightLeg"}
			for side in [-1.0, 1.0]:
				for leg_index in range(4):
					var z_offset := -0.40 + float(leg_index) * 0.34
					var angle := 30.0 if side < 0.0 else -30.0
					var leg_name_key := "%d_%d" % [int(side), leg_index]
					var leg_name := str(named_legs.get(leg_name_key, "SpiderLeg%d_%d" % [int(side), leg_index]))
					_add_box(pose, leg_name, Vector3(side * (0.52 + float(leg_index % 2) * 0.04), 0.48, z_offset), Vector3(0.76, 0.10, 0.12), Color("#493354"), palette, Vector3(0.0, 0.0, angle * side))
			_set_head_anchor(visual, 1.28, Vector3(0.0, 1.28, -0.42))
		"forest_caster":
			_build_humanoid(pose, palette, Color("#385276"), Color("#273b5b"), Color("#9a9c5a"), Color("#cdb49b"), Color("#263448"), false)
			_add_pointed_hat(pose, palette, Color("#425b7b"), Color("#aeb37a"))
			_add_staff(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#514636"), Color("#9aa658"), Color("#94b9d4"))
			_set_head_anchor(visual, 2.14)
		"forest_guardian":
			_add_box(pose, "Torso", Vector3(0.0, 1.10, 0.0), Vector3(1.30, 1.48, 1.04), Color("#6f6a54"), palette)
			_add_box(pose, "Head", Vector3(0.0, 2.05, -0.05), Vector3(0.82, 0.66, 0.80), Color("#7c775c"), palette)
			_add_box(pose, "LeftArm", Vector3(-0.78, 1.18, 0.0), Vector3(0.36, 1.12, 0.50), Color("#625d4d"), palette, Vector3(0.0, 0.0, -6.0))
			_add_box(pose, "RightArm", Vector3(0.78, 1.18, 0.0), Vector3(0.36, 1.12, 0.50), Color("#625d4d"), palette, Vector3(0.0, 0.0, 6.0))
			_add_box(pose, "RootBandLeft", Vector3(-0.80, 0.86, -0.24), Vector3(0.22, 0.28, 0.08), Color("#7b5a37"), palette)
			_add_box(pose, "RootBandRight", Vector3(0.80, 1.34, -0.24), Vector3(0.22, 0.28, 0.08), Color("#7b5a37"), palette)
			_add_box(pose, "LeftLeg", Vector3(-0.34, 0.34, 0.04), Vector3(0.42, 0.68, 0.50), Color("#534f43"), palette)
			_add_box(pose, "RightLeg", Vector3(0.34, 0.34, 0.04), Vector3(0.42, 0.68, 0.50), Color("#534f43"), palette)
			_add_box(pose, "MossCrown", Vector3(0.0, 2.43, 0.02), Vector3(0.92, 0.18, 0.84), Color("#3d7846"), palette)
			_add_box(pose, "RootTrim", Vector3(0.0, 0.70, -0.55), Vector3(0.72, 0.20, 0.06), Color("#4d7750"), palette)
			_set_head_anchor(visual, 2.72)
			_add_staff(visual.get_node("ModelPose/WeaponAnchor"), palette, Color("#5b553d"), Color("#5e8a4d"), Color("#a0c678"))
		_:
			_build_humanoid(pose, palette, Color("#9b3226"), Color("#6a241d"), Color("#d4b257"), Color("#b77b5a"), Color("#352a25"), false)
	visual.set_meta("visual_materials", palette.values())
	return visual


static func _create_visual_root(actor: CharacterBody3D, archetype: String) -> Node3D:
	var visual := Node3D.new()
	visual.name = "ProfessionBody"
	visual.set_meta("visual_archetype", archetype)
	var pose := Node3D.new()
	pose.name = "ModelPose"
	visual.add_child(pose)
	var head := Node3D.new()
	head.name = "HeadAnchor"
	head.position = Vector3(0.0, 1.82, 0.0)
	pose.add_child(head)
	var weapon := Node3D.new()
	weapon.name = "WeaponAnchor"
	weapon.position = Vector3(0.48, 0.82, -0.02)
	pose.add_child(weapon)
	var offhand := Node3D.new()
	offhand.name = "OffhandAnchor"
	offhand.position = Vector3(-0.50, 0.82, 0.0)
	pose.add_child(offhand)
	actor.add_child(visual)
	return visual


static func _party_archetype(role: String) -> String:
	match role:
		"player": return "healer"
		"tank": return "tank"
		"melee_dps": return "melee_dps"
		"magic_dps": return "mage"
		"training_enemy": return "training_enemy"
		_: return "fallback"


static func _build_humanoid(pose: Node3D, palette: Dictionary, robe: Color, inner: Color, trim: Color, skin: Color, hair: Color, hooded: bool) -> void:
	_add_box(pose, "LeftLeg", Vector3(-0.17, 0.22, 0.0), Vector3(0.24, 0.42, 0.28), inner, palette)
	_add_box(pose, "RightLeg", Vector3(0.17, 0.22, 0.0), Vector3(0.24, 0.42, 0.28), inner, palette)
	_add_box(pose, "LeftBoot", Vector3(-0.17, 0.07, -0.08), Vector3(0.27, 0.12, 0.40), hair, palette)
	_add_box(pose, "RightBoot", Vector3(0.17, 0.07, -0.08), Vector3(0.27, 0.12, 0.40), hair, palette)
	_add_box(pose, "Torso", Vector3(0.0, 0.88, 0.0), Vector3(0.56, 0.70, 0.38), robe, palette)
	_add_box(pose, "RobeSkirt", Vector3(0.0, 0.48, 0.0), Vector3(0.68, 0.50, 0.44), robe, palette)
	_add_box(pose, "ChestTrim", Vector3(0.0, 0.93, -0.198), Vector3(0.10, 0.58, 0.025), trim, palette)
	_add_box(pose, "Belt", Vector3(0.0, 0.63, -0.228), Vector3(0.58, 0.10, 0.035), trim, palette)
	_add_box(pose, "LeftArm", Vector3(-0.39, 0.98, 0.0), Vector3(0.22, 0.54, 0.28), robe, palette)
	_add_box(pose, "RightArm", Vector3(0.39, 0.98, 0.0), Vector3(0.22, 0.54, 0.28), robe, palette)
	_add_box(pose, "LeftGlove", Vector3(-0.40, 0.67, -0.02), Vector3(0.22, 0.18, 0.24), skin, palette)
	_add_box(pose, "RightGlove", Vector3(0.40, 0.67, -0.02), Vector3(0.22, 0.18, 0.24), skin, palette)
	_add_box(pose, "Head", Vector3(0.0, 1.45, -0.015), Vector3(0.43, 0.43, 0.39), skin, palette)
	_add_eyes(pose, palette, 1.47, -0.217, Color("#29232b"))
	if hooded:
		_add_box(pose, "Hood", Vector3(0.0, 1.63, 0.07), Vector3(0.53, 0.22, 0.44), robe, palette)
	else:
		_add_hair(pose, palette, hair)
		_add_box(pose, "ShoulderTrimLeft", Vector3(-0.34, 1.28, 0.0), Vector3(0.28, 0.18, 0.40), trim, palette)
		_add_box(pose, "ShoulderTrimRight", Vector3(0.34, 1.28, 0.0), Vector3(0.28, 0.18, 0.40), trim, palette)


static func _add_hair(pose: Node3D, palette: Dictionary, color: Color) -> void:
	_add_box(pose, "Hair", Vector3(0.0, 1.68, 0.04), Vector3(0.46, 0.16, 0.43), color, palette)
	_add_box(pose, "HairBack", Vector3(0.0, 1.49, 0.18), Vector3(0.37, 0.30, 0.15), color, palette)


static func _add_pointed_hat(pose: Node3D, palette: Dictionary, color: Color, trim: Color) -> void:
	_add_cylinder(pose, "PointedHat", Vector3(0.0, 1.86, 0.02), 0.0, 0.29, 0.42, color, palette, 6)
	_add_cylinder(pose, "HatBrim", Vector3(0.0, 1.66, 0.02), 0.28, 0.28, 0.08, trim, palette, 8)


static func _add_eyes(pose: Node3D, palette: Dictionary, y: float, z: float, color: Color) -> void:
	_add_box(pose, "EyeLeft", Vector3(-0.095, y, z), Vector3(0.055, 0.06, 0.025), color, palette)
	_add_box(pose, "EyeRight", Vector3(0.095, y, z), Vector3(0.055, 0.06, 0.025), color, palette)


static func _set_head_anchor(visual: Node3D, height: float, anchor_position: Vector3 = Vector3.ZERO) -> void:
	var anchor := visual.get_node("ModelPose/HeadAnchor") as Node3D
	anchor.position = Vector3(anchor_position.x, height, anchor_position.z)


static func _add_helmet(pose: Node3D, palette: Dictionary, steel: Color, trim: Color) -> void:
	_add_box(pose, "HelmetCap", Vector3(0.0, 1.67, 0.035), Vector3(0.48, 0.15, 0.45), steel, palette)
	_add_box(pose, "HelmetBrow", Vector3(0.0, 1.55, -0.19), Vector3(0.48, 0.09, 0.08), trim, palette)
	_add_box(pose, "HelmetCheekLeft", Vector3(-0.21, 1.43, -0.06), Vector3(0.08, 0.22, 0.27), steel, palette)
	_add_box(pose, "HelmetCheekRight", Vector3(0.21, 1.43, -0.06), Vector3(0.08, 0.22, 0.27), steel, palette)


static func _add_staff(anchor: Node3D, palette: Dictionary, wood: Color, metal: Color, gem: Color) -> void:
	_add_cylinder(anchor, "Staff", Vector3(0.0, 0.48, 0.0), 0.045, 0.045, 1.18, wood, palette, 6)
	_add_box(anchor, "StaffGrip", Vector3(0.0, 0.38, -0.005), Vector3(0.12, 0.26, 0.12), metal, palette)
	_add_sphere(anchor, "StaffGem", Vector3(0.0, 1.12, 0.0), 0.17, gem, palette)


static func _add_sword(anchor: Node3D, palette: Dictionary, blade: Color, hilt: Color) -> void:
	_add_box(anchor, "Blade", Vector3(0.0, 0.55, 0.0), Vector3(0.12, 0.86, 0.06), blade, palette)
	_add_box(anchor, "BladeGuard", Vector3(0.0, 0.12, 0.0), Vector3(0.34, 0.10, 0.13), hilt, palette)
	_add_box(anchor, "BladeGrip", Vector3(0.0, -0.04, 0.0), Vector3(0.11, 0.24, 0.11), hilt, palette)


static func _add_shield(anchor: Node3D, palette: Dictionary, face: Color, trim: Color) -> void:
	_add_box(anchor, "Shield", Vector3(0.0, 0.20, 0.0), Vector3(0.52, 0.78, 0.13), face, palette)
	_add_box(anchor, "ShieldRim", Vector3(0.0, 0.20, -0.075), Vector3(0.40, 0.64, 0.035), trim, palette)
	_add_box(anchor, "ShieldCenter", Vector3(0.0, 0.20, -0.10), Vector3(0.10, 0.48, 0.035), trim, palette)


static func _add_box(parent: Node3D, name: String, position: Vector3, size: Vector3, color: Color, palette: Dictionary, rotation_degrees: Vector3 = Vector3.ZERO) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.name = name
	instance.position = position
	instance.rotation_degrees = rotation_degrees
	var mesh := BoxMesh.new()
	mesh.size = size
	instance.mesh = mesh
	instance.material_override = _material(palette, color)
	parent.add_child(instance)
	return instance


static func _add_cylinder(parent: Node3D, name: String, position: Vector3, top_radius: float, bottom_radius: float, height: float, color: Color, palette: Dictionary, radial_segments: int) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.name = name
	instance.position = position
	var mesh := CylinderMesh.new()
	mesh.top_radius = top_radius
	mesh.bottom_radius = bottom_radius
	mesh.height = height
	mesh.radial_segments = radial_segments
	instance.mesh = mesh
	instance.material_override = _material(palette, color)
	parent.add_child(instance)
	return instance


static func _add_sphere(parent: Node3D, name: String, position: Vector3, radius: float, color: Color, palette: Dictionary) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.name = name
	instance.position = position
	var mesh := SphereMesh.new()
	mesh.radius = radius
	mesh.height = radius * 2.0
	mesh.radial_segments = 8
	mesh.rings = 4
	instance.mesh = mesh
	instance.material_override = _material(palette, color)
	parent.add_child(instance)
	return instance


static func _material(palette: Dictionary, color: Color) -> StandardMaterial3D:
	var key := color.to_html(true)
	if palette.has(key):
		return palette[key] as StandardMaterial3D
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = 0.84
	material.metallic = 0.12 if color.get_luminance() < 0.45 else 0.0
	palette[key] = material
	return material
