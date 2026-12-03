extends SceneTree

var failures: Array[String] = []
var verification_finished := false

const MAX_VERIFICATION_FRAMES := 3600


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_field_roster")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("field roster verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_field_roster() -> void:
	print("FIELD_ROSTER_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	var core: Object = main.get("core")
	for _frame in range(240):
		await physics_frame
		var roles: Dictionary = main.get("actor_roles_by_id")
		if roles.values().count("enemy") >= 8:
			break
	if core == null or not bool(main.get("field_mode")):
		_fail("normal main scene did not initialize field mode")
		_finish(1)
		return

	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var roles_by_id: Dictionary = main.get("actor_roles_by_id")
	var enemy_ids: Array[int] = []
	for raw_id in roles_by_id:
		if str(roles_by_id[raw_id]) == "enemy":
			enemy_ids.append(int(raw_id))
	enemy_ids.sort()
	if enemy_ids.size() != 8:
		_fail("expected eight field monsters on first spawn, got %d" % enemy_ids.size())
		_finish(1)
		return
	var appearance_keys: Dictionary = {}
	for actor_id in enemy_ids:
		var body := actor_nodes.get(actor_id) as CharacterBody3D
		if body == null or body.get_node_or_null("NavigationAgent3D") == null:
			_fail("EntityId %d has no body or NavigationAgent3D" % actor_id)
			_finish(1)
			return
		if str(core.call("field_actor_kind", actor_id)) != "monster":
			_fail("EntityId %d is not registered as a field monster" % actor_id)
			_finish(1)
			return
		appearance_keys[str(body.get_meta("appearance_key", ""))] = true
	if appearance_keys.size() != 4:
		_fail("the initial field does not contain all four appearance definitions")
		_finish(1)
		return
	var spawn_points: PackedVector3Array = core.call("field_spawn_points")
	if spawn_points.size() != 12:
		_fail("forest spawn region should expose twelve validated content points")
		_finish(1)
		return

	# E selects the nearest enemy first and then advances by distance and EntityId.
	var party_ids: Dictionary = main.get("entity_ids_by_role")
	var player_id := int(party_ids["player"])
	main.set("selected_entity_id", player_id)
	main.call("_cycle_enemy_target")
	if not enemy_ids.has(int(main.get("selected_entity_id"))):
		_fail("E selection did not choose a registered enemy EntityId")
		_finish(1)
		return
	var click_target := enemy_ids[4]
	var click_body := actor_nodes[click_target] as CharacterBody3D
	var first_body := actor_nodes[enemy_ids[0]] as CharacterBody3D
	var player_body := actor_nodes[player_id] as CharacterBody3D
	click_body.global_position = player_body.global_position + Vector3(5.0, 0.0, 0.0)
	first_body.global_position = player_body.global_position + Vector3(0.0, 0.0, -5.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not commit selected targets near the player for raycast acceptance")
		_finish(1)
		return
	await physics_frame
	var camera := main.get("camera") as Camera3D
	main.call("_process", 1.0 / 60.0)
	var click_position := camera.unproject_position(click_body.global_position + Vector3.UP)
	if not main.call("_pick_entity_from_world", click_position):
		_fail("main-scene ray click did not select a spawned monster body")
		_finish(1)
		return
	var selection_rings: Dictionary = main.get("selection_ring_nodes")
	if int(main.get("selected_entity_id")) != click_target or not (selection_rings[click_target] as MeshInstance3D).visible:
		_fail("ray-selected monster and target ring did not share the clicked EntityId")
		_finish(1)
		return
	main.set("selected_entity_id", player_id)
	main.call("_start_combat_session")
	if not core.call("combat_session_summary").is_empty() or not str(main.get_node("HUD/Layout/HotbarPanel/Content/Feedback").text).contains("生存中の敵"):
		_fail("normal-field F5 accepted an ally selection or silently fell back to another enemy")
		_finish(1)
		return
	main.set("selected_entity_id", click_target)

	if not core.call("set_perception_axis", "hp", "precise"):
		_fail("could not enable precise HP for field acceptance")
		_finish(1)
		return
	var first := enemy_ids[0]
	var second := enemy_ids[4]
	var outsider := enemy_ids[2]
	var outsider_hp_before := _current_hp(core.call("perception_view"), outsider)
	if not core.call("start_combat_session_with_enemies", PackedInt64Array([first, second])):
		_fail("typed multi-enemy session API rejected two field EntityIds: %s" % core.call("last_error"))
		_finish(1)
		return
	if not bool(core.call("combat_session_summary").get("active", false)):
		_fail("multi-enemy field session did not become active")
		_finish(1)
		return
	if not core.call("queue_skill", second, player_id, "enemy_sweep") or not core.call("queue_skill", player_id, outsider, "magic_bolt") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("could not submit the outsider-target rejection probe")
		_finish(1)
		return
	var warnings: Array = core.call("perceived_telegraphs")
	main.call("_refresh_telegraphs")
	var telegraph_nodes: Dictionary = main.get("telegraph_nodes")
	if warnings.size() != 1 or telegraph_nodes.size() != 1 or int(telegraph_nodes.keys()[0]) != int(warnings[0].get("id", -1)):
		_fail("multi-enemy cast did not keep its core telegraph and Godot visual keyed by the same ID: warnings=%s visuals=%s rejections=%s events=%s session=%s error=%s" % [str(warnings), str(telegraph_nodes.keys()), str(core.call("diagnostic_combat_rejections")), str(core.call("diagnostic_combat_events")), str(core.call("combat_session_summary")), str(core.call("last_error"))])
		_finish(1)
		return
	var rejection_seen := false
	for rejection in core.call("combat_rejections"):
		if rejection is Dictionary and str(rejection.get("reason", "")) == "outside_active_session":
			rejection_seen = true
	if not rejection_seen or _current_hp(core.call("perception_view"), outsider) != outsider_hp_before:
		_fail("an unjoined monster received a skill request or changed HP")
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("multi-enemy field session could not retreat cleanly")
		_finish(1)
		return
	main.call("_refresh_telegraphs")
	if not (main.get("telegraph_nodes") as Dictionary).is_empty():
		_fail("retreat did not clear the multi-enemy telegraph visual")
		_finish(1)
		return
	var retreat_report: Dictionary = core.call("combat_report")
	var report_enemy_ids: Dictionary = {}
	for actor in retreat_report.get("actors", []):
		if actor is Dictionary:
			report_enemy_ids[int(actor.get("actor_id", -1))] = str(actor.get("display_name", ""))
	if not report_enemy_ids.has(first) or not report_enemy_ids.has(second):
		_fail("retreat report did not retain both selected enemy identities")
		_finish(1)
		return
	if not report_enemy_ids[first].contains("#%d" % first) or not report_enemy_ids[second].contains("#%d" % second):
		_fail("same-name-capable report identities do not include EntityId labels")
		_finish(1)
		return

	main.call("_apply_party_order", "rest")
	var combat_state := main.get_node("HUD/Layout/CommandPanel/Content/CombatState") as Label
	if combat_state.text != "休憩中" or core.call("combat_report").is_empty():
		_fail("latest result notification replaced the current Rest state or report")
		_finish(1)
		return

	# A normal single-target pull uses only the selected enemy and does not reuse the practice fixture.
	var kill_target := enemy_ids[0]
	main.set("selected_entity_id", kill_target)
	var target_body := actor_nodes[kill_target] as CharacterBody3D
	target_body.global_position = player_body.global_position + Vector3(0.0, 0.0, -8.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not commit the selected monster position")
		_finish(1)
		return
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		_fail("F5 selected-target pull did not start a single-enemy session")
		_finish(1)
		return
	var target_number_seen := false
	for _shot in range(6):
		if not _is_alive(core.call("perception_view"), kill_target):
			break
		if not core.call("queue_skill", player_id, kill_target, "magic_bolt"):
			_fail("selected target could not receive the player's ordinary skill request")
			_finish(1)
			return
		for _tick in range(22):
			if int(main.call("_advance_core_combat_tick")) < 0:
				_fail("core field combat tick failed during the selected pull")
				_finish(1)
				return
		for number in main.get("floating_number_nodes"):
			if number is Label3D and number.get_parent() == target_body and number.text == "−20":
				target_number_seen = true
	if _is_alive(core.call("perception_view"), kill_target):
		_fail("selected monster did not reach KO through the shared skill path")
		_finish(1)
		return
	if not target_number_seen:
		_fail("selected monster damage did not project a floating number onto the matching EntityId body")
		_finish(1)
		return
	var victory_report: Dictionary = core.call("combat_report")
	if str(victory_report.get("outcome", "")) != "victory" or not _report_has_actor(victory_report, kill_target):
		_fail("KO did not settle the session report before despawn")
		_finish(1)
		return
	var maximum_id: int = enemy_ids.back()
	for _tick in range(40):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("corpse timer tick failed")
			_finish(1)
			return
	if actor_nodes.has(kill_target) or int(main.get("selected_entity_id")) != player_id or not _report_has_actor(core.call("combat_report"), kill_target):
		_fail("despawn removed the body incorrectly or lost the frozen report actor")
		_finish(1)
		return
	for _tick in range(200):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("respawn timer tick failed")
			_finish(1)
			return
	var respawn_ids: Array[int] = []
	for raw_id in main.get("actor_roles_by_id"):
		if str(main.get("actor_roles_by_id")[raw_id]) == "enemy":
			respawn_ids.append(int(raw_id))
	if respawn_ids.size() != 8 or respawn_ids.max() <= maximum_id or actor_nodes.has(respawn_ids.max()) == false:
		_fail("field respawn did not create a body with a new EntityId and preserve the region count")
		_finish(1)
		return
	if core.call("field_actor_kind", respawn_ids.max()) != "monster":
		_fail("respawn did not attach a fresh Monster field registration")
		_finish(1)
		return

	print("FIELD_ROSTER_VERIFY_OK actors=8 types=4 cap=12 ray_click=EntityId target_ring=EntityId multi_session=2 outsider_unchanged=true telegraph_id=stable report_identity_frozen=true selected_pull=floating-number EntityId KO/despawn/respawn=new-EntityId=true")
	_finish(0)


func _current_hp(view: Dictionary, actor_id: int) -> int:
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == actor_id:
			return int(entity.get("current_hp", -1))
	return -1


func _is_alive(view: Dictionary, actor_id: int) -> bool:
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == actor_id:
			return bool(entity.get("alive", false))
	return false


func _report_has_actor(report: Dictionary, actor_id: int) -> bool:
	for actor in report.get("actors", []):
		if actor is Dictionary and int(actor.get("actor_id", -1)) == actor_id:
			return true
	return false


func _fail(message: String) -> void:
	failures.append(message)
	push_error(message)


func _finish(exit_code: int) -> void:
	verification_finished = true
	if failures.is_empty():
		print("FIELD_ROSTER_VERIFY_OK")
	quit(exit_code)
