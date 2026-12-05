extends SceneTree

const FieldEnvironmentVisuals = preload("res://scripts/field_environment_visuals.gd")
const MAX_FRAMES := 900
const NAVIGATION_SOURCE_GROUP := "navigation_mesh_source_group"
const VISUAL_GROUP := "field_environment_visual"
const EXPECTED_STATIC_BODIES := {
	"Ground": [Vector3(0.0, -0.2, 0.0), Vector3(64.0, 0.4, 64.0), Vector3.ZERO],
	"OakNorthWest": [Vector3(-13.0, 0.0, -12.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"OakNorthEast": [Vector3(13.0, 0.0, -12.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"OakSouthWest": [Vector3(-15.0, 0.0, 14.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"OakSouthEast": [Vector3(16.0, 0.0, 14.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"OakWest": [Vector3(-21.0, 0.0, 1.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"OakEast": [Vector3(22.0, 0.0, -1.0), Vector3(2.25, 4.2, 2.25), Vector3(0.0, 2.1, 0.0)],
	"RockClusterNorth": [Vector3(-3.0, 0.75, -18.0), Vector3(3.6, 1.5, 2.2), Vector3.ZERO],
	"RockClusterEast": [Vector3(18.0, 0.6, -18.0), Vector3(2.6, 1.2, 3.0), Vector3.ZERO],
	"RockClusterSouth": [Vector3(3.0, 0.8, 21.0), Vector3(3.2, 1.6, 2.0), Vector3.ZERO],
	"RuinWallMain": [Vector3(2.4, 1.6, 0.0), Vector3(1.3, 3.2, 12.0), Vector3.ZERO],
	"RuinWallEast": [Vector3(5.5, 1.35, 3.6), Vector3(6.0, 2.7, 1.2), Vector3.ZERO],
	"RuinPillarWest": [Vector3(-1.0, 1.9, -7.0), Vector3(1.0, 3.8, 1.0), Vector3.ZERO],
	"RuinPillarEast": [Vector3(7.8, 1.9, -7.0), Vector3(1.0, 3.8, 1.0), Vector3.ZERO],
	"BoundaryEast": [Vector3(31.5, 2.0, 0.0), Vector3(1.0, 4.0, 64.0), Vector3.ZERO],
	"BoundaryWest": [Vector3(-31.5, 2.0, 0.0), Vector3(1.0, 4.0, 64.0), Vector3.ZERO],
	"BoundaryNorth": [Vector3(0.0, 2.0, -31.5), Vector3(64.0, 4.0, 1.0), Vector3.ZERO],
	"BoundarySouth": [Vector3(0.0, 2.0, 31.5), Vector3(64.0, 4.0, 1.0), Vector3.ZERO],
}
const EXPECTED_PATCHES := {
	"GrassPatch0": [Vector3(-20.0, 0.012, -16.0), Vector3(8.0, 0.02, 6.0)],
	"GrassPatch1": [Vector3(-15.0, 0.012, 17.0), Vector3(8.0, 0.02, 6.0)],
	"GrassPatch2": [Vector3(-7.0, 0.012, -22.0), Vector3(8.0, 0.02, 6.0)],
	"GrassPatch3": [Vector3(13.0, 0.012, -19.0), Vector3(8.0, 0.02, 6.0)],
	"GrassPatch4": [Vector3(19.0, 0.012, 14.0), Vector3(8.0, 0.02, 6.0)],
	"GrassPatch5": [Vector3(9.0, 0.012, 23.0), Vector3(8.0, 0.02, 6.0)],
	"ForestPathNorthSouth": [Vector3(0.0, 0.025, 0.0), Vector3(3.2, 0.03, 62.0)],
	"ForestPathEastWest": [Vector3(0.0, 0.027, 0.0), Vector3(62.0, 0.03, 3.2)],
	"RuinFootpath": [Vector3(8.0, 0.029, 0.0), Vector3(18.0, 0.03, 2.2)],
}

var verification_finished := false


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8I-B verification exceeded %d physics frames" % MAX_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("PHASE8IB_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(8):
		await physics_frame
	if not _verify_static_layout_and_navigation(main):
		_finish(1)
		return
	if not _verify_surface_cull_modes(main):
		_finish(1)
		return
	var ground := main.get_node_or_null("Ground") as StaticBody3D
	var ground_visual := main.get_node_or_null("Ground/Visual") as MeshInstance3D
	if ground == null or ground_visual == null:
		_fail("the existing Ground static collider and named visual must remain available")
		_finish(1)
		return
	if not ground_visual.mesh is ArrayMesh:
		_fail("Ground/Visual should use a vertex-colored field mesh for deterministic surface variation")
		_finish(1)
		return
	if not _verify_ground_mesh(ground_visual):
		_finish(1)
		return
	if not _verify_named_paths_and_patches(main):
		_finish(1)
		return
	var grass := main.get_node_or_null("FieldDecorations/FieldGrassTufts") as MultiMeshInstance3D
	var pebbles := main.get_node_or_null("FieldDecorations/FieldPebbles") as MultiMeshInstance3D
	if grass == null or pebbles == null:
		_fail("low grass and pebble decoration should be batched as non-colliding MultiMeshes")
		_finish(1)
		return
	if not _verify_decorative_batches(main, grass, pebbles):
		_finish(1)
		return
	if not _verify_tree_rock_and_ruin_visuals(main):
		_finish(1)
		return
	if not _verify_lighting_and_zones(main):
		_finish(1)
		return
	var metrics := _environment_metrics(main)
	print("PHASE8IB_VERIFY_OK static_bodies=%d nav_sources=%d grass=%d pebbles=%d visual_nodes=%d unique_meshes=%d materials=%d multimeshes=%d" % [metrics.static_bodies, metrics.nav_sources, grass.multimesh.instance_count, pebbles.multimesh.instance_count, metrics.visual_nodes, metrics.unique_meshes, metrics.materials, metrics.multimeshes])
	_finish(0)


func _verify_surface_cull_modes(main: Node) -> bool:
	var ground := main.get_node_or_null("Ground/Visual") as MeshInstance3D
	var rock := main.get_node_or_null("RockClusterNorth/RockVisuals/Boulder0") as MeshInstance3D
	var stone := main.get_node_or_null("RuinWallMain/Stonework") as MeshInstance3D
	var grass := main.get_node_or_null("FieldDecorations/FieldGrassTufts") as MultiMeshInstance3D
	var ground_material := ground.material_override as StandardMaterial3D if ground != null else null
	var rock_material := rock.material_override as StandardMaterial3D if rock != null else null
	var stone_material := stone.material_override as StandardMaterial3D if stone != null else null
	var grass_material := grass.material_override as StandardMaterial3D if grass != null else null
	if ground_material == null or rock_material == null or stone_material == null or grass_material == null:
		return _fail("ground, rock, stonework, and grass should have explicit standard materials")
	print("PHASE8IB_CULL_MODES ground=%d rock=%d stonework=%d grass=%d" % [ground_material.cull_mode, rock_material.cull_mode, stone_material.cull_mode, grass_material.cull_mode])
	if ground_material.cull_mode != BaseMaterial3D.CULL_BACK or rock_material.cull_mode != BaseMaterial3D.CULL_BACK or stone_material.cull_mode != BaseMaterial3D.CULL_BACK:
		return _fail("ground, rock, and stonework should use CULL_BACK; only grass should be double-sided")
	if grass_material.cull_mode != BaseMaterial3D.CULL_DISABLED:
		return _fail("grass blade material should keep its intentionally double-sided CULL_DISABLED mode")
	return true


func _verify_static_layout_and_navigation(main: Node) -> bool:
	var bodies := main.find_children("*", "StaticBody3D", true, false)
	if bodies.size() != EXPECTED_STATIC_BODIES.size():
		return _fail("the field must retain exactly %d existing StaticBody3D obstacles, got %d" % [EXPECTED_STATIC_BODIES.size(), bodies.size()])
	var source_count := 0
	for body_name in EXPECTED_STATIC_BODIES:
		var body := main.get_node_or_null(str(body_name)) as StaticBody3D
		var expected: Array = EXPECTED_STATIC_BODIES[body_name]
		if body == null or not body.position.is_equal_approx(expected[0]):
			return _fail("existing static body position/name changed: %s" % str(body_name))
		if body.collision_layer != 1 or body.collision_mask != 1 or body.get_child_count() < 1:
			return _fail("existing static collision layer/mask or collision child changed: %s" % str(body_name))
		var colliders := body.find_children("*", "CollisionShape3D", true, false)
		var collision := colliders[0] as CollisionShape3D if colliders.size() == 1 else null
		var shape := collision.shape as BoxShape3D if collision != null else null
		if shape == null or not shape.size.is_equal_approx(expected[1]) or not collision.position.is_equal_approx(expected[2]):
			return _fail("existing static collider dimensions/local position or collider count changed: %s" % str(body_name))
		if not body.is_in_group(NAVIGATION_SOURCE_GROUP):
			return _fail("existing static collider was removed from the explicit navigation source group: %s" % str(body_name))
		source_count += 1
	var nav_region := main.get_node_or_null("NavigationRegion3D") as NavigationRegion3D
	var nav := nav_region.navigation_mesh if nav_region != null else null
	if nav == null or nav.geometry_parsed_geometry_type != NavigationMesh.PARSED_GEOMETRY_STATIC_COLLIDERS:
		return _fail("navigation must continue baking static colliders only")
	if nav.geometry_source_geometry_mode != NavigationMesh.SOURCE_GEOMETRY_GROUPS_EXPLICIT or nav.geometry_source_group_name != NAVIGATION_SOURCE_GROUP:
		return _fail("navigation source group mode/name changed")
	if not is_equal_approx(nav.agent_radius, 0.75) or not is_equal_approx(nav.agent_height, 1.8) or not is_equal_approx(nav.agent_max_climb, 0.2) or not is_equal_approx(nav.agent_max_slope, 35.0):
		return _fail("navigation agent or slope/climb settings changed")
	if not is_equal_approx(nav.cell_size, 0.25) or not is_equal_approx(nav.cell_height, 0.1) or not nav.filter_ledge_spans or not nav.filter_walkable_low_height_spans:
		return _fail("navigation bake resolution/filter settings changed")
	if source_count != EXPECTED_STATIC_BODIES.size():
		return _fail("all and only the existing static bodies should remain navigation sources")
	if main.get_tree().get_nodes_in_group(NAVIGATION_SOURCE_GROUP).size() != EXPECTED_STATIC_BODIES.size():
		return _fail("decorative visuals must not be added to the navigation source group")
	return true


func _verify_ground_mesh(ground_visual: MeshInstance3D) -> bool:
	var mesh := ground_visual.mesh as ArrayMesh
	if mesh == null or mesh.get_surface_count() != 1:
		return _fail("Ground/Visual should use one deterministic vertex-colored surface mesh")
	var arrays := mesh.surface_get_arrays(0)
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var colors: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
	if vertices.size() < 1000 or colors.size() != vertices.size():
		return _fail("ground variation should use a dense, single-draw vertex color grid")
	var minimum_y := INF
	var maximum_y := -INF
	var distinct_colors: Dictionary = {}
	for index in range(vertices.size()):
		minimum_y = minf(minimum_y, vertices[index].y)
		maximum_y = maxf(maximum_y, vertices[index].y)
		distinct_colors[colors[index].to_html(true)] = true
	var mesh_normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	if mesh_normals.size() != vertices.size():
		return _fail("ground normals should be supplied for every vertex")
	for triangle_start in range(0, vertices.size(), 3):
		var a := vertices[triangle_start]
		var b := vertices[triangle_start + 1]
		var c := vertices[triangle_start + 2]
		var face_normal := (c - a).cross(b - a).normalized()
		# Godot's clockwise front-face geometric normal reverses the usual right-handed cross order.
		if face_normal.dot(Vector3.UP) < 0.999 or mesh_normals[triangle_start].dot(face_normal) < 0.999:
			return _fail("ground triangle clockwise front face and supplied normal should face up consistently")
	if not is_equal_approx(minimum_y, 0.0) or not is_equal_approx(maximum_y, 0.0) or not is_equal_approx(ground_visual.global_position.y, 0.004):
		return _fail("the field ground must stay visually level at the existing y=0 walking surface")
	if distinct_colors.size() < 20:
		return _fail("the ground surface should contain deterministic green color variation")
	var material := ground_visual.material_override as StandardMaterial3D
	if material == null or not material.vertex_color_use_as_albedo or material.roughness < 0.8:
		return _fail("the ground mesh must use a muted rough vertex-color material")
	if material.cull_mode != BaseMaterial3D.CULL_BACK:
		return _fail("ground material cull mode %d should remain CULL_BACK (%d)" % [material.cull_mode, BaseMaterial3D.CULL_BACK])
	return true


func _verify_named_paths_and_patches(main: Node) -> bool:
	for expected_name in EXPECTED_PATCHES:
		var expected: Array = EXPECTED_PATCHES[expected_name]
		var visual := main.get_node_or_null(str(expected_name)) as MeshInstance3D
		var mesh := visual.mesh as BoxMesh if visual != null else null
		if visual == null or mesh == null or not visual.position.is_equal_approx(expected[0]) or not mesh.size.is_equal_approx(expected[1]):
			return _fail("existing named path/grass patch position and dimensions changed: %s" % str(expected_name))
	return true


func _verify_decorative_batches(main: Node, grass: MultiMeshInstance3D, pebbles: MultiMeshInstance3D) -> bool:
	if grass.multimesh == null or pebbles.multimesh == null or grass.multimesh.instance_count < 100 or grass.multimesh.instance_count > 700 or pebbles.multimesh.instance_count < 40 or pebbles.multimesh.instance_count > 260:
		return _fail("small environment details should use bounded batches instead of unbounded nodes")
	var decoration_root := main.get_node_or_null("FieldDecorations") as Node3D
	if decoration_root == null:
		return _fail("batched small decoration should have a separate visual-only root")
	for node in _all_descendants(decoration_root):
		if node is CollisionObject3D or node.is_in_group(NAVIGATION_SOURCE_GROUP):
			return _fail("small grass/pebble decoration must not collide or enter the navigation bake source group")
	if grass.cast_shadow != GeometryInstance3D.SHADOW_CASTING_SETTING_OFF or pebbles.cast_shadow != GeometryInstance3D.SHADOW_CASTING_SETTING_OFF:
		return _fail("low grass and pebbles should not cast shadows")
	var layout_a := FieldEnvironmentVisuals.new().generate_small_detail_layout()
	var layout_b := FieldEnvironmentVisuals.new().generate_small_detail_layout()
	var grass_transforms: Array[Transform3D] = layout_a["grass_transforms"]
	var grass_colors: Array[Color] = layout_a["grass_colors"]
	var pebble_transforms: Array[Transform3D] = layout_a["pebble_transforms"]
	var pebble_colors: Array[Color] = layout_a["pebble_colors"]
	if grass_transforms.size() != grass.multimesh.instance_count or grass_colors.size() != grass_transforms.size() or pebble_transforms.size() != pebbles.multimesh.instance_count or pebble_colors.size() != pebble_transforms.size():
		return _fail("render batches should use the generated deterministic transform/color layout")
	if not _layouts_match(layout_a, layout_b):
		return _fail("the same fixed field seed should generate identical decoration transforms and colors")
	if not _layout_is_clear_of_paths_and_zones(grass_transforms, 0.54) or not _layout_is_clear_of_paths_and_zones(pebble_transforms, 0.25):
		return _fail("small decoration should leave paths and existing camp/guardian areas visually clear")
	return true


func _layout_is_clear_of_paths_and_zones(transforms: Array[Transform3D], margin: float) -> bool:
	for detail_transform in transforms:
		var position := detail_transform.origin
		if absf(position.x) < 1.6 + margin or absf(position.z) < 1.6 + margin:
			return false
		if absf(position.z) < 1.1 + margin and position.x > -1.0 - margin and position.x < 17.0 + margin:
			return false
		if absf(position.x) < 7.0 + margin and absf(position.z) < 7.0 + margin:
			return false
		if absf(position.x) < 7.0 + margin and absf(position.z + 24.0) < 7.0 + margin:
			return false
		if absf(position.x) > 30.0 or absf(position.z) > 30.0:
			return false
	return true


func _layouts_match(left: Dictionary, right: Dictionary) -> bool:
	for key in ["grass_transforms", "pebble_transforms"]:
		var left_transforms: Array[Transform3D] = left[key]
		var right_transforms: Array[Transform3D] = right[key]
		if left_transforms.size() != right_transforms.size():
			return false
		for index in range(left_transforms.size()):
			if not left_transforms[index].is_equal_approx(right_transforms[index]):
				return false
	for key in ["grass_colors", "pebble_colors"]:
		var left_colors: Array[Color] = left[key]
		var right_colors: Array[Color] = right[key]
		if left_colors != right_colors:
			return false
	return true


func _verify_tree_rock_and_ruin_visuals(main: Node) -> bool:
	for tree_name in ["OakNorthWest", "OakNorthEast", "OakSouthWest", "OakSouthEast", "OakWest", "OakEast"]:
		var tree := main.get_node_or_null(tree_name) as StaticBody3D
		if tree == null or tree.get_node_or_null("RootFlare") == null or tree.get_node_or_null("TrunkLower") == null or tree.get_node_or_null("CanopyLower") == null or tree.get_node_or_null("CanopyMiddle") == null or tree.get_node_or_null("CanopyUpper") == null:
			return _fail("each existing tree collider should have visible roots/trunk and three stepped canopy tiers: %s" % tree_name)
		var root_flare := tree.get_node("RootFlare") as MeshInstance3D
		if root_flare == null or root_flare.scale.x < 1.8 or root_flare.scale.z < 1.8:
			return _fail("tree root flares should visually explain the existing broad lower collider: %s" % tree_name)
		var canopy_bottom := tree.get_node("CanopyLower") as MeshInstance3D
		var canopy_mid := tree.get_node("CanopyMiddle") as MeshInstance3D
		var canopy_top := tree.get_node("CanopyUpper") as MeshInstance3D
		if canopy_bottom.scale.x <= canopy_mid.scale.x or canopy_mid.scale.x <= canopy_top.scale.x or canopy_bottom.scale.z <= canopy_mid.scale.z or canopy_mid.scale.z <= canopy_top.scale.z:
			return _fail("tree canopy silhouettes should step inward as they rise: %s" % tree_name)
		if not _visuals_fit_body_collider(tree):
			return _fail("tree visuals should cover their collider footprint without extending outside it: %s" % tree_name)
	for rock_name in ["RockClusterNorth", "RockClusterEast", "RockClusterSouth"]:
		var rocks := main.get_node_or_null("%s/RockVisuals" % rock_name) as Node3D
		if rocks == null or rocks.get_child_count() < 3:
			return _fail("existing rock clusters should use multiple reusable faceted low-poly rock instances: %s" % rock_name)
		for rock in rocks.get_children():
			var rock_mesh := rock as MeshInstance3D
			if rock_mesh == null or rock_mesh.mesh is not ArrayMesh:
				return _fail("rock clusters should reuse the faceted low-poly source mesh: %s" % rock_name)
			if not _verify_clockwise_outward_mesh(rock_mesh.mesh as ArrayMesh, Vector3.ZERO):
				return _fail("rock clockwise front faces and generated normals should point outward: %s" % rock_name)
			var rock_material := rock_mesh.material_override as StandardMaterial3D
			if rock_material == null or rock_material.cull_mode != BaseMaterial3D.CULL_BACK:
				return _fail("rock geometry should retain back-face surface culling: %s" % rock_name)
		var rock_body := main.get_node_or_null(rock_name) as StaticBody3D
		if rock_body == null or not _visuals_fit_body_collider(rock_body):
			return _fail("boulder visuals should stay inside the existing rock collider: %s" % rock_name)
	for ruin_name in ["RuinWallMain", "RuinWallEast", "RuinPillarWest", "RuinPillarEast"]:
		var ruin := main.get_node_or_null(ruin_name) as StaticBody3D
		var stones := ruin.get_node_or_null("Stonework") as MeshInstance3D if ruin != null else null
		var stone_mesh := stones.mesh as ArrayMesh if stones != null else null
		if stone_mesh == null or stone_mesh.get_surface_count() != 1 or stone_mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size() < 8 * 36:
			return _fail("existing ruin collider should be visibly covered by reusable stacked stone courses: %s" % ruin_name)
		if not _verify_box_mesh_winding(stone_mesh):
			return _fail("stonework clockwise front faces and normals should point outward for every box: %s" % ruin_name)
		var stone_material := stones.material_override as StandardMaterial3D
		if stone_material == null or stone_material.cull_mode != BaseMaterial3D.CULL_BACK:
			return _fail("stonework should retain back-face surface culling: %s" % ruin_name)
		if ruin.get_node_or_null("MossTrim") == null:
			return _fail("existing ruin should have an in-bounds cap/edge or moss detail: %s" % ruin_name)
		if not _visuals_fit_body_collider(ruin):
			return _fail("stonework and trim should stay within the existing ruin collider bounds: %s" % ruin_name)
	return true


func _verify_clockwise_outward_mesh(mesh: ArrayMesh, center: Vector3) -> bool:
	if mesh == null or mesh.get_surface_count() != 1:
		return false
	var arrays := mesh.surface_get_arrays(0)
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	if vertices.size() % 3 != 0 or normals.size() != vertices.size():
		return false
	for triangle_start in range(0, vertices.size(), 3):
		var a := vertices[triangle_start]
		var b := vertices[triangle_start + 1]
		var c := vertices[triangle_start + 2]
		var cross := (c - a).cross(b - a)
		if cross.length_squared() < 0.000001:
			return false
		var face_normal := cross.normalized()
		var centroid := (a + b + c) / 3.0
		if face_normal.dot(centroid - center) <= 0.0:
			print("ROCK_CLOCKWISE_WINDING triangle=%d dot=%.4f" % [triangle_start / 3, face_normal.dot(centroid - center)])
			return false
		for vertex_index in range(triangle_start, triangle_start + 3):
			if normals[vertex_index].dot(face_normal) <= 0.0 or normals[vertex_index].dot(vertices[vertex_index] - center) <= 0.0:
				print("ROCK_NORMAL triangle=%d vertex=%d dot=%.4f normal=%s position=%s" % [triangle_start / 3, vertex_index, normals[vertex_index].dot(vertices[vertex_index] - center), str(normals[vertex_index]), str(vertices[vertex_index])])
				return false
	return true


func _verify_box_mesh_winding(mesh: ArrayMesh) -> bool:
	if mesh == null or mesh.get_surface_count() != 1:
		return false
	var arrays := mesh.surface_get_arrays(0)
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	if vertices.size() % 36 != 0 or normals.size() != vertices.size():
		return false
	for box_start in range(0, vertices.size(), 36):
		var minimum := Vector3(INF, INF, INF)
		var maximum := Vector3(-INF, -INF, -INF)
		for index in range(box_start, box_start + 36):
			minimum = minimum.min(vertices[index])
			maximum = maximum.max(vertices[index])
		var center := (minimum + maximum) * 0.5
		for triangle_start in range(box_start, box_start + 36, 3):
			var a := vertices[triangle_start]
			var b := vertices[triangle_start + 1]
			var c := vertices[triangle_start + 2]
			var cross := (c - a).cross(b - a)
			if cross.length_squared() < 0.000001:
				return false
			var face_normal := cross.normalized()
			var centroid := (a + b + c) / 3.0
			if face_normal.dot(centroid - center) <= 0.0:
				print("STONE_CLOCKWISE_WINDING box=%d triangle=%d dot=%.4f" % [box_start / 36, triangle_start / 3, face_normal.dot(centroid - center)])
				return false
			for vertex_index in range(triangle_start, triangle_start + 3):
				if normals[vertex_index].dot(face_normal) <= 0.0 or normals[vertex_index].dot(vertices[vertex_index] - center) <= 0.0:
					print("STONE_NORMAL box=%d triangle=%d vertex=%d dot=%.4f normal=%s position=%s" % [box_start / 36, triangle_start / 3, vertex_index, normals[vertex_index].dot(vertices[vertex_index] - center), str(normals[vertex_index]), str(vertices[vertex_index])])
					return false
	return true


func _visuals_fit_body_collider(body: StaticBody3D) -> bool:
	var colliders := body.find_children("*", "CollisionShape3D", true, false)
	if colliders.size() != 1:
		return false
	var collider := colliders[0] as CollisionShape3D
	var shape := collider.shape as BoxShape3D
	var half := shape.size * 0.5
	var collider_center := collider.position
	var visuals := body.find_children("*", "GeometryInstance3D", true, false)
	if visuals.is_empty():
		return false
	for visual_value in visuals:
		var visual := visual_value as GeometryInstance3D
		var local_aabb := visual.get_aabb()
		for corner_index in range(8):
			var corner := Vector3(
				local_aabb.position.x + (local_aabb.size.x if (corner_index & 1) != 0 else 0.0),
				local_aabb.position.y + (local_aabb.size.y if (corner_index & 2) != 0 else 0.0),
				local_aabb.position.z + (local_aabb.size.z if (corner_index & 4) != 0 else 0.0)
			)
			var in_body := body.to_local(visual.to_global(corner))
			if absf(in_body.x - collider_center.x) > half.x + 0.04 or absf(in_body.z - collider_center.z) > half.z + 0.04 or in_body.y < collider_center.y - half.y - 0.04 or in_body.y > collider_center.y + half.y + 0.04:
				return false
	return true


func _verify_lighting_and_zones(main: Node) -> bool:
	var world_environment := main.get_node_or_null("WorldEnvironment") as WorldEnvironment
	var light := main.get_node_or_null("KeyLight") as DirectionalLight3D
	if world_environment == null or world_environment.environment == null or light == null:
		return _fail("existing WorldEnvironment and directional key light should remain present")
	var environment := world_environment.environment
	if environment.ambient_light_color.b <= environment.ambient_light_color.r or light.light_color.r <= light.light_color.b or not light.shadow_enabled:
		return _fail("field lighting should use cool ambient fill, warm directional sunlight, and enabled shadows")
	if light.directional_shadow_max_distance < 40.0 or light.directional_shadow_max_distance > 120.0 or light.shadow_bias <= 0.0 or light.shadow_normal_bias <= 0.0:
		return _fail("directional shadow distance and bias should stay within the lightweight field range")
	if ProjectSettings.get_setting("rendering/renderer/rendering_method") != "gl_compatibility":
		return _fail("the field update must not change the existing Windows-compatible renderer")
	for marker_name in ["SafeCampMarker", "GuardianAreaMarker"]:
		var marker := main.get_node_or_null(marker_name) as Node3D
		var expected_position := Vector3(0.0, 0.025, 0.0) if marker_name == "SafeCampMarker" else Vector3(0.0, 0.028, -24.0)
		var surface := marker.get_node_or_null("Surface") as MeshInstance3D if marker != null else null
		var mesh := surface.mesh as BoxMesh if surface != null else null
		if marker == null or not marker.position.is_equal_approx(expected_position) or mesh == null or not mesh.size.is_equal_approx(Vector3(14.0, 0.035, 14.0)):
			return _fail("existing field zone center and 14m x 14m boundary should stay unchanged: %s" % marker_name)
		var material := surface.material_override as StandardMaterial3D
		if material == null or material.albedo_color.a > 0.12 or marker.get_node_or_null("Outline") == null or marker.get_node_or_null("Label") == null:
			return _fail("zone fill should stay translucent while outline and label remain readable: %s" % marker_name)
	return true


func _environment_metrics(main: Node) -> Dictionary:
	var visuals: Array[Node] = []
	_collect_group_nodes(main, VISUAL_GROUP, visuals)
	var meshes: Dictionary = {}
	var materials: Dictionary = {}
	var multimeshes := 0
	var static_bodies := 0
	var nav_sources := 0
	for node in visuals:
		if node is MeshInstance3D and (node as MeshInstance3D).mesh != null:
			meshes[(node as MeshInstance3D).mesh.get_instance_id()] = true
			var material := (node as MeshInstance3D).material_override
			if material != null:
				materials[material.get_instance_id()] = true
		elif node is MultiMeshInstance3D and (node as MultiMeshInstance3D).multimesh != null:
			multimeshes += 1
			meshes[(node as MultiMeshInstance3D).multimesh.mesh.get_instance_id()] = true
			var material := (node as MultiMeshInstance3D).material_override
			if material != null:
				materials[material.get_instance_id()] = true
	for node in main.find_children("*", "StaticBody3D", true, false):
		static_bodies += 1
		if node.is_in_group(NAVIGATION_SOURCE_GROUP):
			nav_sources += 1
	return {"visual_nodes": visuals.size(), "unique_meshes": meshes.size(), "materials": materials.size(), "multimeshes": multimeshes, "static_bodies": static_bodies, "nav_sources": nav_sources}


func _collect_group_nodes(node: Node, group_name: String, output: Array[Node]) -> void:
	if node.is_in_group(group_name):
		output.append(node)
	for child in node.get_children():
		_collect_group_nodes(child, group_name, output)


func _all_descendants(node: Node) -> Array[Node]:
	var result: Array[Node] = []
	for child in node.get_children():
		result.append(child)
		result.append_array(_all_descendants(child))
	return result


func _fail(message: String) -> bool:
	push_error("PHASE8IB_VERIFY_FAIL " + message)
	return false


func _finish(code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	quit(code)
