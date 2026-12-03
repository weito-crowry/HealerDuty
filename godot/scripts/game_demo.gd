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
const SKILL_IDS := ["basic_heal", "quick_heal", "greater_heal", "magic_bolt"]
const DEMO_SPAWN_POSITIONS := {
	"player": Vector3(-7.0, 0.0, 3.0),
	"tank": Vector3(-9.0, 0.0, 3.0),
	"melee_dps": Vector3(-8.0, 0.0, 5.0),
	"magic_dps": Vector3(-6.0, 0.0, 5.0),
	"training_enemy": Vector3(-7.0, 0.0, 11.0),
}

@onready var ally_hp_label: Label = $HUD/Panel/Rows/AllyHP
@onready var player_mp_label: Label = $HUD/Panel/Rows/PlayerMP
@onready var self_status_label: Label = $HUD/Panel/Rows/SelfStatuses
@onready var enemy_target_label: Label = $HUD/Panel/Rows/EnemyTarget
@onready var cast_status_label: Label = $HUD/Panel/Rows/CastStatus
@onready var cooldown_status_label: Label = $HUD/Panel/Rows/CooldownStatus
@onready var tick_label: Label = $HUD/Panel/Rows/Tick
@onready var npc_ai_label: Label = $HUD/Panel/Rows/NpcAI
@onready var sense_button: Button = $HUD/Panel/Rows/Buttons/SenseButton
@onready var heal_button: Button = $HUD/Panel/Rows/Buttons/HealButton
@onready var damage_button: Button = $HUD/Panel/Rows/Buttons/DamageButton
@onready var poison_button: Button = $HUD/Panel/Rows/Buttons/PoisonButton
@onready var self_button: Button = $HUD/Panel/Rows/TargetButtons/SelfButton
@onready var tank_button: Button = $HUD/Panel/Rows/TargetButtons/TankButton
@onready var melee_button: Button = $HUD/Panel/Rows/TargetButtons/MeleeButton
@onready var mage_button: Button = $HUD/Panel/Rows/TargetButtons/MageButton
@onready var enemy_button: Button = $HUD/Panel/Rows/TargetButtons/EnemyButton
@onready var quick_heal_button: Button = $HUD/Panel/Rows/SkillButtons/QuickHealButton
@onready var greater_heal_button: Button = $HUD/Panel/Rows/SkillButtons/GreaterHealButton
@onready var magic_bolt_button: Button = $HUD/Panel/Rows/SkillButtons/MagicBoltButton
@onready var cancel_button: Button = $HUD/Panel/Rows/UtilityButtons/CancelButton
@onready var reset_button: Button = $HUD/Panel/Rows/UtilityButtons/ResetButton
@onready var start_combat_button: Button = $HUD/Panel/Rows/UtilityButtons/StartCombatButton
@onready var retreat_button: Button = $HUD/Panel/Rows/UtilityButtons/RetreatButton
@onready var follow_order_button: Button = $HUD/Panel/Rows/OrderButtons/FollowOrderButton
@onready var wait_order_button: Button = $HUD/Panel/Rows/OrderButtons/WaitOrderButton
@onready var gather_order_button: Button = $HUD/Panel/Rows/OrderButtons/GatherOrderButton
@onready var rest_order_button: Button = $HUD/Panel/Rows/OrderButtons/RestOrderButton
@onready var camp_mode_button: Button = $HUD/Panel/Rows/OrderButtons/CampModeButton
@onready var mobile_mode_button: Button = $HUD/Panel/Rows/OrderButtons/MobileModeButton
@onready var resurrection_button: Button = $HUD/Panel/Rows/SkillButtons/ResurrectionButton
@onready var status_label: Label = $HUD/Panel/Rows/Status
@onready var combat_session_label: Label = $HUD/Panel/Rows/CombatSession

var core: Object
var player: CharacterBody3D
var camera: Camera3D
var navigation_region: NavigationRegion3D
var party_nodes: Dictionary = {}
var entity_ids_by_role: Dictionary = {}
var knocked_out_roles: Dictionary = {}
var selected_target_role := "tank"
var combat_frame_accumulator := 0
var last_follow_targets: Dictionary = {}
var last_follow_target_frames: Dictionary = {}
var target_update_counts := {"tank": 0, "melee_dps": 0, "magic_dps": 0, "training_enemy": 0}
var follower_status := {"tank": "waiting", "melee_dps": "waiting", "magic_dps": "waiting"}
var telegraph_nodes: Array[MeshInstance3D] = []


func _ready() -> void:
	navigation_region = FieldBuilder.build(self)
	_create_demo_entities()
	camera = FieldBuilder.create_camera(self, player.global_position)
	_connect_hud()
	_disable_hud_focus($HUD)
	if _load_core():
		if not core.call("initialize_demo"):
			status_label.text = "デモ初期化に失敗しました: %s" % core.call("last_error")
			return
		if not _sync_core_roster():
			return
		_refresh_hud()
	else:
		status_label.text = "Rust GDExtensionを読み込めません。先に build-godot.ps1 を実行してください。"


func _connect_hud() -> void:
	sense_button.pressed.connect(_advance_sense)
	heal_button.pressed.connect(_heal_selected)
	damage_button.pressed.connect(_damage_ally)
	poison_button.pressed.connect(_poison_ally)
	self_button.pressed.connect(_select_player_target)
	tank_button.pressed.connect(_select_tank_target)
	melee_button.pressed.connect(_select_melee_target)
	mage_button.pressed.connect(_select_mage_target)
	enemy_button.pressed.connect(_select_enemy_target)
	quick_heal_button.pressed.connect(_quick_heal)
	greater_heal_button.pressed.connect(_greater_heal)
	magic_bolt_button.pressed.connect(_magic_bolt)
	cancel_button.pressed.connect(_cancel_cast)
	reset_button.pressed.connect(_reset_training)
	start_combat_button.pressed.connect(_start_combat_session)
	retreat_button.pressed.connect(_retreat_combat_session)
	follow_order_button.pressed.connect(_order_follow)
	wait_order_button.pressed.connect(_order_wait)
	gather_order_button.pressed.connect(_order_gather)
	rest_order_button.pressed.connect(_order_rest)
	camp_mode_button.pressed.connect(_set_camp_mode)
	mobile_mode_button.pressed.connect(_set_mobile_mode)
	resurrection_button.pressed.connect(_revive_selected)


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
		status_label.text = "core combat tickに失敗しました: %s" % core.call("last_error")
		return
	_refresh_hud()
	_refresh_combat_feedback()
	_refresh_telegraphs()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("zoom_in"):
		_adjust_camera_zoom(-CAMERA_ZOOM_STEP)
		get_viewport().set_input_as_handled()
	elif event.is_action_pressed("zoom_out"):
		_adjust_camera_zoom(CAMERA_ZOOM_STEP)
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
				_revive_selected()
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


func _sync_core_roster() -> bool:
	var roster: Array = core.call("demo_entities")
	if roster.size() != DEMO_ROLES.size():
		status_label.text = "core demo entityとGodot bodyの人数が一致しません。"
		return false
	entity_ids_by_role.clear()
	for member in roster:
		if not member is Dictionary:
			status_label.text = "core demo mappingが不正です。"
			return false
		var role: String = member.get("role", "")
		if not party_nodes.has(role) or entity_ids_by_role.has(role):
			status_label.text = "core roleがGodot bodyへ対応しません: %s" % role
			return false
		entity_ids_by_role[role] = member.get("id", -1)
	for role in DEMO_ROLES:
		if not entity_ids_by_role.has(role):
			status_label.text = "core mappingにroleがありません: %s" % role
			return false
	return _commit_demo_positions()


func _commit_party_positions() -> bool:
	var positions := PackedVector3Array()
	for role in PARTY_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_party_positions", positions):
		return true
	status_label.text = "party位置同期に失敗しました: %s" % core.call("last_error")
	return false


func _commit_demo_positions() -> bool:
	var positions := PackedVector3Array()
	for role in DEMO_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_demo_positions", positions):
		return true
	status_label.text = "demo位置同期に失敗しました: %s" % core.call("last_error")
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
	for node in telegraph_nodes:
		if is_instance_valid(node):
			node.queue_free()
	telegraph_nodes.clear()
	if core == null:
		return
	for warning in core.call("telegraph_visuals"):
		if not warning is Dictionary or warning.get("shape", "") != "cone":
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
		var mesh := ImmediateMesh.new()
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		material.albedo_color = Color(0.95, 0.08, 0.05, 0.3)
		material.cull_mode = BaseMaterial3D.CULL_DISABLED
		mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, material)
		for index in 24:
			var first_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index) / 24.0)
			var second_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index + 1) / 24.0)
			var first := direction.rotated(Vector3.UP, first_angle) * range_m
			var second := direction.rotated(Vector3.UP, second_angle) * range_m
			mesh.surface_add_vertex(Vector3.ZERO)
			mesh.surface_add_vertex(first)
			mesh.surface_add_vertex(second)
		mesh.surface_end()
		var visual := MeshInstance3D.new()
		visual.mesh = mesh
		visual.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(visual)
		visual.global_position = center + Vector3.UP * 0.06
		telegraph_nodes.append(visual)


func _advance_core_combat_tick() -> int:
	var spatial: Dictionary = _collect_npc_spatial_results()
	return int(core.call(
		"advance_combat_tick_with_space",
		_collect_combat_los(),
		spatial.get("ids", PackedInt64Array()),
		spatial.get("values", PackedFloat64Array())
	))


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
		status_label.text = "感知段階を更新できませんでした。"
		return
	sense_button.text = "感知: %s (F)" % _sense_stage_text(stage)
	status_label.text = "観測Viewを更新しました。"
	_refresh_hud()


func _sense_stage_text(stage: String) -> String:
	match stage:
		"untrained": return "未習得"
		"life_sense": return "生命感知"
		"precise": return "精密感知"
		_: return stage


func _select_player_target() -> void: _choose_target("player")
func _select_tank_target() -> void: _choose_target("tank")
func _select_melee_target() -> void: _choose_target("melee_dps")
func _select_mage_target() -> void: _choose_target("magic_dps")
func _select_enemy_target() -> void: _choose_target("training_enemy")


func _choose_target(role: String) -> void:
	if not entity_ids_by_role.has(role):
		status_label.text = "対象を選択できません: %s" % role
		return
	selected_target_role = role
	_refresh_hud()
	status_label.text = "対象: %s" % _role_text(role)


func _heal_selected() -> void: _submit_skill("basic_heal")
func _quick_heal() -> void: _submit_skill("quick_heal")
func _greater_heal() -> void: _submit_skill("greater_heal")
func _magic_bolt() -> void: _submit_skill("magic_bolt")
func _revive_selected() -> void: _submit_skill("resurrection")


func _submit_skill(skill_id: String) -> void:
	if core == null or not entity_ids_by_role.has("player") or not entity_ids_by_role.has(selected_target_role):
		return
	var queued: bool = core.call("queue_skill", int(entity_ids_by_role["player"]), int(entity_ids_by_role[selected_target_role]), skill_id)
	if queued:
		status_label.text = "%s を対象 %s に要求しました。" % [skill_id, _role_text(selected_target_role)]
	else:
		status_label.text = "skill requestをqueueできません: %s" % core.call("last_error")


func _cancel_cast() -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	if core.call("queue_cancel_cast", int(entity_ids_by_role["player"])):
		status_label.text = "cast中断を要求しました。"


func _damage_ally() -> void:
	if core != null and core.call("queue_practice_damage"):
		status_label.text = "訓練用の敵damageをcoreの通常damage/threat経路へqueueしました。"


func _poison_ally() -> void:
	if core != null and core.call("queue_practice_poison"):
		status_label.text = "訓練用の毒をTankへqueueしました。状態周期は通常core経路で進みます。"


func _reset_training() -> void:
	if core == null:
		return
	core.call("reset_training")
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
	status_label.text = "位置、HP/MP、状態、脅威、AI/path、reportを練習初期状態へ戻しました。"
	_refresh_hud()


func _start_combat_session() -> void:
	if core == null:
		return
	var selected_id := int(entity_ids_by_role.get("training_enemy", -1))
	if selected_target_role == "training_enemy":
		selected_id = int(entity_ids_by_role.get(selected_target_role, selected_id))
	if core.call("attack_selected_or_training", selected_id):
		status_label.text = "練習戦闘を開始しました。"
	else:
		status_label.text = "練習戦闘を開始できません: %s" % core.call("last_error")
	_refresh_combat_session()


func _retreat_combat_session() -> void:
	if core == null:
		return
	if core.call("request_combat_retreat"):
		status_label.text = "撤退を要求しました。次のcore tickで戦闘を終了します。"
		_refresh_telegraphs()
	else:
		status_label.text = "撤退できません: %s" % core.call("last_error")
	_refresh_combat_session()


func _refresh_hud() -> void:
	if core == null:
		return
	var view: Dictionary = core.call("perception_view")
	var entities: Array = view.get("entities", [])
	knocked_out_roles.clear()
	var selected: Dictionary = {}
	var enemy: Dictionary = {}
	for value in entities:
		if not value is Dictionary:
			continue
		if value.get("role") == "player":
			player_mp_label.text = "自分 MP: %d / %d" % [value.get("current_mp", 0), value.get("maximum_mp", 0)]
		if value.get("role") == selected_target_role:
			selected = value
		if value.get("role") == "training_enemy":
			enemy = value
		var role: String = value.get("role", "")
		var is_alive: bool = value.get("alive", true)
		if not is_alive:
			knocked_out_roles[role] = true
		_update_knockout_visual(role, not is_alive)
	_show_selected_hp(selected)
	_update_self_statuses(view.get("self_statuses", []))
	var threat_target: String = enemy.get("threat_target_role", "")
	enemy_target_label.text = "敵の注意対象 (threat): %s" % _role_text(threat_target) if not threat_target.is_empty() else "敵の注意対象 (threat): なし"
	tick_label.text = "Combat tick (20Hz): %d" % core.call("current_tick")
	_update_target_button_labels()
	_update_combat_status()
	_refresh_npc_ai()
	_refresh_combat_session()


func _refresh_npc_ai() -> void:
	if core == null:
		return
	var party: Dictionary = core.call("party_state")
	var order_label := _party_order_text(str(party.get("order", "follow")))
	var mode_label := "定点" if party.get("hunting_mode", "move_with_player") == "camp" else "移動"
	var actions: Array = core.call("npc_actions")
	var lines := PackedStringArray(["指示: %s / 狩り: %s" % [order_label, mode_label]])
	for action in actions:
		if not action is Dictionary:
			continue
		var role := str(action.get("role", "NPC"))
		var target := str(action.get("target_role", ""))
		var target_text := "対象なし" if target.is_empty() else _role_text(target)
		lines.append("%s %s → %s: %s" % [
			_role_text(role),
			_npc_state_text(str(action.get("state", "idle"))),
			target_text,
			str(action.get("reason", "")),
		])
	npc_ai_label.text = "\n".join(lines)


func _npc_state_text(state: String) -> String:
	match state:
		"follow": return "追従"
		"idle": return "待機"
		"approach": return "接近"
		"reposition": return "射線/位置調整"
		"evade": return "危険回避"
		"act": return "行動"
		"wait": return "待機"
		"knocked_out": return "戦闘不能"
		_: return state


func _party_order_text(order: String) -> String:
	match order:
		"follow": return "Follow"
		"wait": return "Wait"
		"gather": return "Gather"
		"attack": return "Attack"
		"retreat": return "Retreat"
		"rest": return "Rest"
		_: return order


func _apply_party_order(order: String) -> void:
	if core == null:
		return
	var target_id := int(entity_ids_by_role.get("training_enemy", -1))
	if not core.call("set_party_order", order, target_id):
		status_label.text = "指示を受け付けません: %s" % core.call("last_error")
	else:
		status_label.text = "party指示: %s" % _party_order_text(order)
	_refresh_hud()


func _order_follow() -> void: _apply_party_order("follow")
func _order_wait() -> void: _apply_party_order("wait")
func _order_gather() -> void: _apply_party_order("gather")
func _order_rest() -> void: _apply_party_order("rest")


func _set_camp_mode() -> void:
	if core == null:
		return
	if core.call("set_party_hunting_mode", "camp"):
		status_label.text = "定点狩り: 現在地をcamp anchorにしました。"
	else:
		status_label.text = "狩りモードを変更できません: %s" % core.call("last_error")
	_refresh_hud()


func _set_mobile_mode() -> void:
	if core == null:
		return
	if core.call("set_party_hunting_mode", "move_with_player"):
		status_label.text = "移動狩り: playerへの追従を設定しました。"
	else:
		status_label.text = "狩りモードを変更できません: %s" % core.call("last_error")
	_refresh_hud()


func _refresh_combat_session() -> void:
	if core == null:
		return
	var active: Dictionary = core.call("combat_session_summary")
	if active.get("active", false):
		var ticks := int(active.get("elapsed_ticks", 0))
		combat_session_label.text = "戦闘中: %d tick / %.1f 秒" % [ticks, float(ticks) / 20.0]
		return
	var report: Dictionary = core.call("combat_report")
	if report.is_empty():
		combat_session_label.text = "練習戦闘: 未開始"
		return
	var lines := PackedStringArray()
	lines.append("結果: %s　%d tick / %.1f 秒" % [
		_outcome_text(str(report.get("outcome", "unknown"))),
		int(report.get("duration_ticks", 0)),
		float(report.get("duration_seconds", 0.0)),
	])
	for actor in report.get("actors", []):
		if not actor is Dictionary:
			continue
		lines.append("ID%d dmg%d heal%d+%d over shield%d MP-%d/+%d KO%d 蘇%d 浄%d buff%d" % [
			int(actor.get("actor_id", 0)),
			int(actor.get("damage_dealt", 0)),
			int(actor.get("healing_effective", 0)),
			int(actor.get("overheal", 0)),
			int(actor.get("shield_absorbed", 0)),
			int(actor.get("mana_spent", 0)),
			int(actor.get("mana_restored", 0)),
			int(actor.get("knockouts", 0)),
			int(actor.get("revives", 0)),
			int(actor.get("cleansed_status_count", 0)),
			int(actor.get("beneficial_status_applications", 0)),
		])
	combat_session_label.text = "\n".join(lines)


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
		material.albedo_color = Color(0.34, 0.36, 0.38) if knocked_out else body_mesh.get_meta("alive_color")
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


func _show_selected_hp(entity: Dictionary) -> void:
	if entity.is_empty():
		ally_hp_label.text = "対象HP: 未選択"
		return
	var state: String = "" if entity.get("alive", true) else " [戦闘不能]"
	var status_hint := " / 状態あり" if entity.get("status_present", false) else ""
	ally_hp_label.text = "対象 %s: %s%s%s" % [_role_text(selected_target_role), _health_text(entity), state, status_hint]


func _update_self_statuses(statuses: Array) -> void:
	if statuses.is_empty():
		self_status_label.text = "自分の状態: なし"
		return
	var labels := PackedStringArray()
	for status in statuses:
		if not status is Dictionary:
			continue
		var text := "%s x%d 残り%d tick" % [status.get("id", "?"), status.get("stacks", 1), status.get("remaining_ticks", 0)]
		if status.has("remaining_shield"):
			text += " 盾%d" % status.get("remaining_shield", 0)
		labels.append(text)
	self_status_label.text = "自分の状態: %s" % "、".join(labels) if not labels.is_empty() else "自分の状態: なし"


func _update_combat_status() -> void:
	var actor_id := int(entity_ids_by_role.get("player", -1))
	var status: Dictionary = core.call("combat_status", actor_id)
	var cast: Dictionary = status.get("cast", {})
	if cast.is_empty():
		cast_status_label.text = "cast: なし"
	else:
		var started := int(cast.get("started_at_tick", 0))
		var finishes := int(cast.get("completes_at_tick", started))
		var current := int(core.call("current_tick"))
		var duration: int = maxi(1, finishes - started)
		var progress := clampf(float(current - started) / float(duration), 0.0, 1.0)
		cast_status_label.text = "cast: %s %d%% (残り%d tick)" % [cast.get("skill_id", "?"), roundi(progress * 100.0), max(0, finishes - current)]
	var cooldowns: Dictionary = status.get("cooldowns", {})
	cooldown_status_label.text = "GCD: %d　recovery: %d　CD 1-4: %d/%d/%d/%d" % [
		status.get("gcd_remaining_ticks", 0), status.get("recovery_remaining_ticks", 0),
		cooldowns.get("basic_heal", 0), cooldowns.get("quick_heal", 0),
		cooldowns.get("greater_heal", 0), cooldowns.get("magic_bolt", 0),
	]


func _refresh_combat_feedback() -> void:
	var rejected: Array = core.call("combat_rejections")
	if not rejected.is_empty():
		status_label.text = "skill拒否: %s" % rejected[-1].get("reason", "unknown")
		return
	var events: Array = core.call("combat_events")
	if events.is_empty():
		return
	var event: Dictionary = events[-1]
	match event.get("kind", ""):
		"cast_started": status_label.text = "詠唱開始: %s" % event.get("skill_id", "")
		"cast_completed": status_label.text = "発動: %s" % event.get("skill_id", "")
		"cast_cancelled": status_label.text = "cast中断: %s" % event.get("reason", "unknown")


func _update_target_button_labels() -> void:
	self_button.text = ("▶ " if selected_target_role == "player" else "") + "自分 F1"
	tank_button.text = ("▶ " if selected_target_role == "tank" else "") + "Tank F2"
	melee_button.text = ("▶ " if selected_target_role == "melee_dps" else "") + "Melee F3"
	mage_button.text = ("▶ " if selected_target_role == "magic_dps" else "") + "Mage F4"
	enemy_button.text = ("▶ " if selected_target_role == "training_enemy" else "") + "敵 E"


func _role_text(role: String) -> String:
	match role:
		"player": return "自分"
		"tank": return "Tank"
		"melee", "melee_dps": return "Melee"
		"mage", "magic_dps": return "Mage"
		"enemy", "training_enemy": return "Training Enemy"
		_: return role


func _health_text(entity: Dictionary) -> String:
	match entity.get("health_mode", ""):
		"qualitative": return _condition_text(entity.get("condition", "unknown"))
		"percentage": return "約%d%%" % entity.get("rounded_percent", 0)
		"exact": return "%d / %d" % [entity.get("current_hp", 0), entity.get("maximum_hp", 0)]
		_: return "観測不能"


func _condition_text(condition: String) -> String:
	match condition:
		"healthy": return "健康"
		"wounded": return "負傷"
		"critical": return "危険"
		_: return "不明"
