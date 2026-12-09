extends SceneTree

const FieldBuilder = preload("res://scripts/field_builder.gd")
const MAX_VERIFICATION_FRAMES := 900
const EXPECTED_PARTY := {
	"player": "healer",
	"tank": "tank",
	"melee_dps": "melee_dps",
	"magic_dps": "mage",
}
const EXPECTED_MONSTERS := ["slime", "forest_wolf", "poison_spider", "forest_caster", "forest_guardian"]

var verification_finished := false
var failures := PackedStringArray()


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8I-A verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("PHASE8IA_VERIFY_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(8):
		await physics_frame
	var core: Object = main.get("core")
	var hud := main.get_node("HUD") as CanvasLayer
	var party: Dictionary = main.get("party_nodes")
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	if core == null or party.size() != 4 or actor_nodes.size() < 9:
		_fail("normal field should create the four party actors and initial forest roster")
		_finish(1)
		return

	for role_value in EXPECTED_PARTY:
		var role := str(role_value)
		var body := party.get(role) as CharacterBody3D
		if body == null:
			_fail("party role is missing: %s" % role)
			_finish(1)
			return
		if not _check_actor_model(body, str(EXPECTED_PARTY[role])):
			_finish(1)
			return
		if str(body.get_meta("role", "")) != role or str(body.get_meta("appearance_key", "")) != str(EXPECTED_PARTY[role]):
			_fail("party role and visual appearance metadata should remain mapped for %s" % role)
			_finish(1)
			return
		var collision := body.get_node("CollisionShape3D") as CollisionShape3D
		var box := collision.shape as BoxShape3D
		if box == null or box.size != Vector3(0.72, 1.72, 0.72) or body.collision_layer != 2 or body.collision_mask != 1:
			_fail("party collision dimensions/layers must remain unchanged for %s" % role)
			_finish(1)
			return
		var nav := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
		if nav == null or not is_equal_approx(nav.radius, 0.52) or not is_equal_approx(nav.height, 1.7):
			_fail("party navigation dimensions must remain unchanged for %s" % role)
			_finish(1)
			return
		if role == "player" and not is_equal_approx(nav.max_speed, 6.0):
			_fail("player NavigationAgent should retain the Phase 8M movement speed")
			_finish(1)
			return

	var observed_monsters: Dictionary = {}
	for actor_id_value in actor_nodes:
		var body := actor_nodes[actor_id_value] as CharacterBody3D
		if body == null or str(body.get_meta("role", "")) != "enemy" or not body.has_meta("appearance_key"):
			continue
		var appearance := str(body.get_meta("appearance_key"))
		observed_monsters[appearance] = true
		if not _check_actor_model(body, appearance):
			_finish(1)
			return
		var shape := (body.get_node("CollisionShape3D") as CollisionShape3D).shape as CapsuleShape3D
		var nav := body.get_node("NavigationAgent3D") as NavigationAgent3D
		var expected_radius := 0.86 if appearance == "forest_guardian" else 0.42
		var expected_height := 2.65 if appearance == "forest_guardian" else 1.55
		if shape == null or not is_equal_approx(shape.radius, expected_radius) or not is_equal_approx(shape.height, expected_height):
			_fail("monster collision size changed for %s" % appearance)
			_finish(1)
			return
		if not is_equal_approx(nav.radius, expected_radius + 0.04) or not is_equal_approx(nav.height, expected_height + 0.05):
			_fail("monster navigation dimensions changed for %s" % appearance)
			_finish(1)
			return
	for appearance in EXPECTED_MONSTERS:
		if not observed_monsters.has(appearance):
			_fail("initial forest roster is missing model appearance %s" % appearance)
			_finish(1)
			return

	var fallback_root := Node3D.new()
	fallback_root.name = "UnknownAppearanceFallbackFixture"
	main.add_child(fallback_root)
	var fallback_body := FieldBuilder.create_monster(fallback_root, 998877, "future_unknown_model", "Unknown", Vector3(0, 0, -10), 3.0)
	if not _check_actor_model(fallback_body, "fallback"):
		_finish(1)
		return

	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var tank_body := actor_nodes[tank_id] as CharacterBody3D
	var player_body := actor_nodes[player_id] as CharacterBody3D
	var tank_pose := tank_body.get_node("ProfessionBody/ModelPose") as Node3D
	var tank_base_position := tank_pose.position
	var tank_base_rotation := tank_pose.rotation
	var tank_head_before := (tank_body.find_child("HeadAnchor", true, false) as Node3D).global_position
	var player_material_before := _first_material_color(player_body)
	main.call("_flash_actor", tank_id, Color(0.2, 0.9, 1.0, 1.0))
	var tank_material_during_flash := _first_material_color(tank_body)
	if tank_material_during_flash == _first_material_color(player_body) or _first_material_color(player_body) != player_material_before:
		_fail("actor flash materials must be local and must not change another actor")
		_finish(1)
		return
	var tank_first_mesh := (tank_body.find_children("*", "MeshInstance3D", true, false)[0]) as MeshInstance3D
	var player_first_mesh := (player_body.find_children("*", "MeshInstance3D", true, false)[0]) as MeshInstance3D
	if tank_first_mesh.material_override.get_instance_id() == player_first_mesh.material_override.get_instance_id():
		_fail("procedural actor palette resources should not be shared across actors")
		_finish(1)
		return
	var flash_remaining_before_pause := float(tank_body.get_meta("visual_flash_remaining", 0.0))
	if flash_remaining_before_pause <= 0.0:
		_fail("actor feedback flash should have a simulation-time lifetime")
		_finish(1)
		return
	paused = true
	main.call("_advance_actor_visuals", 0.2)
	if not is_equal_approx(float(tank_body.get_meta("visual_flash_remaining", 0.0)), flash_remaining_before_pause):
		_fail("visual effect time must stop while the game tree is paused")
		_finish(1)
		return
	paused = false
	main.call("_advance_actor_visuals", 0.2)
	if float(tank_body.get_meta("visual_flash_remaining", 0.0)) >= flash_remaining_before_pause:
		_fail("visual effect time should advance after resume")
		_finish(1)
		return
	paused = true
	var facing_while_paused := (tank_body.get_node("ProfessionBody") as Node3D).rotation.y
	tank_body.velocity = Vector3(-1.0, 0.0, 0.0)
	main.call("_update_actor_visual_yaw", tank_body)
	if not is_equal_approx((tank_body.get_node("ProfessionBody") as Node3D).rotation.y, facing_while_paused):
		_fail("visual facing should remain frozen while paused")
		_finish(1)
		return
	paused = false
	tank_body.velocity = Vector3.ZERO
	main.call("_advance_actor_visuals", 0.2)
	var tank_color_alive := _first_material_color(tank_body)

	main.call("_update_knockout_actor_visual", tank_id, true)
	if tank_pose.rotation == tank_base_rotation or (tank_body.find_child("HeadAnchor", true, false) as Node3D).global_position == tank_head_before:
		_fail("KO should tilt the complete visual model and move its head anchor")
		_finish(1)
		return
	if _first_material_color(tank_body).get_luminance() >= tank_color_alive.get_luminance():
		_fail("KO should darken the actor's complete local material palette")
		_finish(1)
		return
	if (tank_body.get_node("ProfessionBody/ModelPose/WeaponAnchor") as Node3D).visible == false:
		_fail("KO should preserve attached equipment visibility as the complete model falls")
		_finish(1)
		return
	if not str((tank_body.get_node("RoleLabel") as Label3D).text).ends_with("[KO]"):
		_fail("KO state should remain visible in the actor label")
		_finish(1)
		return
	if (tank_body.get_node("RoleLabel") as Label3D).visible:
		_fail("KO state should not restore the superseded 3D label")
		_finish(1)
		return
	main.call("_update_knockout_actor_visual", tank_id, false)
	if tank_pose.position != tank_base_position or tank_pose.rotation != tank_base_rotation or str((tank_body.get_node("RoleLabel") as Label3D).text).ends_with("[KO]") or (tank_body.get_node("RoleLabel") as Label3D).visible:
		_fail("revival should restore the exact visual pose and label")
		_finish(1)
		return
	if not is_equal_approx(_first_material_color(tank_body).r, tank_color_alive.r) or not is_equal_approx(_first_material_color(tank_body).g, tank_color_alive.g) or not is_equal_approx(_first_material_color(tank_body).b, tank_color_alive.b):
		_fail("revival should restore the original actor-local material colors exactly")
		_finish(1)
		return

	var actor_position_before_yaw := tank_body.global_position
	var root_rotation_before_yaw := tank_body.rotation
	tank_body.velocity = Vector3(1.0, 0.0, 0.0)
	main.call("_update_actor_visual_yaw", tank_body)
	var facing_rotation := (tank_body.get_node("ProfessionBody") as Node3D).rotation.y
	if absf(facing_rotation) < 0.1 or tank_body.global_position != actor_position_before_yaw or tank_body.rotation != root_rotation_before_yaw:
		_fail("movement facing should rotate only the visual root")
		_finish(1)
		return
	tank_body.velocity = Vector3.ZERO
	main.call("_update_actor_visual_yaw", tank_body)
	if not is_equal_approx((tank_body.get_node("ProfessionBody") as Node3D).rotation.y, facing_rotation):
		_fail("visual facing should hold while the actor is stationary")
		_finish(1)
		return

	var message_count_before := (hud.call("messages") as Array).size()
	hud.call("clear_combat_log")
	var feedback_preview := hud.get_node("Layout/CommandPanel/Content/CombatFeedbackPreview") as Label
	if feedback_preview == null:
		_fail("the command panel should contain a dedicated combat feedback preview")
		_finish(1)
		return
	var important_events := [
		{"kind": "request_rejected", "source_id": player_id, "source_role": "player", "skill_id": "quick_heal", "rejection_reason": "cooldown"},
		{"kind": "cast_started", "source_id": player_id, "source_role": "player", "skill_name": "Quick Heal"},
		{"kind": "cast_completed", "source_id": player_id, "source_role": "player", "skill_name": "Quick Heal"},
		{"kind": "cast_cancelled", "source_id": player_id, "source_role": "player", "skill_name": "Quick Heal"},
		{"kind": "boss_phase_changed", "phase_name": "守りの構え"},
	]
	for event in important_events:
		hud.call("clear_combat_log")
		main.call("_route_combat_feedback_event", event)
		if not feedback_preview.visible or feedback_preview.text.is_empty() or feedback_preview.text.contains("50%") or feedback_preview.text.contains("20%") or feedback_preview.text.contains("HP"):
			_fail("important player action or public boss phase should show only projected safe preview text: %s" % str(event))
			_finish(1)
			return
		if (hud.call("messages") as Array).size() != message_count_before or (hud.call("combat_log_messages") as Array).size() != 1:
			_fail("combat feedback should appear in the combat log once without a second message-history entry")
			_finish(1)
			return
	if not (hud.call("messages") as Array).is_empty() and (hud.call("messages") as Array).size() != message_count_before:
		_fail("preview routing should retain unrelated message history without duplication")
		_finish(1)
		return
	hud.call("clear_combat_feedback_preview")
	hud.call("show_combat_feedback_preview", "一時表示", 0.25)
	hud.call("set_command_panel_collapsed", true)
	if feedback_preview.visible:
		_fail("a collapsed command panel should not reveal its second-row preview")
		_finish(1)
		return
	hud.call("set_command_panel_collapsed", false)
	if not feedback_preview.visible:
		_fail("expanding the command panel should restore a still-live combat preview")
		_finish(1)
		return
	hud.set_gameplay_paused(true)
	hud.call("advance_combat_feedback_preview", 0.30)
	if not feedback_preview.visible or not is_equal_approx(float(hud.get("_combat_feedback_preview_remaining")), 0.25):
		_fail("preview duration should freeze while its UI is in gameplay pause")
		_finish(1)
		return
	hud.set_gameplay_paused(false)
	hud.call("advance_combat_feedback_preview", 0.30)
	if feedback_preview.visible or not feedback_preview.text.is_empty():
		_fail("temporary combat preview should clear when its simulation-time lifetime ends")
		_finish(1)
		return
	if not bool(main.call("_enable_training_fixture_for_verification")):
		_fail("the existing explicit training fixture should remain available to verifiers")
		_finish(1)
		return
	var training_body := (main.get("party_nodes") as Dictionary).get("training_enemy") as CharacterBody3D
	if not _check_actor_model(training_body, "training_enemy"):
		_finish(1)
		return

	print("PHASE8IA_VERIFY_OK party=4 monsters=%d fallback=true collision_nav=preserved actor_local_flash=true pause_time=true ko_recovery=true visual_yaw=true feedback_preview_no_duplicate=true" % observed_monsters.size())
	_finish(0)


func _check_actor_model(body: CharacterBody3D, archetype: String) -> bool:
	var profession_body := body.get_node_or_null("ProfessionBody") as Node3D
	if profession_body == null or profession_body.get_class() != "Node3D":
		_fail("%s ProfessionBody should be a Node3D visual root" % archetype)
		return false
	var model_pose := profession_body.get_node_or_null("ModelPose") as Node3D
	var head_anchor := profession_body.find_child("HeadAnchor", true, false) as Node3D
	var weapon_anchor := profession_body.find_child("WeaponAnchor", true, false) as Node3D
	var offhand_anchor := profession_body.find_child("OffhandAnchor", true, false) as Node3D
	var meshes := profession_body.find_children("*", "MeshInstance3D", true, false)
	if model_pose == null or head_anchor == null or weapon_anchor == null or offhand_anchor == null or meshes.size() < 5:
		_fail("%s model should expose a reusable pose, head/equipment anchors, and multiple meshes" % archetype)
		return false
	if str(profession_body.get_meta("visual_archetype", "")) != archetype:
		_fail("visual root should retain the role/appearance archetype %s" % archetype)
		return false
	if head_anchor.global_position.y <= body.global_position.y + 0.7:
		_fail("%s HeadAnchor should remain above the character body" % archetype)
		return false
	var role_label := body.get_node_or_null("RoleLabel") as Label3D
	if role_label == null or role_label.global_position.y <= head_anchor.global_position.y + 0.14:
		_fail("%s name label should remain aligned above the explicit head anchor" % archetype)
		return false
	var min_floor_y := INF
	var max_visual_y := -INF
	for mesh_value in meshes:
		var mesh := mesh_value as MeshInstance3D
		var local_bounds := mesh.get_aabb()
		for corner_index in range(8):
			var corner := Vector3(
				local_bounds.position.x + (local_bounds.size.x if (corner_index & 1) != 0 else 0.0),
				local_bounds.position.y + (local_bounds.size.y if (corner_index & 2) != 0 else 0.0),
				local_bounds.position.z + (local_bounds.size.z if (corner_index & 4) != 0 else 0.0)
			)
			var actor_local := body.to_local(mesh.to_global(corner))
			min_floor_y = minf(min_floor_y, actor_local.y)
			max_visual_y = maxf(max_visual_y, actor_local.y)
	var collider_shape := (body.get_node("CollisionShape3D") as CollisionShape3D).shape
	var collider_height: float = 0.0
	if collider_shape is BoxShape3D:
		collider_height = (collider_shape as BoxShape3D).size.y
	else:
		collider_height = (collider_shape as CapsuleShape3D).height
	if min_floor_y < -0.08 or max_visual_y < 0.9 or max_visual_y > collider_height + 0.65:
		_fail("%s model should stand at the ground and remain close to its collider: floor=%s top=%s collider=%s" % [archetype, str(min_floor_y), str(max_visual_y), str(collider_height)])
		return false
	if archetype == "poison_spider" and model_pose.find_children("SpiderLeg*", "MeshInstance3D", true, false).size() != 4:
		_fail("spider should have eight total legs, with four named auxiliary leg segments")
		return false
	for required_part in ["Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg"]:
		if model_pose.find_child(required_part, true, false) == null:
			_fail("%s model is missing recognizable part %s" % [archetype, required_part])
			return false
	return true


func _first_material_color(body: Node3D) -> Color:
	var meshes := body.find_children("*", "MeshInstance3D", true, false)
	for mesh_value in meshes:
		var mesh := mesh_value as MeshInstance3D
		if mesh.material_override is StandardMaterial3D:
			return (mesh.material_override as StandardMaterial3D).albedo_color
	return Color.TRANSPARENT


func _fail(message: String) -> void:
	failures.append(message)
	push_error("PHASE8IA_VERIFY_FAIL " + message)


func _finish(code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	quit(code)
