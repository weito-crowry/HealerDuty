extends RefCounted
class_name FieldEnvironmentVisuals

const VISUAL_GROUP := &"field_environment_visual"
const FIELD_HALF_SIZE := 32.0
const DECORATION_SEED := 0x8_1B_2026

var _materials: Dictionary = {}
var _sized_boxes: Dictionary = {}
var _unit_box: BoxMesh
var _rock_mesh: ArrayMesh
var _grass_mesh: ArrayMesh


func _init() -> void:
	_unit_box = BoxMesh.new()
	_unit_box.size = Vector3.ONE
	_rock_mesh = _build_rock_mesh()
	_grass_mesh = _build_grass_mesh()


func add_lighting(root: Node3D) -> void:
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = Color(0.48, 0.68, 0.78)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.66, 0.77, 0.88)
	environment.ambient_light_energy = 0.72
	var world_environment := WorldEnvironment.new()
	world_environment.name = "WorldEnvironment"
	world_environment.environment = environment
	root.add_child(world_environment)

	var light := DirectionalLight3D.new()
	light.name = "KeyLight"
	light.rotation_degrees = Vector3(-53.0, -28.0, 0.0)
	light.light_color = Color(1.0, 0.87, 0.70)
	light.light_energy = 1.15
	light.shadow_enabled = true
	light.shadow_opacity = 0.82
	light.shadow_bias = 0.04
	light.shadow_normal_bias = 1.2
	light.directional_shadow_max_distance = 72.0
	root.add_child(light)


func add_ground_surface(body: StaticBody3D) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = "Visual"
	visual.position.y = 0.204
	visual.mesh = _build_ground_mesh()
	visual.material_override = _material(Color.WHITE, true)
	visual.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_track(visual)
	body.add_child(visual)
	return visual


func add_grass_patch(root: Node3D, node_name: String, position: Vector3, size: Vector3, color: Color) -> MeshInstance3D:
	return _add_sized_box(root, node_name, position, size, color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)


func add_path(root: Node3D, node_name: String, position: Vector3, size: Vector3, color: Color) -> MeshInstance3D:
	return _add_sized_box(root, node_name, position, size, color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)


func add_solid_box_visual(parent: Node3D, node_name: String, size: Vector3, color: Color) -> MeshInstance3D:
	return _add_sized_box(parent, node_name, Vector3.ZERO, size, color, GeometryInstance3D.SHADOW_CASTING_SETTING_ON)


func add_tree_visual(tree: StaticBody3D) -> void:
	var bark_dark := Color("#4c3423")
	var bark := Color("#704a2b")
	var bark_light := Color("#855b33")
	_add_box(tree, "RootFlare", Vector3(0.0, 0.30, 0.0), Vector3(2.08, 0.58, 2.08), bark_dark)
	_add_box(tree, "RootNorthSouth", Vector3(0.0, 0.66, 0.0), Vector3(0.58, 0.88, 2.06), bark_dark)
	_add_box(tree, "RootEastWest", Vector3(0.0, 0.66, 0.0), Vector3(2.06, 0.88, 0.58), bark_dark)
	_add_box(tree, "TrunkLower", Vector3(0.0, 1.16, 0.0), Vector3(0.80, 1.92, 0.80), bark)
	_add_box(tree, "TrunkMiddle", Vector3(0.0, 2.38, 0.0), Vector3(0.62, 1.36, 0.62), bark_light)
	_add_box(tree, "TrunkUpper", Vector3(0.0, 3.08, 0.0), Vector3(0.44, 1.48, 0.44), bark)
	_add_box(tree, "BranchEast", Vector3(0.38, 1.88, 0.0), Vector3(1.36, 0.26, 0.30), bark_dark)
	_add_box(tree, "BranchWest", Vector3(-0.38, 2.14, 0.0), Vector3(1.30, 0.24, 0.28), bark_light)
	_add_box(tree, "CanopyLower", Vector3(0.0, 1.76, 0.0), Vector3(2.10, 1.02, 2.10), Color("#32633a"))
	_add_box(tree, "CanopyMiddle", Vector3(0.0, 2.62, 0.0), Vector3(1.78, 1.04, 1.78), Color("#3c7740"))
	_add_box(tree, "CanopyUpper", Vector3(0.0, 3.36, 0.0), Vector3(1.44, 1.02, 1.44), Color("#4a8747"))
	_add_box(tree, "CanopyCrown", Vector3(0.0, 3.86, 0.0), Vector3(1.10, 0.68, 1.10), Color("#57924b"))


func add_rock_cluster(body: StaticBody3D, size: Vector3, tone: Color) -> Node3D:
	var cluster := Node3D.new()
	cluster.name = "RockVisuals"
	var rock_sizes := [size, size * Vector3(0.54, 0.70, 0.58), size * Vector3(0.48, 0.60, 0.46)]
	var rock_positions := [
		Vector3.ZERO,
		Vector3(-size.x * 0.20, -size.y * 0.06, size.z * 0.16),
		Vector3(size.x * 0.22, -size.y * 0.10, -size.z * 0.18),
	]
	var rock_colors := [tone, tone.lightened(0.11), tone.darkened(0.12)]
	for index in range(rock_sizes.size()):
		var rock := MeshInstance3D.new()
		rock.name = "Boulder%d" % index
		rock.position = rock_positions[index]
		rock.scale = rock_sizes[index]
		rock.mesh = _rock_mesh
		rock.material_override = _material(rock_colors[index])
		rock.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		_track(rock)
		cluster.add_child(rock)
	body.add_child(cluster)
	return cluster


func add_ruin_visual(body: StaticBody3D, size: Vector3, stone_tone: Color) -> void:
	var stone_surface := SurfaceTool.new()
	stone_surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	var horizontal_on_x := size.x >= size.z
	var horizontal_length := size.x if horizontal_on_x else size.z
	var columns := maxi(1, int(ceil(horizontal_length / 2.0)))
	var rows := maxi(3, int(ceil(size.y / 0.55)))
	var stone_height := size.y / float(rows)
	var stone_width := horizontal_length / float(columns)
	for row in range(rows):
		for column in range(columns):
			var local_position := Vector3.ZERO
			var stone_size := size
			stone_size.y = stone_height - 0.018
			if horizontal_on_x:
				local_position.x = -size.x * 0.5 + (float(column) + 0.5) * stone_width
				stone_size.x = stone_width - 0.02
				stone_size.z = size.z - 0.02
			else:
				local_position.z = -size.z * 0.5 + (float(column) + 0.5) * stone_width
				stone_size.x = size.x - 0.02
				stone_size.z = stone_width - 0.02
			local_position.y = -size.y * 0.5 + (float(row) + 0.5) * stone_height
			var shade := 0.96 + float((row * 5 + column * 3) % 5) * 0.025
			_append_box_geometry(stone_surface, local_position, stone_size, stone_tone * Color(shade, shade, shade, 1.0))
	var trim_height := minf(0.14, stone_height * 0.34)
	var trim_size := Vector3(size.x * 0.96, trim_height, size.z * 0.96)
	_append_box_geometry(stone_surface, Vector3(0.0, size.y * 0.5 - trim_height * 0.5, 0.0), trim_size, stone_tone.lightened(0.09))
	_append_box_geometry(stone_surface, Vector3(0.0, -size.y * 0.5 + trim_height * 0.5, 0.0), trim_size, stone_tone.darkened(0.12))
	stone_surface.generate_normals(false)
	var stonework := MeshInstance3D.new()
	stonework.name = "Stonework"
	stonework.mesh = stone_surface.commit()
	stonework.material_override = _material(Color.WHITE, true)
	stonework.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	_track(stonework)
	body.add_child(stonework)
	var moss_size := Vector3(size.x * 0.76, 0.055, size.z * 0.16)
	var moss_position := Vector3(0.0, size.y * 0.5 - moss_size.y * 0.5 - 0.015, -size.z * 0.30)
	if size.x > size.z:
		moss_size = Vector3(size.x * 0.16, 0.055, size.z * 0.76)
		moss_position = Vector3(-size.x * 0.30, size.y * 0.5 - moss_size.y * 0.5 - 0.015, 0.0)
	if is_equal_approx(size.x, size.z):
		moss_size = Vector3(size.x * 0.62, 0.055, size.z * 0.62)
		moss_position = Vector3(0.0, size.y * 0.5 - moss_size.y * 0.5 - 0.015, 0.0)
	_add_box(body, "MossTrim", moss_position, moss_size, Color("#4b7444"), GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)


func add_zone_marker(root: Node3D, marker_name: String, label_text: String, center: Vector3, dimensions: Vector2, color: Color) -> void:
	var marker := Node3D.new()
	marker.name = marker_name
	marker.position = center
	var surface := MeshInstance3D.new()
	surface.name = "Surface"
	var box := BoxMesh.new()
	box.size = Vector3(dimensions.x, 0.035, dimensions.y)
	surface.mesh = box
	var fill_material := StandardMaterial3D.new()
	fill_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	fill_material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	fill_material.depth_draw_mode = BaseMaterial3D.DEPTH_DRAW_DISABLED
	fill_material.albedo_color = Color(color.r, color.g, color.b, 0.075)
	surface.material_override = fill_material
	_track(surface)
	marker.add_child(surface)
	var outline := Node3D.new()
	outline.name = "Outline"
	marker.add_child(outline)
	var line_color := Color("#46915a") if marker_name == "SafeCampMarker" else Color("#b65d38")
	var half_x := dimensions.x * 0.5
	var half_z := dimensions.y * 0.5
	var line_width := 0.075
	var line_y := 0.035
	_add_box(outline, "North", Vector3(0.0, line_y, -half_z + line_width * 0.5), Vector3(dimensions.x, 0.045, line_width), line_color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
	_add_box(outline, "South", Vector3(0.0, line_y, half_z - line_width * 0.5), Vector3(dimensions.x, 0.045, line_width), line_color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
	_add_box(outline, "West", Vector3(-half_x + line_width * 0.5, line_y, 0.0), Vector3(line_width, 0.045, dimensions.y - line_width * 2.0), line_color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
	_add_box(outline, "East", Vector3(half_x - line_width * 0.5, line_y, 0.0), Vector3(line_width, 0.045, dimensions.y - line_width * 2.0), line_color, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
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


func add_small_detail_batches(root: Node3D) -> void:
	var decoration_root := Node3D.new()
	decoration_root.name = "FieldDecorations"
	root.add_child(decoration_root)
	var layout := generate_small_detail_layout()
	var grass_transforms: Array[Transform3D] = layout["grass_transforms"]
	var grass_colors: Array[Color] = layout["grass_colors"]
	var pebble_transforms: Array[Transform3D] = layout["pebble_transforms"]
	var pebble_colors: Array[Color] = layout["pebble_colors"]
	var grass_material := _material(Color.WHITE, true, BaseMaterial3D.CULL_DISABLED)
	_add_multimesh(decoration_root, "FieldGrassTufts", _grass_mesh, grass_material, grass_transforms, grass_colors, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)
	_add_multimesh(decoration_root, "FieldPebbles", _unit_box, _material(Color.WHITE, true), pebble_transforms, pebble_colors, GeometryInstance3D.SHADOW_CASTING_SETTING_OFF)


func generate_small_detail_layout() -> Dictionary:
	var grass_transforms: Array[Transform3D] = []
	var grass_colors: Array[Color] = []
	for z_cell in range(-18, 19):
		for x_cell in range(-18, 19):
			var x := float(x_cell) * 1.7
			var z := float(z_cell) * 1.7
			var sample := _hash_cell(x_cell, z_cell, DECORATION_SEED)
			if sample % 100 >= 42 or not _detail_position_clear(x, z, 0.35):
				continue
			var height := 0.12 + float((sample >> 4) % 10) * 0.012
			var width := 0.8 + float((sample >> 8) % 5) * 0.07
			var basis := Basis.from_euler(Vector3(0.0, float(sample % 628) / 100.0, 0.0)).scaled(Vector3(width, height, width))
			grass_transforms.append(Transform3D(basis, Vector3(x, 0.004, z)))
			grass_colors.append(_grass_tint(sample))
	var pebble_transforms: Array[Transform3D] = []
	var pebble_colors: Array[Color] = []
	for z_cell in range(-13, 14):
		for x_cell in range(-13, 14):
			var x := float(x_cell) * 2.25 + 0.45
			var z := float(z_cell) * 2.25 + 0.65
			var sample := _hash_cell(x_cell, z_cell, DECORATION_SEED ^ 0x35A9)
			if sample % 100 >= 30 or not _detail_position_clear(x, z, 0.55):
				continue
			var pebble_size := Vector3(0.12 + float((sample >> 5) % 8) * 0.018, 0.055 + float((sample >> 9) % 5) * 0.012, 0.13 + float((sample >> 13) % 7) * 0.016)
			var rotation := float(sample % 628) / 100.0
			var basis := Basis.from_euler(Vector3(0.0, rotation, 0.0)).scaled(pebble_size)
			pebble_transforms.append(Transform3D(basis, Vector3(x, 0.004 + pebble_size.y * 0.5, z)))
			pebble_colors.append(_stone_tint(sample))
	return {
		"grass_transforms": grass_transforms,
		"grass_colors": grass_colors,
		"pebble_transforms": pebble_transforms,
		"pebble_colors": pebble_colors,
	}


func _detail_position_clear(x: float, z: float, margin: float) -> bool:
	if absf(x) > FIELD_HALF_SIZE - 1.5 or absf(z) > FIELD_HALF_SIZE - 1.5:
		return false
	if absf(x) < 2.35 or absf(z) < 2.35:
		return false
	if z > -2.6 and z < 2.6 and x > -1.0 and x < 17.5:
		return false
	if absf(x) < 7.5 and absf(z) < 7.5:
		return false
	if absf(x) < 7.5 and absf(z + 24.0) < 7.5:
		return false
	var trees := [Vector2(-13.0, -12.0), Vector2(13.0, -12.0), Vector2(-15.0, 14.0), Vector2(16.0, 14.0), Vector2(-21.0, 1.0), Vector2(22.0, -1.0)]
	for tree_position in trees:
		if Vector2(x, z).distance_to(tree_position) < 2.0 + margin:
			return false
	if absf(x + 3.0) < 2.0 + margin and absf(z + 18.0) < 1.3 + margin:
		return false
	if absf(x - 18.0) < 1.5 + margin and absf(z + 18.0) < 2.0 + margin:
		return false
	if absf(x - 3.0) < 1.8 + margin and absf(z - 21.0) < 1.3 + margin:
		return false
	if absf(x - 2.4) < 0.65 + margin and absf(z) < 6.0 + margin:
		return false
	if absf(x - 5.5) < 3.0 + margin and absf(z - 3.6) < 0.6 + margin:
		return false
	if absf(x + 1.0) < 0.5 + margin and absf(z + 7.0) < 0.5 + margin:
		return false
	if absf(x - 7.8) < 0.5 + margin and absf(z + 7.0) < 0.5 + margin:
		return false
	return true


func _add_box(parent: Node3D, node_name: String, position: Vector3, size: Vector3, color: Color, shadow_mode: GeometryInstance3D.ShadowCastingSetting = GeometryInstance3D.SHADOW_CASTING_SETTING_ON) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = node_name
	visual.position = position
	visual.scale = size
	visual.mesh = _unit_box
	visual.material_override = _material(color)
	visual.cast_shadow = shadow_mode
	_track(visual)
	parent.add_child(visual)
	return visual


func _add_sized_box(parent: Node3D, node_name: String, position: Vector3, size: Vector3, color: Color, shadow_mode: GeometryInstance3D.ShadowCastingSetting) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = node_name
	visual.position = position
	visual.mesh = _box_mesh(size)
	visual.material_override = _material(color)
	visual.cast_shadow = shadow_mode
	_track(visual)
	parent.add_child(visual)
	return visual


func _add_multimesh(parent: Node3D, node_name: String, mesh: Mesh, material: Material, transforms: Array[Transform3D], colors: Array[Color], shadow_mode: GeometryInstance3D.ShadowCastingSetting) -> MultiMeshInstance3D:
	var multimesh := MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_colors = true
	multimesh.mesh = mesh
	multimesh.instance_count = transforms.size()
	multimesh.visible_instance_count = transforms.size()
	for index in range(transforms.size()):
		multimesh.set_instance_transform(index, transforms[index])
		multimesh.set_instance_color(index, colors[index])
	var visual := MultiMeshInstance3D.new()
	visual.name = node_name
	visual.multimesh = multimesh
	visual.material_override = material
	visual.cast_shadow = shadow_mode
	_track(visual)
	parent.add_child(visual)
	return visual


func _box_mesh(size: Vector3) -> BoxMesh:
	var key := "%0.3f,%0.3f,%0.3f" % [size.x, size.y, size.z]
	if _sized_boxes.has(key):
		return _sized_boxes[key] as BoxMesh
	var mesh := BoxMesh.new()
	mesh.size = size
	_sized_boxes[key] = mesh
	return mesh


func _material(color: Color, vertex_color_as_albedo: bool = false, cull_mode: int = BaseMaterial3D.CULL_BACK) -> StandardMaterial3D:
	var key := "%s:%s:%d" % [color.to_html(true), str(vertex_color_as_albedo), cull_mode]
	if _materials.has(key):
		return _materials[key] as StandardMaterial3D
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = 0.9
	material.vertex_color_use_as_albedo = vertex_color_as_albedo
	material.cull_mode = cull_mode
	_materials[key] = material
	return material


func _track(node: Node) -> void:
	node.add_to_group(VISUAL_GROUP)


func _build_ground_mesh() -> ArrayMesh:
	var vertices := PackedVector3Array()
	var normals := PackedVector3Array()
	var colors := PackedColorArray()
	var cell_size := FIELD_HALF_SIZE * 2.0 / 32.0
	for z_cell in range(32):
		for x_cell in range(32):
			var x0 := -FIELD_HALF_SIZE + float(x_cell) * cell_size
			var x1 := x0 + cell_size
			var z0 := -FIELD_HALF_SIZE + float(z_cell) * cell_size
			var z1 := z0 + cell_size
			var color := _terrain_color(x_cell, z_cell)
			for vertex in [Vector3(x0, 0.0, z0), Vector3(x1, 0.0, z1), Vector3(x0, 0.0, z1), Vector3(x0, 0.0, z0), Vector3(x1, 0.0, z0), Vector3(x1, 0.0, z1)]:
				vertices.append(vertex)
				normals.append(Vector3.UP)
				colors.append(color)
	var arrays: Array = []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colors
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _terrain_color(x_cell: int, z_cell: int) -> Color:
	var hash_value := _hash_cell(x_cell, z_cell, 0x2857)
	var noise := float(hash_value % 10000) / 9999.0
	var broad := sin(float(x_cell) * 0.37) * cos(float(z_cell) * 0.31)
	var blend := clampf(0.48 + broad * 0.20 + (noise - 0.5) * 0.42, 0.0, 1.0)
	return Color("#294a2c").lerp(Color("#71904a"), blend)


func _build_rock_mesh() -> ArrayMesh:
	var points := [
		Vector3(-0.5, -0.5, -0.5), Vector3(0.5, -0.5, -0.5), Vector3(0.5, -0.5, 0.5), Vector3(-0.5, -0.5, 0.5),
		Vector3(-0.36, 0.16, -0.34), Vector3(0.34, 0.43, -0.30), Vector3(0.39, 0.30, 0.28), Vector3(-0.29, 0.48, 0.33),
	]
	var faces := [
		[0, 1, 2], [0, 2, 3], [4, 5, 1], [4, 1, 0], [5, 6, 2], [5, 2, 1],
		[6, 7, 3], [6, 3, 2], [7, 4, 0], [7, 0, 3], [4, 7, 6], [4, 6, 5],
	]
	var surface := SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	for face in faces:
		_append_triangle(surface, points[int(face[0])], points[int(face[2])], points[int(face[1])])
	surface.generate_normals(false)
	return surface.commit() as ArrayMesh


func _build_grass_mesh() -> ArrayMesh:
	var surface := SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	for blade_index in range(3):
		var angle := float(blade_index) * PI / 3.0
		var side := Vector3(cos(angle), 0.0, sin(angle)) * 0.24
		var base := Vector3.ZERO
		var left := base - side
		var right := base + side
		var tip := Vector3(cos(angle + PI * 0.5) * 0.08, 1.0, sin(angle + PI * 0.5) * 0.08)
		_append_triangle(surface, left, right, tip)
		_append_triangle(surface, tip, right, left)
	surface.generate_normals()
	return surface.commit() as ArrayMesh


func _append_triangle(surface: SurfaceTool, first: Vector3, second: Vector3, third: Vector3) -> void:
	surface.set_color(Color.WHITE)
	surface.add_vertex(first)
	surface.add_vertex(second)
	surface.add_vertex(third)


func _append_box_geometry(surface: SurfaceTool, center: Vector3, size: Vector3, color: Color) -> void:
	var half := size * 0.5
	var points := [
		center + Vector3(-half.x, -half.y, -half.z), center + Vector3(half.x, -half.y, -half.z),
		center + Vector3(half.x, half.y, -half.z), center + Vector3(-half.x, half.y, -half.z),
		center + Vector3(-half.x, -half.y, half.z), center + Vector3(half.x, -half.y, half.z),
		center + Vector3(half.x, half.y, half.z), center + Vector3(-half.x, half.y, half.z),
	]
	var faces := [[0, 3, 2], [0, 2, 1], [4, 5, 6], [4, 6, 7], [0, 4, 7], [0, 7, 3], [1, 2, 6], [1, 6, 5], [0, 1, 5], [0, 5, 4], [3, 7, 6], [3, 6, 2]]
	for face in faces:
		surface.set_color(color)
		surface.add_vertex(points[int(face[0])])
		surface.add_vertex(points[int(face[2])])
		surface.add_vertex(points[int(face[1])])


func _hash_cell(x_cell: int, z_cell: int, seed: int) -> int:
	var value := (x_cell + 741) * 374761393
	value = (value ^ ((z_cell + 1831) * 668265263) ^ seed) * 1274126177
	return value & 0x7fffffff


func _grass_tint(hash_value: int) -> Color:
	var variant := (hash_value >> 3) % 5
	var colors := [Color("#5d9145"), Color("#6c9e4a"), Color("#4b7d3d"), Color("#719a4c"), Color("#548640")]
	return colors[variant]


func _stone_tint(hash_value: int) -> Color:
	var variant := (hash_value >> 5) % 5
	var colors := [Color("#8c8d83"), Color("#777a76"), Color("#9a998b"), Color("#6d726f"), Color("#85847a")]
	return colors[variant]
