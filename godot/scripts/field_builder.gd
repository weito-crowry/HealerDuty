extends RefCounted
class_name FieldBuilder

const CAMERA_TARGET_HEIGHT := 0.75
const CAMERA_OFFSET := Vector3(0.0, 24.0, 24.0)

const WORLD_SIZE := 64.0
const NAVIGATION_SOURCE_GROUP := &"navigation_mesh_source_group"


static func build(root: Node3D) -> NavigationRegion3D:
	_add_lighting(root)
	_add_ground(root)
	_add_grass_patches(root)
	_add_paths(root)
	_add_forest_obstacles(root)
	_add_ruins(root)
	_add_field_zones(root)
	_add_boundary(root)

	var navigation_mesh := NavigationMesh.new()
	navigation_mesh.geometry_parsed_geometry_type = NavigationMesh.PARSED_GEOMETRY_STATIC_COLLIDERS
	navigation_mesh.geometry_source_geometry_mode = NavigationMesh.SOURCE_GEOMETRY_GROUPS_EXPLICIT
	navigation_mesh.geometry_source_group_name = NAVIGATION_SOURCE_GROUP
	navigation_mesh.agent_radius = 0.75
	navigation_mesh.agent_height = 1.8
	navigation_mesh.agent_max_climb = 0.2
	navigation_mesh.agent_max_slope = 35.0
	navigation_mesh.cell_size = 0.25
	navigation_mesh.cell_height = 0.1
	navigation_mesh.filter_ledge_spans = true
	navigation_mesh.filter_walkable_low_height_spans = true
	var source_geometry := NavigationMeshSourceGeometryData3D.new()
	NavigationServer3D.parse_source_geometry_data(navigation_mesh, source_geometry, root)
	NavigationServer3D.bake_from_source_geometry_data(navigation_mesh, source_geometry)

	var region := NavigationRegion3D.new()
	region.name = "NavigationRegion3D"
	region.navigation_mesh = navigation_mesh
	root.add_child(region)
	return region


static func create_party_member(root: Node3D, role: String, spawn_position: Vector3) -> CharacterBody3D:
	var actor := CharacterBody3D.new()
	actor.name = _role_node_name(role)
	actor.position = spawn_position
	actor.collision_layer = 2
	actor.collision_mask = 1
	actor.floor_snap_length = 0.2
	actor.safe_margin = 0.02

	var collision := CollisionShape3D.new()
	collision.name = "CollisionShape3D"
	var body_shape := BoxShape3D.new()
	body_shape.size = Vector3(0.72, 1.72, 0.72)
	collision.shape = body_shape
	collision.position.y = 0.86
	actor.add_child(collision)

	var body_mesh := MeshInstance3D.new()
	body_mesh.name = "ProfessionBody"
	var material := StandardMaterial3D.new()
	material.roughness = 0.82
	match role:
		"player":
			var mesh := BoxMesh.new()
			mesh.size = Vector3(0.64, 1.45, 0.64)
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.22, 0.68, 0.82)
		"tank":
			var mesh := BoxMesh.new()
			mesh.size = Vector3(0.92, 1.38, 0.88)
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.82, 0.32, 0.25)
		"melee_dps":
			var mesh := CapsuleMesh.new()
			mesh.radius = 0.34
			mesh.height = 1.48
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.92, 0.62, 0.2)
		"magic_dps":
			var mesh := CylinderMesh.new()
			mesh.top_radius = 0.16
			mesh.bottom_radius = 0.42
			mesh.height = 1.42
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.62, 0.4, 0.9)
		"training_enemy":
			var mesh := CapsuleMesh.new()
			mesh.radius = 0.46
			mesh.height = 1.5
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.78, 0.16, 0.12)
		_:
			var mesh := BoxMesh.new()
			mesh.size = Vector3(0.65, 1.4, 0.65)
			body_mesh.mesh = mesh
			material.albedo_color = Color(0.8, 0.8, 0.8)
	body_mesh.material_override = material
	body_mesh.position.y = 0.84
	actor.add_child(body_mesh)

	if role == "tank":
		_add_actor_detail(actor, "Shield", Vector3(0.55, 0.88, -0.02), Vector3(0.22, 0.86, 0.9), Color(0.94, 0.78, 0.68))
	elif role == "melee_dps":
		_add_actor_detail(actor, "Blade", Vector3(0.5, 0.92, -0.08), Vector3(0.12, 1.0, 0.16), Color(0.95, 0.88, 0.56))
	elif role == "magic_dps":
		_add_actor_detail(actor, "Staff", Vector3(0.5, 0.88, -0.08), Vector3(0.12, 1.56, 0.12), Color(0.83, 0.75, 1.0))

	var role_label := Label3D.new()
	role_label.name = "RoleLabel"
	role_label.text = _role_text(role)
	role_label.position.y = 2.05
	role_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	role_label.font_size = 30
	role_label.outline_size = 5
	role_label.modulate = Color(0.96, 0.98, 1.0)
	actor.add_child(role_label)
	if role != "player":
		var navigation_agent := NavigationAgent3D.new()
		navigation_agent.name = "NavigationAgent3D"
		navigation_agent.radius = 0.52
		navigation_agent.height = 1.7
		navigation_agent.max_speed = 5.5
		navigation_agent.path_desired_distance = 0.35
		navigation_agent.path_max_distance = 4.0
		navigation_agent.target_desired_distance = 1.0
		actor.add_child(navigation_agent)
	root.add_child(actor)
	return actor


static func create_monster(
	root: Node3D,
	entity_id: int,
	appearance_key: String,
	display_name: String,
	spawn_position: Vector3,
	movement_speed: float
) -> CharacterBody3D:
	var actor := CharacterBody3D.new()
	actor.name = "Monster_%d" % entity_id
	actor.position = spawn_position
	actor.collision_layer = 2
	actor.collision_mask = 1
	actor.floor_snap_length = 0.2
	actor.safe_margin = 0.02
	actor.set_meta("entity_id", entity_id)
	actor.set_meta("role", "enemy")
	actor.set_meta("faction", "enemy")
	actor.set_meta("appearance_key", appearance_key)

	var collision := CollisionShape3D.new()
	collision.name = "CollisionShape3D"
	var body_shape := CapsuleShape3D.new()
	var body_radius := 0.42
	var body_height := 1.55
	if appearance_key == "forest_guardian":
		body_radius = 0.86
		body_height = 2.65
	body_shape.radius = body_radius
	body_shape.height = body_height
	collision.shape = body_shape
	collision.position.y = body_height * 0.5
	actor.add_child(collision)

	var mesh_instance := MeshInstance3D.new()
	mesh_instance.name = "ProfessionBody"
	var material := StandardMaterial3D.new()
	material.roughness = 0.82
	match appearance_key:
		"slime":
			var mesh := SphereMesh.new()
			mesh.radius = 0.55
			mesh.height = 1.0
			mesh_instance.mesh = mesh
			material.albedo_color = Color(0.24, 0.78, 0.48)
			mesh_instance.position.y = 0.48
		"forest_wolf":
			var mesh := CapsuleMesh.new()
			mesh.radius = 0.4
			mesh.height = 1.3
			mesh_instance.mesh = mesh
			mesh_instance.rotation_degrees.x = 90.0
			material.albedo_color = Color(0.46, 0.34, 0.25)
			mesh_instance.position.y = 0.55
		"poison_spider":
			var mesh := SphereMesh.new()
			mesh.radius = 0.43
			mesh.height = 0.75
			mesh_instance.mesh = mesh
			material.albedo_color = Color(0.48, 0.2, 0.63)
			mesh_instance.position.y = 0.52
		"forest_caster":
			var mesh := CylinderMesh.new()
			mesh.top_radius = 0.18
			mesh.bottom_radius = 0.4
			mesh.height = 1.38
			mesh_instance.mesh = mesh
			material.albedo_color = Color(0.37, 0.52, 0.76)
			mesh_instance.position.y = 0.72
		"forest_guardian":
			var mesh := BoxMesh.new()
			mesh.size = Vector3(1.75, 2.5, 1.75)
			mesh_instance.mesh = mesh
			material.albedo_color = Color(0.22, 0.42, 0.31)
			material.metallic = 0.18
			mesh_instance.position.y = 1.25
		_:
			var mesh := BoxMesh.new()
			mesh.size = Vector3(0.72, 1.3, 0.72)
			mesh_instance.mesh = mesh
			material.albedo_color = Color(0.7, 0.28, 0.2)
			mesh_instance.position.y = 0.68
	mesh_instance.material_override = material
	mesh_instance.set_meta("entity_id", entity_id)
	actor.add_child(mesh_instance)

	var label := Label3D.new()
	label.name = "RoleLabel"
	label.text = "%s #%d" % [display_name, entity_id]
	label.position.y = 2.95 if appearance_key == "forest_guardian" else 1.75
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.font_size = 25
	label.outline_size = 5
	label.modulate = Color(0.98, 0.96, 0.88)
	actor.add_child(label)

	var navigation_agent := NavigationAgent3D.new()
	navigation_agent.name = "NavigationAgent3D"
	navigation_agent.radius = body_radius + 0.04
	navigation_agent.height = body_height + 0.05
	navigation_agent.max_speed = movement_speed
	navigation_agent.path_desired_distance = 0.35
	navigation_agent.path_max_distance = 4.0
	navigation_agent.target_desired_distance = 1.0
	actor.add_child(navigation_agent)
	root.add_child(actor)
	return actor


static func create_camera(root: Node3D, follow_position: Vector3) -> Camera3D:
	var camera := Camera3D.new()
	camera.name = "Camera3D"
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 26.0
	var target := follow_position + Vector3.UP * CAMERA_TARGET_HEIGHT
	camera.position = target + CAMERA_OFFSET
	root.add_child(camera)
	camera.look_at(target, Vector3.UP)
	camera.current = true
	return camera


static func _add_lighting(root: Node3D) -> void:
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = Color(0.48, 0.68, 0.78)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.78, 0.84, 0.75)
	environment.ambient_light_energy = 0.72
	var world_environment := WorldEnvironment.new()
	world_environment.name = "WorldEnvironment"
	world_environment.environment = environment
	root.add_child(world_environment)

	var light := DirectionalLight3D.new()
	light.name = "KeyLight"
	light.rotation_degrees = Vector3(-53.0, -28.0, 0.0)
	light.light_energy = 1.15
	light.shadow_enabled = true
	root.add_child(light)


static func _add_ground(root: Node3D) -> void:
	_add_box_body(
		root,
		"Ground",
		Vector3(0.0, -0.2, 0.0),
		Vector3(WORLD_SIZE, 0.4, WORLD_SIZE),
		Color(0.28, 0.43, 0.24)
	)


static func _add_grass_patches(root: Node3D) -> void:
	var patches := [
		Vector3(-20.0, 0.012, -16.0), Vector3(-15.0, 0.012, 17.0),
		Vector3(-7.0, 0.012, -22.0), Vector3(13.0, 0.012, -19.0),
		Vector3(19.0, 0.012, 14.0), Vector3(9.0, 0.012, 23.0),
	]
	for index in range(patches.size()):
		_add_mesh_box(
			root,
			"GrassPatch%d" % index,
			patches[index],
			Vector3(8.0, 0.02, 6.0),
			Color(0.34 + (index % 2) * 0.035, 0.5, 0.27)
		)


static func _add_paths(root: Node3D) -> void:
	_add_mesh_box(root, "ForestPathNorthSouth", Vector3(0.0, 0.025, 0.0), Vector3(3.2, 0.03, 62.0), Color(0.55, 0.42, 0.27))
	_add_mesh_box(root, "ForestPathEastWest", Vector3(0.0, 0.027, 0.0), Vector3(62.0, 0.03, 3.2), Color(0.59, 0.46, 0.3))
	_add_mesh_box(root, "RuinFootpath", Vector3(8.0, 0.029, 0.0), Vector3(18.0, 0.03, 2.2), Color(0.5, 0.43, 0.34))


static func _add_forest_obstacles(root: Node3D) -> void:
	_add_tree(root, "OakNorthWest", Vector3(-13.0, 0.0, -12.0))
	_add_tree(root, "OakNorthEast", Vector3(13.0, 0.0, -12.0))
	_add_tree(root, "OakSouthWest", Vector3(-15.0, 0.0, 14.0))
	_add_tree(root, "OakSouthEast", Vector3(16.0, 0.0, 14.0))
	_add_tree(root, "OakWest", Vector3(-21.0, 0.0, 1.0))
	_add_tree(root, "OakEast", Vector3(22.0, 0.0, -1.0))
	_add_box_body(root, "RockClusterNorth", Vector3(-3.0, 0.75, -18.0), Vector3(3.6, 1.5, 2.2), Color(0.4, 0.43, 0.43))
	_add_box_body(root, "RockClusterEast", Vector3(18.0, 0.6, -18.0), Vector3(2.6, 1.2, 3.0), Color(0.46, 0.47, 0.43))
	_add_box_body(root, "RockClusterSouth", Vector3(3.0, 0.8, 21.0), Vector3(3.2, 1.6, 2.0), Color(0.42, 0.44, 0.45))


static func _add_ruins(root: Node3D) -> void:
	_add_box_body(root, "RuinWallMain", Vector3(2.4, 1.6, 0.0), Vector3(1.3, 3.2, 12.0), Color(0.52, 0.51, 0.45))
	_add_box_body(root, "RuinWallEast", Vector3(5.5, 1.35, 3.6), Vector3(6.0, 2.7, 1.2), Color(0.55, 0.52, 0.45))
	_add_box_body(root, "RuinPillarWest", Vector3(-1.0, 1.9, -7.0), Vector3(1.0, 3.8, 1.0), Color(0.58, 0.55, 0.47))
	_add_box_body(root, "RuinPillarEast", Vector3(7.8, 1.9, -7.0), Vector3(1.0, 3.8, 1.0), Color(0.58, 0.55, 0.47))


static func _add_field_zones(root: Node3D) -> void:
	_add_zone_marker(root, "SafeCampMarker", "安全なキャンプ", Vector3(0.0, 0.025, 0.0), Vector2(14.0, 14.0), Color(0.18, 0.64, 0.34, 0.18))
	_add_zone_marker(root, "GuardianAreaMarker", "守護者エリア", Vector3(0.0, 0.028, -24.0), Vector2(14.0, 14.0), Color(0.86, 0.32, 0.18, 0.18))


static func _add_zone_marker(root: Node3D, marker_name: String, label_text: String, center: Vector3, dimensions: Vector2, color: Color) -> void:
	var marker := Node3D.new()
	marker.name = marker_name
	marker.position = center
	var surface := MeshInstance3D.new()
	surface.name = "Surface"
	var box := BoxMesh.new()
	box.size = Vector3(dimensions.x, 0.035, dimensions.y)
	surface.mesh = box
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.depth_draw_mode = BaseMaterial3D.DEPTH_DRAW_DISABLED
	material.albedo_color = color
	surface.material_override = material
	marker.add_child(surface)
	var label := Label3D.new()
	label.name = "Label"
	label.text = label_text
	label.position.y = 0.24
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.font_size = 32
	label.outline_size = 6
	label.modulate = Color(0.95, 0.97, 0.9)
	marker.add_child(label)
	root.add_child(marker)


static func _add_boundary(root: Node3D) -> void:
	var edge := Color(0.31, 0.34, 0.32)
	_add_box_body(root, "BoundaryEast", Vector3(31.5, 2.0, 0.0), Vector3(1.0, 4.0, WORLD_SIZE), edge)
	_add_box_body(root, "BoundaryWest", Vector3(-31.5, 2.0, 0.0), Vector3(1.0, 4.0, WORLD_SIZE), edge)
	_add_box_body(root, "BoundaryNorth", Vector3(0.0, 2.0, -31.5), Vector3(WORLD_SIZE, 4.0, 1.0), edge)
	_add_box_body(root, "BoundarySouth", Vector3(0.0, 2.0, 31.5), Vector3(WORLD_SIZE, 4.0, 1.0), edge)


static func _add_tree(root: Node3D, name: String, position: Vector3) -> void:
	var tree := StaticBody3D.new()
	tree.name = name
	tree.position = position
	tree.add_to_group(NAVIGATION_SOURCE_GROUP)
	var collision := CollisionShape3D.new()
	var shape := BoxShape3D.new()
	shape.size = Vector3(2.25, 4.2, 2.25)
	collision.shape = shape
	collision.position.y = 2.1
	tree.add_child(collision)
	_add_actor_detail(tree, "Trunk", Vector3(0.0, 1.05, 0.0), Vector3(0.72, 2.1, 0.72), Color(0.34, 0.22, 0.13))
	_add_actor_detail(tree, "Canopy", Vector3(0.0, 3.15, 0.0), Vector3(2.8, 2.3, 2.8), Color(0.19, 0.43, 0.2))
	root.add_child(tree)


static func _add_box_body(root: Node3D, name: String, position: Vector3, size: Vector3, color: Color) -> StaticBody3D:
	var body := StaticBody3D.new()
	body.name = name
	body.position = position
	body.add_to_group(NAVIGATION_SOURCE_GROUP)
	var collision := CollisionShape3D.new()
	var shape := BoxShape3D.new()
	shape.size = size
	collision.shape = shape
	body.add_child(collision)
	_add_mesh_box(body, "Visual", Vector3.ZERO, size, color)
	root.add_child(body)
	return body


static func _add_mesh_box(parent: Node3D, name: String, position: Vector3, size: Vector3, color: Color) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = name
	visual.position = position
	var mesh := BoxMesh.new()
	mesh.size = size
	visual.mesh = mesh
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = 0.94
	visual.material_override = material
	parent.add_child(visual)
	return visual


static func _add_actor_detail(parent: Node3D, name: String, position: Vector3, size: Vector3, color: Color) -> void:
	_add_mesh_box(parent, name, position, size, color)


static func _role_text(role: String) -> String:
	match role:
		"player": return "HEALER"
		"tank": return "TANK"
		"melee_dps": return "MELEE"
		"magic_dps": return "MAGE"
		"training_enemy": return "TRAINING ENEMY"
		_: return role.to_upper()


static func _role_node_name(role: String) -> String:
	match role:
		"player": return "Player"
		"tank": return "Tank"
		"melee_dps": return "MeleeDPS"
		"magic_dps": return "MagicDPS"
		"training_enemy": return "TrainingEnemy"
		_: return role
