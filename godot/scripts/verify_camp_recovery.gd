extends SceneTree

var verification_finished := false
const MAX_VERIFICATION_FRAMES := 3600


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("camp recovery verification exceeded %d fixed physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("CAMP_RECOVERY_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	await _wait_physics_frames(5)
	var core: Object = main.get("core")
	var hud := main.get_node("HUD") as CanvasLayer
	var rescue_button := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton") as Button
	var rescue_reason := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueReason") as Label
	if core == null or bool(core.call("is_practice_fixture_mode")):
		_fail("rescue recovery test must use the normal initialized field")
		_finish(1)
		return
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text != str(core.call("camp_recovery_reason")):
		_fail("normal field without a KO member should keep the button visible, disabled, and show the core reason")
		_finish(1)
		return

	var wolf_id := -1
	for _frame in range(240):
		wolf_id = _nearest_live_wolf(main, core)
		if wolf_id >= 0:
			break
		await physics_frame
	if wolf_id < 0:
		_fail("normal forest should provide a live wolf for the combat-driven KO scenario")
		_finish(1)
		return
	main.call("_select_entity", wolf_id)
	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/StartCombatButton").pressed.emit()
	if not core.call("combat_session_summary").get("active", false):
		_fail("selecting a normal forest wolf and pressing F5 should start the normal field session: %s" % str(core.call("last_error")))
		_finish(1)
		return

	var party_ids := _party_entity_ids(core)
	# Keep this recovery fixture focused on incoming ordinary attacks so the
	# normal field balance does not determine whether a KO happens before victory.
	for raw_actor_id in party_ids:
		if not core.call("queue_stop_normal_attack", int(raw_actor_id)):
			_fail("the ordinary-attack recovery fixture should be able to stop one party member's normal attack")
			_finish(1)
			return
	var knocked_out_id := -1
	for _frame in range(1800):
		await physics_frame
		knocked_out_id = _find_knocked_out_party(core, party_ids)
		if knocked_out_id >= 0 or not core.call("combat_session_summary").get("active", false):
			break
	if knocked_out_id < 0 or not core.call("combat_session_summary").get("active", false):
		_fail("normal wolf combat did not produce a KO while the session was still retreatable; report=%s" % str(core.call("combat_report")))
		_finish(1)
		return
	main.call("_refresh_hud")
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text != str(core.call("camp_recovery_reason")) or not rescue_reason.text.contains("戦闘終了後"):
		_fail("a KO during active combat should leave rescue visible and disabled with its current core reason; visible=%s disabled=%s reason_visible=%s reason=%s core_reason=%s active=%s" % [str(rescue_button.visible), str(rescue_button.disabled), str(rescue_reason.visible), rescue_reason.text, str(core.call("camp_recovery_reason")), str(core.call("combat_session_summary"))])
		_finish(1)
		return

	main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CombatButtons/RetreatButton").pressed.emit()
	for _frame in range(30):
		await physics_frame
		if not core.call("combat_session_summary").get("active", false):
			break
	if core.call("combat_session_summary").get("active", false) or str(core.call("combat_report").get("outcome", "")) != "retreat":
		_fail("the ordinary Retreat request should finish the KO encounter before rescue; report=%s" % str(core.call("combat_report")))
		_finish(1)
		return
	main.call("_refresh_hud")
	if not bool(core.call("camp_recovery_available")) or rescue_button.disabled or rescue_reason.visible:
		_fail("after retreat settles, the KO party should become eligible and the rescue button should enable")
		_finish(1)
		return
	var routine_status_before_recovery: Dictionary = core.call("monster_routine_status")
	if int(routine_status_before_recovery.get("routed_npc_instances", 0)) <= 0 or int(routine_status_before_recovery.get("calls", 0)) <= 0:
		_fail("normal combat should have routed at least one individual NPC routine before rescue")
		_finish(1)
		return
	var current_actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var current_actor_roles: Dictionary = main.get("actor_roles_by_id")
	var field_enemy_nodes: Dictionary = {}
	for raw_actor_id in current_actor_roles:
		if str(current_actor_roles[raw_actor_id]) == "enemy":
			field_enemy_nodes[int(raw_actor_id)] = current_actor_nodes[int(raw_actor_id)]
	if field_enemy_nodes.is_empty():
		_fail("normal field should retain registered monster bodies before rescue recovery")
		_finish(1)
		return

	var report_before: Dictionary = core.call("combat_report")
	var progression_before: Dictionary = core.call("player_progression")
	var floating_target := int(main.get("entity_ids_by_role").get("player", -1))
	if not bool(hud.call("spawn_world_combat_number", floating_target, "+5", Color(0.25, 1.0, 0.52, 1.0), 901)):
		_fail("rescue clear fixture should create a floating number before camp return")
		_finish(1)
		return
	rescue_button.pressed.emit()
	if int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 0:
		_fail("camp rescue should clear existing floating numbers before returning the party")
		_finish(1)
		return
	var routine_status_after_recovery: Dictionary = core.call("monster_routine_status")
	if int(routine_status_after_recovery.get("routed_npc_instances", -1)) != 0 or int(routine_status_after_recovery.get("calls", -1)) != 0 or not routine_status_after_recovery.get("last_tick_failures", []).is_empty() or not str(routine_status_after_recovery.get("last_diagnostic_error", "")).is_empty():
		_fail("successful camp rescue should clear all old individual routine instances, metrics, and diagnostics")
		_finish(1)
		return
	if core.call("combat_session_summary").get("active", false):
		_fail("camp recovery button should leave the combat session ended")
		_finish(1)
		return
	var view: Dictionary = core.call("perception_view")
	if _find_knocked_out_party(core, party_ids) >= 0:
		_fail("camp recovery should revive every KO party member")
		_finish(1)
		return
	if str(core.call("combat_report").get("outcome", "")) != "retreat" or core.call("combat_report") != report_before:
		_fail("camp recovery should retain the completed Retreat report")
		_finish(1)
		return
	if core.call("player_progression") != progression_before:
		_fail("camp recovery should preserve player growth, wallet, equipment, and inventory")
		_finish(1)
		return
	if str(core.call("party_state").get("order", "")) != "rest" or bool(core.call("party_state").get("autonomous_hunting", false)):
		_fail("camp recovery should return the party to Rest and stop autonomous hunting")
		_finish(1)
		return
	var recovered_actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var recovered_actor_roles: Dictionary = main.get("actor_roles_by_id")
	var recovered_selection_rings: Dictionary = main.get("selection_ring_nodes")
	var party_nodes: Dictionary = main.get("party_nodes")
	for role in ["player", "tank", "melee_dps", "magic_dps"]:
		var body := party_nodes.get(role) as CharacterBody3D
		var visual := body.get_node_or_null("ProfessionBody") as Node3D if body != null else null
		var pose := visual.get_node_or_null("ModelPose") as Node3D if visual != null else null
		var head_anchor := visual.get_node_or_null("ModelPose/HeadAnchor") as Node3D if visual != null else null
		var role_label := body.get_node_or_null("RoleLabel") as Label3D if body != null else null
		if body == null or visual == null or visual.get_class() != "Node3D" or pose == null or head_anchor == null or role_label == null or role_label.text.ends_with("[KO]") or pose.position != pose.get_meta("base_position", Vector3.ZERO) or pose.rotation != pose.get_meta("base_rotation", Vector3.ZERO):
			_fail("camp rescue should restore the %s visual pose, head anchor, and label" % role)
			_finish(1)
			return
	for actor_id in field_enemy_nodes:
		if recovered_actor_nodes.get(actor_id) != field_enemy_nodes[actor_id] or str(recovered_actor_roles.get(actor_id, "")) != "enemy" or not recovered_selection_rings.has(actor_id):
			_fail("camp roster sync should preserve each field enemy body, role, and EntityId selection ring: %d" % int(actor_id))
			_finish(1)
			return
	if bool(core.call("camp_recovery_available")) or not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text != str(core.call("camp_recovery_reason")) or not rescue_reason.text.contains("戦闘不能"):
		_fail("after recovery the button should stay visible and explain that no KO member remains")
		_finish(1)
		return
	var player := main.get("player") as Node3D
	var camera := main.get("camera") as Camera3D
	var expected_camera_position := player.global_position + Vector3.UP * 0.75 + Vector3(0.0, 24.0, 24.0)
	if camera.global_position.distance_to(expected_camera_position) > 0.001:
		_fail("camp recovery should snap the camera after the core roster and bodies synchronize")
		_finish(1)
		return
	print("CAMP_RECOVERY_VERIFY_OK path=normal-field-wolf-KO+retreat+button-recovery report/progression/rest/camera/individual-routine-reset=true ko_entity=%d view_entities=%d" % [knocked_out_id, view.get("entities", []).size()])
	_finish(0)


func _nearest_live_wolf(main: Node, core: Object) -> int:
	var view: Dictionary = core.call("perception_view")
	var actors: Dictionary = main.get("actor_nodes_by_id")
	var player := main.get("player") as Node3D
	var nearest_id := -1
	var nearest_distance := INF
	for entity in view.get("entities", []):
		if not entity is Dictionary or str(entity.get("faction", "")) != "enemy" or not bool(entity.get("alive", true)):
			continue
		var actor_id := int(entity.get("id", -1))
		if str(core.call("field_actor_display_name", actor_id)) != "森林狼":
			continue
		var body := actors.get(actor_id) as Node3D
		if body == null:
			continue
		var distance := player.global_position.distance_squared_to(body.global_position)
		if distance < nearest_distance:
			nearest_id = actor_id
			nearest_distance = distance
	return nearest_id


func _party_entity_ids(core: Object) -> Dictionary:
	var ids: Dictionary = {}
	for member in core.call("party_entities"):
		if member is Dictionary:
			ids[int(member.get("id", -1))] = true
	return ids


func _find_knocked_out_party(core: Object, party_ids: Dictionary) -> int:
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary:
			var actor_id := int(entity.get("id", -1))
			if party_ids.has(actor_id) and not bool(entity.get("alive", true)):
				return actor_id
	return -1


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _fail(message: String) -> void:
	push_error("CAMP_RECOVERY_VERIFY_FAILED: " + message)


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)
