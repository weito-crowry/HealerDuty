extends RefCounted
class_name FieldBuilder

const CAMERA_TARGET_HEIGHT := 0.75
const CAMERA_OFFSET := Vector3(0.0, 24.0, 24.0)
const ActorVisualFactory = preload("res://scripts/actor_visual_factory.gd")
const ActorVisualAdapter = preload("res://scripts/actor_visual_adapter.gd")
const FieldEnvironmentVisuals = preload("res://scripts/field_environment_visuals.gd")

const WORLD_SIZE := 64.0
const NAVIGATION_SOURCE_GROUP := &"navigation_mesh_source_group"


static func build(root: Node3D) -> NavigationRegion3D:
	var visuals := FieldEnvironmentVisuals.new()
	visuals.add_lighting(root)
	_add_ground(root, visuals)
	_add_water_source(root)
	_add_grass_patches(root, visuals)
	_add_paths(root, visuals)
	_add_forest_obstacles(root, visuals)
	_add_ruins(root, visuals)
	_add_field_zones(root, visuals)
	_add_boundary(root, visuals)
	visuals.add_small_detail_batches(root)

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
	actor.set_meta("role", role)
	actor.set_meta("appearance_key", _party_appearance_key(role))

	var collision := CollisionShape3D.new()
	collision.name = "CollisionShape3D"
	var body_shape := BoxShape3D.new()
	body_shape.size = Vector3(0.72, 1.72, 0.72)
	collision.shape = body_shape
	collision.position.y = 0.86
	actor.add_child(collision)

	ActorVisualFactory.create_party_visual(actor, role)

	var role_label := Label3D.new()
	role_label.name = "RoleLabel"
	role_label.visible = false
	role_label.text = _role_text(role)
	role_label.position.y = 2.05
	role_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	role_label.font_size = 30
	role_label.outline_size = 5
	role_label.modulate = Color(0.96, 0.98, 1.0)
	actor.add_child(role_label)
	ActorVisualAdapter.initialize_actor(actor)
	var navigation_agent := NavigationAgent3D.new()
	navigation_agent.name = "NavigationAgent3D"
	navigation_agent.radius = 0.52
	navigation_agent.height = 1.7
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

	var profession_body := ActorVisualFactory.create_monster_visual(actor, appearance_key)
	profession_body.set_meta("entity_id", entity_id)

	var label := Label3D.new()
	label.name = "RoleLabel"
	label.visible = false
	label.text = "%s #%d" % [display_name, entity_id]
	label.position.y = 2.95 if appearance_key == "forest_guardian" else 1.75
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.font_size = 25
	label.outline_size = 5
	label.modulate = Color(0.98, 0.96, 0.88)
	actor.add_child(label)
	ActorVisualAdapter.initialize_actor(actor)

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


static func _add_ground(root: Node3D, visuals: RefCounted) -> void:
	var body := _add_box_body(
		root,
		"Ground",
		Vector3(0.0, -0.2, 0.0),
		Vector3(WORLD_SIZE, 0.4, WORLD_SIZE)
	)
	body.add_to_group("ground_surface")
	(visuals as FieldEnvironmentVisuals).add_ground_surface(body)


static func _add_water_source(root: Node3D) -> void:
	var water := Area3D.new()
	water.name = "BlessingPool"
	water.position = Vector3(6.0, 0.05, 10.0)
	water.collision_layer = 1
	water.collision_mask = 0
	water.monitoring = false
	water.monitorable = true
	water.add_to_group("water_terrain")
	var collision := CollisionShape3D.new()
	var shape := BoxShape3D.new()
	shape.size = Vector3(8.0, 0.1, 8.0)
	collision.shape = shape
	water.add_child(collision)
	root.add_child(water)

	var surface := MeshInstance3D.new()
	surface.name = "BlessingPoolSurface"
	surface.position = Vector3(6.0, 0.12, 10.0)
	var mesh := PlaneMesh.new()
	mesh.size = Vector2(8.0, 8.0)
	surface.mesh = mesh
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.18, 0.48, 0.74, 0.78)
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.roughness = 0.28
	surface.material_override = material
	root.add_child(surface)


static func _add_grass_patches(root: Node3D, visuals: RefCounted) -> void:
	var patches := [
		Vector3(-20.0, 0.012, -16.0), Vector3(-15.0, 0.012, 17.0),
		Vector3(-7.0, 0.012, -22.0), Vector3(13.0, 0.012, -19.0),
		Vector3(19.0, 0.012, 14.0), Vector3(9.0, 0.012, 23.0),
	]
	for index in range(patches.size()):
		(visuals as FieldEnvironmentVisuals).add_grass_patch(
			root,
			"GrassPatch%d" % index,
			patches[index],
			Vector3(8.0, 0.02, 6.0),
			Color(0.34 + (index % 2) * 0.035, 0.5, 0.27)
		)


static func _add_paths(root: Node3D, visuals: RefCounted) -> void:
	(visuals as FieldEnvironmentVisuals).add_path(root, "ForestPathNorthSouth", Vector3(0.0, 0.025, 0.0), Vector3(3.2, 0.03, 62.0), Color(0.55, 0.42, 0.27))
	(visuals as FieldEnvironmentVisuals).add_path(root, "ForestPathEastWest", Vector3(0.0, 0.027, 0.0), Vector3(62.0, 0.03, 3.2), Color(0.59, 0.46, 0.3))
	(visuals as FieldEnvironmentVisuals).add_path(root, "RuinFootpath", Vector3(8.0, 0.029, 0.0), Vector3(18.0, 0.03, 2.2), Color(0.5, 0.43, 0.34))


static func _add_forest_obstacles(root: Node3D, visuals: RefCounted) -> void:
	var environment_visuals := visuals as FieldEnvironmentVisuals
	_add_tree(root, "OakNorthWest", Vector3(-13.0, 0.0, -12.0), environment_visuals)
	_add_tree(root, "OakNorthEast", Vector3(13.0, 0.0, -12.0), environment_visuals)
	_add_tree(root, "OakSouthWest", Vector3(-15.0, 0.0, 14.0), environment_visuals)
	_add_tree(root, "OakSouthEast", Vector3(16.0, 0.0, 14.0), environment_visuals)
	_add_tree(root, "OakWest", Vector3(-21.0, 0.0, 1.0), environment_visuals)
	_add_tree(root, "OakEast", Vector3(22.0, 0.0, -1.0), environment_visuals)
	var rock_north := _add_box_body(root, "RockClusterNorth", Vector3(-3.0, 0.75, -18.0), Vector3(3.6, 1.5, 2.2))
	var rock_east := _add_box_body(root, "RockClusterEast", Vector3(18.0, 0.6, -18.0), Vector3(2.6, 1.2, 3.0))
	var rock_south := _add_box_body(root, "RockClusterSouth", Vector3(3.0, 0.8, 21.0), Vector3(3.2, 1.6, 2.0))
	environment_visuals.add_rock_cluster(rock_north, Vector3(3.6, 1.5, 2.2), Color("#777e7a"))
	environment_visuals.add_rock_cluster(rock_east, Vector3(2.6, 1.2, 3.0), Color("#84857a"))
	environment_visuals.add_rock_cluster(rock_south, Vector3(3.2, 1.6, 2.0), Color("#737b7d"))


static func _add_ruins(root: Node3D, visuals: RefCounted) -> void:
	var environment_visuals := visuals as FieldEnvironmentVisuals
	var wall_main := _add_box_body(root, "RuinWallMain", Vector3(2.4, 1.6, 0.0), Vector3(1.3, 3.2, 12.0))
	var wall_east := _add_box_body(root, "RuinWallEast", Vector3(5.5, 1.35, 3.6), Vector3(6.0, 2.7, 1.2))
	var pillar_west := _add_box_body(root, "RuinPillarWest", Vector3(-1.0, 1.9, -7.0), Vector3(1.0, 3.8, 1.0))
	var pillar_east := _add_box_body(root, "RuinPillarEast", Vector3(7.8, 1.9, -7.0), Vector3(1.0, 3.8, 1.0))
	environment_visuals.add_ruin_visual(wall_main, Vector3(1.3, 3.2, 12.0), Color("#7c7c72"))
	environment_visuals.add_ruin_visual(wall_east, Vector3(6.0, 2.7, 1.2), Color("#858276"))
	environment_visuals.add_ruin_visual(pillar_west, Vector3(1.0, 3.8, 1.0), Color("#898477"))
	environment_visuals.add_ruin_visual(pillar_east, Vector3(1.0, 3.8, 1.0), Color("#898477"))


static func _add_field_zones(root: Node3D, visuals: RefCounted) -> void:
	var environment_visuals := visuals as FieldEnvironmentVisuals
	environment_visuals.add_zone_marker(root, "SafeCampMarker", "安全なキャンプ", Vector3(0.0, 0.025, 0.0), Vector2(14.0, 14.0), Color(0.18, 0.64, 0.34, 0.18))
	environment_visuals.add_zone_marker(root, "GuardianAreaMarker", "守護者エリア", Vector3(0.0, 0.028, -24.0), Vector2(14.0, 14.0), Color(0.86, 0.32, 0.18, 0.18))


static func _add_boundary(root: Node3D, visuals: RefCounted) -> void:
	var edge := Color(0.31, 0.34, 0.32)
	var environment_visuals := visuals as FieldEnvironmentVisuals
	var east := _add_box_body(root, "BoundaryEast", Vector3(31.5, 2.0, 0.0), Vector3(1.0, 4.0, WORLD_SIZE))
	var west := _add_box_body(root, "BoundaryWest", Vector3(-31.5, 2.0, 0.0), Vector3(1.0, 4.0, WORLD_SIZE))
	var north := _add_box_body(root, "BoundaryNorth", Vector3(0.0, 2.0, -31.5), Vector3(WORLD_SIZE, 4.0, 1.0))
	var south := _add_box_body(root, "BoundarySouth", Vector3(0.0, 2.0, 31.5), Vector3(WORLD_SIZE, 4.0, 1.0))
	environment_visuals.add_solid_box_visual(east, "Visual", Vector3(1.0, 4.0, WORLD_SIZE), edge)
	environment_visuals.add_solid_box_visual(west, "Visual", Vector3(1.0, 4.0, WORLD_SIZE), edge)
	environment_visuals.add_solid_box_visual(north, "Visual", Vector3(WORLD_SIZE, 4.0, 1.0), edge)
	environment_visuals.add_solid_box_visual(south, "Visual", Vector3(WORLD_SIZE, 4.0, 1.0), edge)


static func _add_tree(root: Node3D, name: String, position: Vector3, visuals: RefCounted) -> void:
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
	(visuals as FieldEnvironmentVisuals).add_tree_visual(tree)
	root.add_child(tree)


static func _add_box_body(root: Node3D, name: String, position: Vector3, size: Vector3) -> StaticBody3D:
	var body := StaticBody3D.new()
	body.name = name
	body.position = position
	body.add_to_group(NAVIGATION_SOURCE_GROUP)
	var collision := CollisionShape3D.new()
	var shape := BoxShape3D.new()
	shape.size = size
	collision.shape = shape
	body.add_child(collision)
	root.add_child(body)
	return body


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


static func _party_appearance_key(role: String) -> String:
	match role:
		"player": return "healer"
		"tank": return "tank"
		"melee_dps": return "melee_dps"
		"magic_dps": return "mage"
		"training_enemy": return "training_enemy"
		_: return "fallback"
