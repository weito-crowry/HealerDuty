extends Node3D

const EXTENSION_RESOURCE := "res://healer_duty.gdextension"
const FieldBuilder = preload("res://scripts/field_builder.gd")
const PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]
const DEMO_ROLES := ["player", "tank", "melee_dps", "magic_dps", "training_enemy"]
const PLAYER_SPEED := 4.5
const GRAVITY := 24.0
const CAMERA_OFFSET := Vector3(0.0, 24.0, 24.0)
const CAMERA_FOLLOW_RATE := 5.0
const CAMERA_ZOOM_STEP := 2.0
const CAMERA_ZOOM_MIN := 12.0
const CAMERA_ZOOM_MAX := 36.0
const COMBAT_FRAMES_PER_TICK := 3
const FOLLOW_STOP_DISTANCE := 0.9
const FOLLOW_TARGET_UPDATE_DISTANCE := 0.8
const FOLLOW_TARGET_UPDATE_INTERVAL_FRAMES := 12
const PARTY_SEPARATION_DISTANCE := 1.4
const PARTY_SEPARATION_WEIGHT := 3.0
const DEMO_SPAWN_POSITIONS := {
	"player": Vector3(-7.0, 0.0, 3.0),
	"tank": Vector3(-9.0, 0.0, 3.0),
	"melee_dps": Vector3(-8.0, 0.0, 5.0),
	"magic_dps": Vector3(-6.0, 0.0, 5.0),
	"training_enemy": Vector3(-7.0, 0.0, 11.0),
}

@onready var hud: CanvasLayer = $HUD

var core: Object
var player: CharacterBody3D
var camera: Camera3D
var navigation_region: NavigationRegion3D
var party_nodes: Dictionary = {}
var entity_ids_by_role: Dictionary = {}
var knocked_out_roles: Dictionary = {}
var selected_entity_id := -1
var combat_frame_accumulator := 0
var last_follow_targets: Dictionary = {}
var last_follow_target_frames: Dictionary = {}
var target_update_counts := {"tank": 0, "melee_dps": 0, "magic_dps": 0, "training_enemy": 0}
var follower_status := {"tank": "waiting", "melee_dps": "waiting", "magic_dps": "waiting"}
var telegraph_nodes: Dictionary = {}
var telegraph_specifications: Dictionary = {}
var floating_number_nodes: Array[Label3D] = []
var last_perception_tiers: Dictionary = {}
var selection_ring_nodes: Dictionary = {}


func _ready() -> void:
	navigation_region = FieldBuilder.build(self)
	_create_demo_entities()
	_create_selection_rings()
	camera = FieldBuilder.create_camera(self, player.global_position)
	_connect_hud()
	_disable_hud_focus($HUD)
	if _load_core():
		if not core.call("initialize_demo"):
			hud.set_feedback("デモ初期化に失敗しました: %s" % core.call("last_error"))
			return
		if not _sync_core_roster():
			return
		if not hud.configure_skills(core.call("skill_presentations")):
			hud.set_feedback("スキル表示を読み込めませんでした。")
		selected_entity_id = int(entity_ids_by_role.get("tank", -1))
		_refresh_hud()
		_refresh_telegraphs()
	else:
		hud.set_feedback("Rust GDExtensionを読み込めません。先に build-godot.ps1 を実行してください。")


func _connect_hud() -> void:
	hud.entity_selected.connect(_select_entity)
	hud.skill_requested.connect(_submit_skill)
	hud.sense_requested.connect(_advance_sense)
	hud.perception_axis_set.connect(_set_perception_axis)
	hud.perception_axis_advance.connect(_advance_perception_axis)
	hud.perception_axis_reset.connect(_reset_perception_axis)
	hud.practice_damage_requested.connect(_damage_ally)
	hud.practice_poison_requested.connect(_poison_ally)
	hud.training_reset_requested.connect(_reset_training)
	hud.combat_start_requested.connect(_start_combat_session)
	hud.combat_retreat_requested.connect(_retreat_combat_session)
	hud.party_order_requested.connect(_apply_party_order)
	hud.hunting_mode_requested.connect(_apply_hunting_mode)


func _exit_tree() -> void:
	_clear_telegraphs()
	_clear_floating_numbers()


func _disable_hud_focus(node: Node) -> void:
	if node is Control:
		node.focus_mode = Control.FOCUS_NONE
	for child in node.get_children():
		_disable_hud_focus(child)


func _process(delta: float) -> void:
	if player == null or camera == null:
		return
	var target := player.global_position + Vector3(0.0, 0.75, 0.0)
	var smoothing := 1.0 - exp(-CAMERA_FOLLOW_RATE * delta)
	camera.global_position = camera.global_position.lerp(target + CAMERA_OFFSET, smoothing)
	camera.look_at(target, Vector3.UP)


func _physics_process(delta: float) -> void:
	if core == null or player == null:
		return
	_move_player(delta)
	_move_followers(delta)
	if not _commit_demo_positions():
		return
	combat_frame_accumulator += 1
	if combat_frame_accumulator < COMBAT_FRAMES_PER_TICK:
		return
	combat_frame_accumulator -= COMBAT_FRAMES_PER_TICK
	var tick_result: int = _advance_core_combat_tick()
	if tick_result < 0:
		hud.set_feedback("core combat tickに失敗しました: %s" % core.call("last_error"))
		return
	_refresh_hud()
	_refresh_telegraphs()


func _unhandled_input(event: InputEvent) -> void:
	if hud.handle_scroll_wheel(event):
		get_viewport().set_input_as_handled()
	elif event.is_action_pressed("zoom_in"):
		_adjust_camera_zoom(-CAMERA_ZOOM_STEP)
		get_viewport().set_input_as_handled()
	elif event.is_action_pressed("zoom_out"):
		_adjust_camera_zoom(CAMERA_ZOOM_STEP)
		get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		if _pick_entity_from_world(event.position):
			get_viewport().set_input_as_handled()
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_F:
				_advance_sense()
				get_viewport().set_input_as_handled()
			KEY_Q, KEY_1:
				_heal_selected()
				get_viewport().set_input_as_handled()
			KEY_2:
				_submit_skill("quick_heal")
				get_viewport().set_input_as_handled()
			KEY_3:
				_submit_skill("greater_heal")
				get_viewport().set_input_as_handled()
			KEY_4:
				_submit_skill("magic_bolt")
				get_viewport().set_input_as_handled()
			KEY_5:
				_submit_skill("regen")
				get_viewport().set_input_as_handled()
			KEY_6:
				_submit_skill("barrier")
				get_viewport().set_input_as_handled()
			KEY_7:
				_submit_skill("blessing")
				get_viewport().set_input_as_handled()
			KEY_8:
				_submit_skill("protection")
				get_viewport().set_input_as_handled()
			KEY_9:
				_submit_skill("poison")
				get_viewport().set_input_as_handled()
			KEY_0:
				_submit_skill("cleanse")
				get_viewport().set_input_as_handled()
			KEY_U:
				_submit_skill("resurrection")
				get_viewport().set_input_as_handled()
			KEY_M:
				_submit_skill("meditation")
				get_viewport().set_input_as_handled()
			KEY_T:
				_submit_skill("taunt")
				get_viewport().set_input_as_handled()
			KEY_R:
				_submit_skill("fade")
				get_viewport().set_input_as_handled()
			KEY_F1:
				_choose_target("player")
				get_viewport().set_input_as_handled()
			KEY_F2:
				_choose_target("tank")
				get_viewport().set_input_as_handled()
			KEY_F3:
				_choose_target("melee_dps")
				get_viewport().set_input_as_handled()
			KEY_F4:
				_choose_target("magic_dps")
				get_viewport().set_input_as_handled()
			KEY_E:
				_choose_target("training_enemy")
				get_viewport().set_input_as_handled()
			KEY_F5:
				_start_combat_session()
				get_viewport().set_input_as_handled()
			KEY_F6:
				_retreat_combat_session()
				get_viewport().set_input_as_handled()
			KEY_J:
				_order_follow()
				get_viewport().set_input_as_handled()
			KEY_K:
				_order_wait()
				get_viewport().set_input_as_handled()
			KEY_G:
				_order_gather()
				get_viewport().set_input_as_handled()
			KEY_B:
				_order_rest()
				get_viewport().set_input_as_handled()
			KEY_C:
				_set_camp_mode()
				get_viewport().set_input_as_handled()
			KEY_P:
				_set_mobile_mode()
				get_viewport().set_input_as_handled()
			KEY_ESCAPE:
				if not hud.close_open_dock():
					_cancel_cast()
				get_viewport().set_input_as_handled()


func _movement_input_direction() -> Vector3:
	if camera == null or get_viewport().gui_get_focus_owner() != null:
		return Vector3.ZERO
	var input_vector := Input.get_vector("move_left", "move_right", "move_forward", "move_back")
	var forward := -camera.global_basis.z
	forward.y = 0.0
	var right := camera.global_basis.x
	right.y = 0.0
	if forward.length_squared() > 0.0:
		forward = forward.normalized()
	if right.length_squared() > 0.0:
		right = right.normalized()
	var direction := right * input_vector.x + forward * -input_vector.y
	if direction.length_squared() > 1.0:
		direction = direction.normalized()
	return direction


func _move_player(delta: float) -> void:
	var movement := Vector3.ZERO
	if not knocked_out_roles.get("player", false):
		movement = _movement_input_direction()
	player.velocity.x = movement.x * PLAYER_SPEED
	player.velocity.z = movement.z * PLAYER_SPEED
	if player.is_on_floor():
		if player.velocity.y < 0.0:
			player.velocity.y = 0.0
	else:
		player.velocity.y -= GRAVITY * delta
	player.move_and_slide()


func _move_followers(delta: float) -> void:
	var actions_by_role: Dictionary = {}
	for action in core.call("npc_actions"):
		if action is Dictionary:
			var action_role := str(action.get("role", ""))
			match action_role:
				"melee": action_role = "melee_dps"
				"mage": action_role = "magic_dps"
				"enemy": action_role = "training_enemy"
			actions_by_role[action_role] = action
	for role in ["tank", "melee_dps", "magic_dps", "training_enemy"]:
		var body := party_nodes[role] as CharacterBody3D
		if knocked_out_roles.get(role, false):
			follower_status[role] = "knocked_out"
			_move_follower_body(body, Vector3.ZERO, delta)
			continue
		if role == "training_enemy":
			if actions_by_role.has(role):
				_move_npc_action(role, body, actions_by_role[role], delta)
			else:
				follower_status[role] = "idle"
				_move_follower_body(body, Vector3.ZERO, delta)
			continue
		if actions_by_role.has(role):
			_move_npc_action(role, body, actions_by_role[role], delta)
			continue
		follower_status[role] = "no_core_action"
		_move_follower_body(body, Vector3.ZERO, delta)


func _move_npc_action(role: String, body: CharacterBody3D, action: Dictionary, delta: float) -> void:
	var movement_kind: String = str(action.get("movement_kind", "stop"))
	if movement_kind == "stop":
		follower_status[role] = "stopped"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var destination_value: Variant = action.get("destination", null)
	if destination_value is Vector3:
		var destination: Vector3 = destination_value
		destination.y = body.global_position.y
		var to_destination := destination - body.global_position
		to_destination.y = 0.0
		if to_destination.length() <= 0.35:
			follower_status[role] = "arrived"
			_move_follower_body(body, Vector3.ZERO, delta)
			return
		var destination_agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
		destination_agent.target_desired_distance = 0.2
		_update_follow_target(role, destination_agent, destination)
		var destination_next := destination_agent.get_next_path_position()
		var destination_direction := destination_next - body.global_position
		destination_direction.y = 0.0
		if not destination_agent.is_target_reachable() or destination_agent.is_navigation_finished() or destination_direction.length_squared() <= 0.0001:
			follower_status[role] = "unreachable"
			_move_follower_body(body, Vector3.ZERO, delta)
			return
		var destination_steering := destination_direction.normalized()
		if role != "training_enemy":
			destination_steering += _party_separation(body, destination_steering) * PARTY_SEPARATION_WEIGHT
		follower_status[role] = movement_kind
		_move_follower_body(body, destination_steering.normalized(), delta)
		return
	var target_role: String = str(action.get("movement_target_role", ""))
	if target_role.is_empty() or not party_nodes.has(target_role):
		follower_status[role] = "no_target"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var target_body := party_nodes[target_role] as CharacterBody3D
	var target_position := target_body.global_position
	var preferred_range := float(action.get("preferred_range_m", 0.0))
	if movement_kind == "follow":
		preferred_range = maxf(preferred_range, FOLLOW_STOP_DISTANCE)
	var toward_target := target_position - body.global_position
	toward_target.y = 0.0
	var distance := toward_target.length()
	var is_combat_approach := movement_kind in ["approach", "reposition", "evade"]
	if is_combat_approach and distance <= preferred_range:
		follower_status[role] = "arrived"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	if not is_combat_approach and distance <= preferred_range + 0.3:
		follower_status[role] = "arrived"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var goal := target_position
	if preferred_range > 0.0 and distance > 0.001:
		var goal_range := maxf(preferred_range - 0.25, 0.0) if is_combat_approach else preferred_range
		goal -= toward_target.normalized() * goal_range
	goal.y = body.global_position.y
	var agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
	agent.target_desired_distance = 0.2 if is_combat_approach else 1.0
	_update_follow_target(role, agent, goal)
	var next_path_position: Vector3 = agent.get_next_path_position()
	var path_direction := next_path_position - body.global_position
	path_direction.y = 0.0
	if not agent.is_target_reachable() or agent.is_navigation_finished() or path_direction.length_squared() <= 0.0001:
		follower_status[role] = "unreachable"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var desired_direction := path_direction.normalized()
	var steering_direction := desired_direction
	if role != "training_enemy":
		steering_direction += _party_separation(body, desired_direction) * PARTY_SEPARATION_WEIGHT
	follower_status[role] = "moving"
	_move_follower_body(body, steering_direction.normalized(), delta)


func _party_separation(body: CharacterBody3D, desired_direction: Vector3) -> Vector3:
	var separation := Vector3.ZERO
	for other_role in PARTY_ROLES:
		var other := party_nodes[other_role] as CharacterBody3D
		if other == body:
			continue
		var away := body.global_position - other.global_position
		away.y = 0.0
		var distance := away.length()
		if distance > 0.001 and distance < PARTY_SEPARATION_DISTANCE:
			var lateral := away - desired_direction * away.dot(desired_direction)
			if lateral.length_squared() <= 0.0001:
				lateral = desired_direction.cross(Vector3.UP)
				if body.get_instance_id() < other.get_instance_id():
					lateral = -lateral
			separation += lateral.normalized() * ((PARTY_SEPARATION_DISTANCE - distance) / PARTY_SEPARATION_DISTANCE)
	return separation


func _move_follower_body(body: CharacterBody3D, direction: Vector3, delta: float) -> void:
	var agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
	body.velocity.x = direction.x * agent.max_speed
	body.velocity.z = direction.z * agent.max_speed
	if body.is_on_floor():
		if body.velocity.y < 0.0:
			body.velocity.y = 0.0
	else:
		body.velocity.y -= GRAVITY * delta
	body.move_and_slide()


func _update_follow_target(role: String, agent: NavigationAgent3D, target: Vector3) -> void:
	var current_frame := Engine.get_physics_frames()
	var should_update := not last_follow_targets.has(role)
	if not should_update:
		var previous_target: Vector3 = last_follow_targets[role]
		var moved_distance := previous_target.distance_to(target)
		var frames_since_update: int = current_frame - int(last_follow_target_frames[role])
		should_update = moved_distance >= FOLLOW_TARGET_UPDATE_DISTANCE and frames_since_update >= FOLLOW_TARGET_UPDATE_INTERVAL_FRAMES
	if not should_update:
		return
	agent.target_position = target
	last_follow_targets[role] = target
	last_follow_target_frames[role] = current_frame
	target_update_counts[role] = int(target_update_counts[role]) + 1
	follower_status[role] = "moving"


func _create_demo_entities() -> void:
	for role in PARTY_ROLES:
		party_nodes[role] = FieldBuilder.create_party_member(self, role, DEMO_SPAWN_POSITIONS[role])
	party_nodes["training_enemy"] = FieldBuilder.create_party_member(self, "training_enemy", DEMO_SPAWN_POSITIONS["training_enemy"])
	player = party_nodes["player"] as CharacterBody3D


func _create_selection_rings() -> void:
	for role in DEMO_ROLES:
		var ring := MeshInstance3D.new()
		ring.name = "SelectionRing"
		var mesh := TorusMesh.new()
		mesh.inner_radius = 0.72
		mesh.outer_radius = 0.88
		mesh.rings = 32
		mesh.ring_segments = 8
		ring.mesh = mesh
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		material.albedo_color = Color(0.22, 0.9, 0.82, 0.88) if role != "training_enemy" else Color(1.0, 0.48, 0.24, 0.88)
		ring.material_override = material
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		ring.position = Vector3(0.0, 0.045, 0.0)
		ring.visible = false
		(party_nodes[role] as CharacterBody3D).add_child(ring)
		selection_ring_nodes[role] = ring


func _sync_core_roster() -> bool:
	var roster: Array = core.call("demo_entities")
	if roster.size() != DEMO_ROLES.size():
		hud.set_feedback("core demo entityとGodot bodyの人数が一致しません。")
		return false
	entity_ids_by_role.clear()
	for member in roster:
		if not member is Dictionary:
			hud.set_feedback("core demo mappingが不正です。")
			return false
		var role: String = member.get("role", "")
		if not party_nodes.has(role) or entity_ids_by_role.has(role):
			hud.set_feedback("core roleがGodot bodyへ対応しません: %s" % role)
			return false
		var entity_id := int(member.get("id", -1))
		entity_ids_by_role[role] = entity_id
		(party_nodes[role] as CharacterBody3D).set_meta("entity_id", entity_id)
	for role in DEMO_ROLES:
		if not entity_ids_by_role.has(role):
			hud.set_feedback("core mappingにroleがありません: %s" % role)
			return false
	var rings_by_entity_id: Dictionary = {}
	for role in DEMO_ROLES:
		rings_by_entity_id[int(entity_ids_by_role[role])] = selection_ring_nodes[role]
	selection_ring_nodes = rings_by_entity_id
	return _commit_demo_positions()


func _commit_party_positions() -> bool:
	var positions := PackedVector3Array()
	for role in PARTY_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_party_positions", positions):
		return true
	hud.set_feedback("party位置同期に失敗しました: %s" % core.call("last_error"))
	return false


func _commit_demo_positions() -> bool:
	var positions := PackedVector3Array()
	for role in DEMO_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_demo_positions", positions):
		return true
	hud.set_feedback("demo位置同期に失敗しました: %s" % core.call("last_error"))
	return false


func _collect_combat_los() -> PackedInt64Array:
	var results := PackedInt64Array()
	var space := get_world_3d().direct_space_state
	for source_role in DEMO_ROLES:
		for target_role in DEMO_ROLES:
			if source_role == target_role:
				continue
			var source := party_nodes[source_role] as CharacterBody3D
			var target := party_nodes[target_role] as CharacterBody3D
			var ray := PhysicsRayQueryParameters3D.create(
				source.global_position + Vector3(0.0, 1.0, 0.0),
				target.global_position + Vector3(0.0, 1.0, 0.0)
			)
			ray.collision_mask = 1
			ray.exclude = [source.get_rid(), target.get_rid()]
			var hit := space.intersect_ray(ray)
			results.append(int(entity_ids_by_role[source_role]))
			results.append(int(entity_ids_by_role[target_role]))
			results.append(0 if hit.is_empty() else 1)
	return results


func _collect_npc_spatial_results() -> Dictionary:
	var packed_ids := PackedInt64Array()
	var packed_values := PackedFloat64Array()
	if core == null or navigation_region == null:
		return {"ids": packed_ids, "values": packed_values}
	var navigation_map: RID = navigation_region.get_navigation_map()
	var space := get_world_3d().direct_space_state
	var queries: Array = core.call("npc_spatial_queries")
	for query in queries:
		if not query is Dictionary:
			continue
		var actor_id := int(query.get("actor_id", -1))
		var target_id := int(query.get("target_id", -1))
		var actor_role := _role_for_entity_id(actor_id)
		var target_role := _role_for_entity_id(target_id)
		if actor_role.is_empty() or target_role.is_empty():
			continue
		var actor := party_nodes[actor_role] as CharacterBody3D
		var target := party_nodes[target_role] as CharacterBody3D
		var candidate_positions: PackedVector3Array = query.get("candidates", PackedVector3Array())
		if candidate_positions.is_empty():
			packed_ids.append(actor_id)
			packed_ids.append(target_id)
			packed_ids.append(-1)
			packed_ids.append(-1)
			packed_values.append(0.0)
			packed_values.append(0.0)
			packed_values.append(0.0)
			packed_values.append(0.0)
			continue
		for raw_candidate in candidate_positions:
			var candidate := NavigationServer3D.map_get_closest_point(navigation_map, raw_candidate)
			var reachable := candidate.distance_to(raw_candidate) <= 0.8
			var route_length := 0.0
			if reachable:
				var path: PackedVector3Array = NavigationServer3D.map_get_path(navigation_map, actor.global_position, candidate, true)
				if path.is_empty():
					reachable = actor.global_position.distance_to(candidate) <= 0.45
				else:
					if path[path.size() - 1].distance_to(candidate) > 0.8:
						reachable = false
					for path_index in range(1, path.size()):
						route_length += path[path_index - 1].distance_to(path[path_index])
			var ray := PhysicsRayQueryParameters3D.create(
				candidate + Vector3(0.0, 1.0, 0.0),
				target.global_position + Vector3(0.0, 1.0, 0.0)
			)
			ray.collision_mask = 1
			ray.exclude = [actor.get_rid(), target.get_rid()]
			var hit := space.intersect_ray(ray)
			packed_ids.append(actor_id)
			packed_ids.append(target_id)
			packed_ids.append(1 if reachable else 0)
			packed_ids.append(0 if hit.is_empty() else 1)
			packed_values.append(candidate.x)
			packed_values.append(candidate.y)
			packed_values.append(candidate.z)
			packed_values.append(route_length)
	return {"ids": packed_ids, "values": packed_values}


func _refresh_telegraphs() -> void:
	if core == null:
		_apply_telegraph_specs([])
		return
	_apply_telegraph_specs(core.call("perceived_telegraphs"))


func _apply_telegraph_specs(warnings: Array) -> void:
	var active_ids: Dictionary = {}
	for warning in warnings:
		if not warning is Dictionary or warning.get("shape", "") != "cone":
			continue
		var visual_id := int(warning.get("id", -1))
		if visual_id < 0:
			continue
		var center: Vector3 = warning.get("center", Vector3.ZERO)
		var direction: Vector3 = warning.get("direction", Vector3.FORWARD)
		direction.y = 0.0
		if direction.length_squared() <= 0.0001:
			direction = Vector3.FORWARD
		direction = direction.normalized()
		var range_m := float(warning.get("range_m", 0.0))
		var half_angle := float(warning.get("half_angle_degrees", 0.0))
		if range_m <= 0.0 or half_angle <= 0.0:
			continue
		active_ids[visual_id] = true
		var visual := telegraph_nodes.get(visual_id) as MeshInstance3D
		if visual == null or not is_instance_valid(visual):
			visual = _create_telegraph_visual(visual_id, range_m, half_angle)
			telegraph_nodes[visual_id] = visual
		else:
			var old_shape: Vector2 = visual.get_meta("shape_signature", Vector2(-1.0, -1.0))
			if old_shape != Vector2(range_m, half_angle):
				_build_telegraph_mesh(visual.mesh as ImmediateMesh, range_m, half_angle)
				visual.set_meta("shape_signature", Vector2(range_m, half_angle))
		visual.global_position = center + Vector3.UP * 0.06
		visual.look_at(visual.global_position + direction, Vector3.UP)
		visual.set_meta("remaining_ticks", int(warning.get("remaining_ticks", -1)))
		telegraph_specifications[visual_id] = warning.duplicate(true)
	for visual_id in telegraph_nodes.keys():
		if not active_ids.has(visual_id):
			var old_visual := telegraph_nodes[visual_id] as MeshInstance3D
			if is_instance_valid(old_visual):
				old_visual.queue_free()
			telegraph_nodes.erase(visual_id)
			telegraph_specifications.erase(visual_id)
	hud.apply_telegraphs(warnings)


func _create_telegraph_visual(visual_id: int, range_m: float, half_angle: float) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = "Telegraph_%d" % visual_id
	var mesh := ImmediateMesh.new()
	visual.mesh = mesh
	visual.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	visual.set_meta("shape_signature", Vector2(range_m, half_angle))
	_build_telegraph_mesh(mesh, range_m, half_angle)
	add_child(visual)
	return visual


func _build_telegraph_mesh(mesh: ImmediateMesh, range_m: float, half_angle: float) -> void:
	mesh.clear_surfaces()
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color = Color(0.95, 0.08, 0.05, 0.3)
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, material)
	for index in 24:
		var first_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index) / 24.0)
		var second_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index + 1) / 24.0)
		var forward := Vector3(0.0, 0.0, -1.0)
		var first := forward.rotated(Vector3.UP, first_angle) * range_m
		var second := forward.rotated(Vector3.UP, second_angle) * range_m
		mesh.surface_add_vertex(Vector3.ZERO)
		mesh.surface_add_vertex(first)
		mesh.surface_add_vertex(second)
	mesh.surface_end()


func _clear_telegraphs() -> void:
	for visual in telegraph_nodes.values():
		if is_instance_valid(visual):
			(visual as MeshInstance3D).queue_free()
	telegraph_nodes.clear()
	telegraph_specifications.clear()
	if hud != null:
		hud.apply_telegraphs([])


func _advance_core_combat_tick() -> int:
	var spatial: Dictionary = _collect_npc_spatial_results()
	var result := int(core.call(
		"advance_combat_tick_with_space",
		_collect_combat_los(),
		spatial.get("ids", PackedInt64Array()),
		spatial.get("values", PackedFloat64Array())
	))
	if result >= 0:
		_consume_combat_feedback()
	return result


func _role_for_entity_id(entity_id: int) -> String:
	for role in entity_ids_by_role:
		if int(entity_ids_by_role[role]) == entity_id:
			return str(role)
	return ""


func query_line_of_sight(source_role: String, target_role: String, max_distance_m: float) -> Dictionary:
	if core == null or not party_nodes.has(source_role) or not party_nodes.has(target_role):
		return {"error": "entity role is unavailable"}
	if not entity_ids_by_role.has(source_role) or not entity_ids_by_role.has(target_role):
		return {"error": "entity ID mapping is unavailable"}
	if not _commit_demo_positions():
		return {"error": "position commit failed: %s" % core.call("last_error")}
	var source := party_nodes[source_role] as CharacterBody3D
	var target := party_nodes[target_role] as CharacterBody3D
	var ray := PhysicsRayQueryParameters3D.create(
		source.global_position + Vector3(0.0, 1.0, 0.0),
		target.global_position + Vector3(0.0, 1.0, 0.0)
	)
	ray.collision_mask = 1
	ray.exclude = [source.get_rid(), target.get_rid()]
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	return core.call("evaluate_target_space", int(entity_ids_by_role[source_role]), int(entity_ids_by_role[target_role]), max_distance_m, hit.is_empty())


func _adjust_camera_zoom(amount: float) -> void:
	if camera != null:
		camera.size = clampf(camera.size + amount, CAMERA_ZOOM_MIN, CAMERA_ZOOM_MAX)


func _load_core() -> bool:
	var extension_path := ProjectSettings.globalize_path(EXTENSION_RESOURCE)
	var loaded_extensions := GDExtensionManager.get_loaded_extensions()
	if not loaded_extensions.has(EXTENSION_RESOURCE) and not loaded_extensions.has(extension_path):
		var result := GDExtensionManager.load_extension(extension_path)
		if result != GDExtensionManager.LOAD_STATUS_OK and result != GDExtensionManager.LOAD_STATUS_ALREADY_LOADED:
			push_error("Could not load HealerDuty GDExtension. Status: %s" % result)
			return false
	core = ClassDB.instantiate(&"HealerCore")
	if core == null:
		push_error("HealerCore class was not registered by the Rust GDExtension.")
		return false
	return true


func _advance_sense() -> void:
	if core == null:
		return
	var stage: String = core.call("advance_sense_stage")
	if stage.is_empty():
		hud.set_feedback("感知段階を更新できませんでした。")
		return
	hud.set_feedback("感知を%sへ切り替えました。" % _sense_stage_text(stage))
	_refresh_hud()


func _set_perception_axis(axis: String, tier: String) -> void:
	if core == null:
		return
	if not core.call("set_perception_axis", axis, tier):
		hud.set_feedback("%s感知を変更できませんでした。" % _perception_axis_text(axis))
		return
	hud.set_feedback("%s感知を%sにしました。" % [_perception_axis_text(axis), _perception_tier_text(axis, tier)])
	_refresh_hud()


func _advance_perception_axis(axis: String) -> void:
	if core == null:
		return
	var tier := str(core.call("advance_perception_axis", axis))
	if tier.is_empty():
		hud.set_feedback("%s感知を進められませんでした。" % _perception_axis_text(axis))
		return
	hud.set_feedback("%s感知を%sにしました。" % [_perception_axis_text(axis), _perception_tier_text(axis, tier)])
	_refresh_hud()


func _reset_perception_axis(axis: String) -> void:
	if core == null:
		return
	if not core.call("reset_perception_axis", axis):
		hud.set_feedback("%s感知を初期化できませんでした。" % _perception_axis_text(axis))
		return
	hud.set_feedback("%s感知だけを初期化しました。" % _perception_axis_text(axis))
	_refresh_hud()


func _perception_axis_text(axis: String) -> String:
	match axis:
		"hp": return "生命"
		"mana": return "魔力"
		"statuses": return "状態"
		"threat": return "敵意"
		"telegraph": return "予兆"
		_: return axis


func _perception_tier_text(axis: String, tier: String) -> String:
	if tier in ["none", "untrained"]:
		return "未習得"
	if tier == "life_sense":
		return "生命"
	if tier == "basic":
		return "基本"
	return "精密"


func _sense_stage_text(stage: String) -> String:
	match stage:
		"untrained": return "未習得"
		"life_sense": return "生命感知"
		"precise": return "精密感知"
		_: return stage


func _choose_target(role: String) -> void:
	if not entity_ids_by_role.has(role):
		hud.set_feedback("対象を選択できません。")
		return
	_select_entity(int(entity_ids_by_role[role]))


func _select_entity(entity_id: int) -> void:
	if core == null:
		return
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			selected_entity_id = entity_id
			_refresh_hud()
			return
	hud.set_feedback("その対象は現在選択できません。")
	selected_entity_id = int(entity_ids_by_role.get("player", -1))
	_refresh_hud()


func _pick_entity_from_world(screen_position: Vector2) -> bool:
	if camera == null:
		return false
	var ray_origin := camera.project_ray_origin(screen_position)
	var ray_end := ray_origin + camera.project_ray_normal(screen_position) * 300.0
	var query := PhysicsRayQueryParameters3D.create(ray_origin, ray_end)
	query.collision_mask = 3
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return false
	var collider := hit.get("collider") as Node
	while collider != null and collider != self:
		if collider.has_meta("entity_id"):
			_select_entity(int(collider.get_meta("entity_id")))
			return true
		collider = collider.get_parent()
	return false


func _heal_selected() -> void: _submit_skill("basic_heal")


func _submit_skill(skill_id: String) -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	var presentation: Dictionary = hud.skill_presentation(skill_id)
	if presentation.is_empty():
		hud.set_feedback("このスキルは現在のcontentにありません。")
		return
	var player_id := int(entity_ids_by_role["player"])
	var target_id := player_id if str(presentation.get("target_rule", "")) == "self_only" else selected_entity_id
	if target_id < 0:
		hud.set_feedback("対象を選択してください。")
		return
	var role := _role_for_entity_id(target_id)
	var queued: bool = core.call("queue_skill", player_id, target_id, skill_id)
	if queued:
		hud.set_feedback("%sへ%sを要求しました。" % [
			"自分" if target_id == player_id else _role_text(role),
			str(presentation.get("display_name", skill_id)),
		])
	else:
		hud.set_feedback("スキル要求を受け付けられませんでした。")


func _cancel_cast() -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	if core.call("queue_cancel_cast", int(entity_ids_by_role["player"])):
		hud.set_feedback("詠唱中断を要求しました。")


func _damage_ally() -> void:
	if core != null and core.call("queue_practice_damage"):
		hud.set_feedback("訓練ダメージを要求しました。")


func _poison_ally() -> void:
	if core != null and core.call("queue_practice_poison"):
		hud.set_feedback("Tankへ訓練用の毒を要求しました。")


func _reset_training() -> void:
	if core == null:
		return
	core.call("reset_training")
	hud.clear_combat_log()
	_clear_floating_numbers()
	_clear_telegraphs()
	last_perception_tiers = core.call("perception_tiers")
	for role in DEMO_ROLES:
		var body := party_nodes[role] as CharacterBody3D
		body.global_position = DEMO_SPAWN_POSITIONS[role]
		body.velocity = Vector3.ZERO
		var agent := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
		if agent != null:
			agent.target_position = body.global_position
	last_follow_targets.clear()
	last_follow_target_frames.clear()
	target_update_counts = {"tank": 0, "melee_dps": 0, "magic_dps": 0, "training_enemy": 0}
	follower_status = {"tank": "waiting", "melee_dps": "waiting", "magic_dps": "waiting", "training_enemy": "idle"}
	knocked_out_roles.clear()
	combat_frame_accumulator = 0
	if not _commit_demo_positions():
		return
	_refresh_telegraphs()
	selected_entity_id = int(entity_ids_by_role.get("tank", -1))
	hud.set_feedback("練習状態を初期化しました。")
	_refresh_hud()


func _start_combat_session() -> void:
	if core == null:
		return
	var selected_id := selected_entity_id
	if selected_id < 0:
		selected_id = -1
	else:
		var selected_entity: Dictionary = {}
		for entity in core.call("perception_view").get("entities", []):
			if entity is Dictionary and int(entity.get("id", -1)) == selected_id:
				selected_entity = entity
				break
		if not selected_entity.is_empty() and str(selected_entity.get("faction", "")) == "ally" and bool(selected_entity.get("alive", true)):
			selected_id = int(entity_ids_by_role.get("training_enemy", -1))
	if core.call("attack_selected_or_training", selected_id):
		hud.set_feedback("戦闘を開始しました。")
	else:
		hud.set_feedback(_core_feedback("戦闘を開始できませんでした。"))
	_refresh_hud()


func _retreat_combat_session() -> void:
	if core == null:
		return
	if core.call("request_combat_retreat"):
		hud.set_feedback("撤退を要求しました。")
		_refresh_telegraphs()
	else:
		hud.set_feedback(_core_feedback("撤退を受け付けられませんでした。"))
	_refresh_hud()


func _core_feedback(fallback: String) -> String:
	var reason := str(core.call("last_error"))
	return reason if not reason.is_empty() else fallback


func _refresh_hud() -> void:
	if core == null:
		return
	var view: Dictionary = core.call("perception_view")
	var current_tiers: Dictionary = view.get("perception_tiers", {})
	if not last_perception_tiers.is_empty() and _perception_tiers_were_lowered(last_perception_tiers, current_tiers):
		hud.clear_combat_log()
		_clear_floating_numbers()
		_refresh_telegraphs()
	last_perception_tiers = current_tiers.duplicate(true)
	var entities: Array = view.get("entities", [])
	knocked_out_roles.clear()
	var entity_ids: Dictionary = {}
	for value in entities:
		if not value is Dictionary:
			continue
		entity_ids[int(value.get("id", -1))] = true
		var role: String = value.get("role", "")
		var is_alive: bool = value.get("alive", true)
		if not is_alive:
			knocked_out_roles[role] = true
		_update_knockout_visual(role, not is_alive)
	if not entity_ids.has(selected_entity_id):
		selected_entity_id = int(entity_ids_by_role.get("player", -1))
	if not entity_ids.has(selected_entity_id):
		selected_entity_id = -1
	for ring_id in selection_ring_nodes:
		(selection_ring_nodes[ring_id] as MeshInstance3D).visible = int(ring_id) == selected_entity_id
	var session: Dictionary = core.call("combat_session_summary")
	var report: Dictionary = core.call("combat_report")
	var party: Dictionary = core.call("party_state")
	var player_id := int(entity_ids_by_role.get("player", -1))
	var combat_status: Dictionary = core.call("combat_status", player_id) if player_id >= 0 else {}
	hud.apply_view(view, selected_entity_id, session, report, party, combat_status, int(core.call("current_tick")))
	_refresh_npc_ai()


func _perception_tiers_were_lowered(previous: Dictionary, current: Dictionary) -> bool:
	for axis in ["hp", "mana", "statuses", "threat", "telegraph"]:
		var old_tier := str(previous.get(axis, "untrained" if axis == "hp" else "none"))
		var new_tier := str(current.get(axis, "untrained" if axis == "hp" else "none"))
		if _perception_tier_rank(axis, new_tier) < _perception_tier_rank(axis, old_tier):
			return true
	return false


func _perception_tier_rank(axis: String, tier: String) -> int:
	match tier:
		"life_sense", "basic": return 1
		"precise": return 2
		_: return 0


func _refresh_npc_ai() -> void:
	if core == null or not hud.is_practice_open():
		return
	var actions: Array = core.call("npc_actions")
	hud.apply_diagnostics(actions, int(core.call("current_tick")))


func _apply_party_order(order: String) -> void:
	if core == null:
		return
	var target_id := int(entity_ids_by_role.get("training_enemy", -1))
	if not core.call("set_party_order", order, target_id):
		hud.set_feedback(_core_feedback("その指示は現在受け付けられません。"))
	else:
		hud.set_feedback("指示を%sにしました。" % _order_name(order))
	_refresh_hud()


func _order_follow() -> void: _apply_party_order("follow")
func _order_wait() -> void: _apply_party_order("wait")
func _order_gather() -> void: _apply_party_order("gather")
func _order_rest() -> void: _apply_party_order("rest")


func _set_camp_mode() -> void:
	_apply_hunting_mode("camp")


func _set_mobile_mode() -> void:
	_apply_hunting_mode("move_with_player")


func _apply_hunting_mode(mode: String) -> void:
	if core == null:
		return
	if core.call("set_party_hunting_mode", mode):
		hud.set_feedback("狩りモードを%sにしました。" % ("定点" if mode == "camp" else "移動"))
	else:
		hud.set_feedback(_core_feedback("狩りモードを変更できませんでした。"))
	_refresh_hud()


func _order_name(order: String) -> String:
	match order:
		"follow": return "Follow"
		"wait": return "Wait"
		"gather": return "Gather"
		"attack": return "Attack"
		"retreat": return "Retreat"
		"rest": return "Rest"
		_: return order


func _outcome_text(outcome: String) -> String:
	match outcome:
		"victory": return "勝利"
		"defeat": return "全滅"
		"retreat": return "撤退"
		"interrupted": return "中断"
		_: return outcome


func _update_knockout_visual(role: String, knocked_out: bool) -> void:
	if not party_nodes.has(role):
		return
	var body := party_nodes[role] as CharacterBody3D
	var body_mesh := body.get_node_or_null("ProfessionBody") as MeshInstance3D
	if body_mesh != null and body_mesh.material_override is StandardMaterial3D:
		var material := body_mesh.material_override as StandardMaterial3D
		if not body_mesh.has_meta("alive_color"):
			body_mesh.set_meta("alive_color", material.albedo_color)
		var flash_active := body_mesh.has_meta("feedback_flash_until") and int(body_mesh.get_meta("feedback_flash_until")) > Time.get_ticks_msec()
		if knocked_out:
			material.albedo_color = Color(0.34, 0.36, 0.38)
		elif flash_active:
			material.albedo_color = body_mesh.get_meta("feedback_flash_color", body_mesh.get_meta("alive_color"))
		else:
			material.albedo_color = body_mesh.get_meta("alive_color")
			if body_mesh.has_meta("feedback_flash_until"):
				body_mesh.remove_meta("feedback_flash_until")
				body_mesh.remove_meta("feedback_flash_color")
		body_mesh.rotation.z = PI / 2.0 if knocked_out else 0.0
		body_mesh.position.y = 0.46 if knocked_out else 0.84
	var role_label := body.get_node_or_null("RoleLabel") as Label3D
	if role_label != null:
		role_label.text = "%s [KO]" % _role_text(role) if knocked_out else _role_text(role)
		role_label.position.y = 1.05 if knocked_out else 2.05
	for detail_name in ["Shield", "Blade", "Staff"]:
		var detail := body.get_node_or_null(detail_name)
		if detail != null:
			detail.visible = not knocked_out


func _consume_combat_feedback() -> void:
	if core == null:
		return
	var events: Array = core.call("consume_combat_feedback")
	for event in events:
		if not event is Dictionary:
			continue
		var message := str(hud.append_combat_feedback(event))
		_show_combat_event_visual(event)
		var kind := str(event.get("kind", ""))
		if kind == "request_rejected" or (str(event.get("source_role", "")) == "player" and kind in ["cast_started", "cast_completed", "cast_cancelled"]):
			hud.set_feedback(message)


func _show_combat_event_visual(event: Dictionary) -> void:
	var kind := str(event.get("kind", ""))
	var role := str(event.get("target_role", ""))
	if role.is_empty() and event.has("target_id"):
		role = _role_for_entity_id(int(event["target_id"]))
	var tint := Color(1.0, 0.3, 0.22, 1.0)
	match kind:
		"heal", "revived": tint = Color(0.25, 1.0, 0.52, 1.0)
		"shield_absorbed": tint = Color(0.3, 0.86, 1.0, 1.0)
		"status_applied", "status_removed", "cleansed": tint = Color(0.76, 0.55, 1.0, 1.0)
		"knocked_out": tint = Color(1.0, 0.45, 0.25, 1.0)
		"damage": tint = Color(1.0, 0.32, 0.22, 1.0)
		_: return
	if not role.is_empty():
		_flash_actor(role, tint)
	if event.has("amount") and kind in ["damage", "heal", "shield_absorbed"]:
		var number := str(int(event["amount"]))
		if kind == "damage":
			number = "−" + number
		elif kind == "heal":
			number = "+" + number
		else:
			number = "盾 " + number
		_spawn_floating_number(role, number, tint, int(event.get("sequence", 0)))


func _flash_actor(role: String, tint: Color) -> void:
	if not party_nodes.has(role):
		return
	var body := party_nodes[role] as CharacterBody3D
	var mesh := body.get_node_or_null("ProfessionBody") as MeshInstance3D
	if mesh == null or not mesh.material_override is StandardMaterial3D:
		return
	if not mesh.has_meta("alive_color"):
		mesh.set_meta("alive_color", (mesh.material_override as StandardMaterial3D).albedo_color)
	if not mesh.has_meta("feedback_material_local"):
		mesh.material_override = (mesh.material_override as StandardMaterial3D).duplicate()
		mesh.set_meta("feedback_material_local", true)
	mesh.set_meta("feedback_flash_color", tint)
	mesh.set_meta("feedback_flash_until", Time.get_ticks_msec() + 360)


func _spawn_floating_number(role: String, text: String, color: Color, sequence: int) -> void:
	if not party_nodes.has(role):
		return
	for index in range(floating_number_nodes.size() - 1, -1, -1):
		if not is_instance_valid(floating_number_nodes[index]):
			floating_number_nodes.remove_at(index)
	if floating_number_nodes.size() >= 6:
		var oldest: Label3D = floating_number_nodes.pop_front()
		if is_instance_valid(oldest):
			oldest.queue_free()
	var body := party_nodes[role] as CharacterBody3D
	var label := Label3D.new()
	label.name = "CombatNumber"
	label.text = text
	label.font_size = 34
	label.outline_size = 7
	label.modulate = color
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.no_depth_test = true
	label.position = Vector3(float((sequence % 3) - 1) * 0.22, 2.55, 0.0)
	body.add_child(label)
	floating_number_nodes.append(label)
	var tween := create_tween()
	tween.set_parallel(true)
	tween.tween_property(label, "position:y", label.position.y + 0.7, 0.85).set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_OUT)
	tween.tween_property(label, "modulate", Color(color.r, color.g, color.b, 0.0), 0.85)
	tween.chain().tween_callback(label.queue_free)


func _clear_floating_numbers() -> void:
	for label in floating_number_nodes:
		if is_instance_valid(label):
			label.queue_free()
	floating_number_nodes.clear()


func _role_text(role: String) -> String:
	match role:
		"player": return "ヒーラー"
		"tank": return "Tank"
		"melee", "melee_dps": return "Melee"
		"mage", "magic_dps": return "Mage"
		"enemy", "training_enemy": return "訓練敵"
		_: return role
