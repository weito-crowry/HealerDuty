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
		var nodes: Dictionary = main.get("actor_nodes_by_id")
		var guardian_spawned := false
		for actor_id in nodes:
			var body := nodes[actor_id] as CharacterBody3D
			guardian_spawned = guardian_spawned or (body != null and str(body.get_meta("appearance_key", "")) == "forest_guardian")
		if roles.values().count("enemy") >= 8 and guardian_spawned:
			break
	if core == null or not bool(main.get("field_mode")):
		_fail("normal main scene did not initialize field mode")
		_finish(1)
		return
	if not core.call("enable_practice_fixture_access"):
		_fail("field roster acceptance could not enable its explicit no-reward practice fixture")
		_finish(1)
		return
	(main.get_node("HUD") as CanvasLayer).set_practice_fixture_mode(true)
	main.call("_refresh_hud")

	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var roles_by_id: Dictionary = main.get("actor_roles_by_id")
	var enemy_ids: Array[int] = []
	var guardian_ids: Array[int] = []
	for raw_id in roles_by_id:
		if str(roles_by_id[raw_id]) == "enemy":
			var actor_id := int(raw_id)
			var body := actor_nodes.get(actor_id) as CharacterBody3D
			if body != null and str(body.get_meta("appearance_key", "")) == "forest_guardian":
				guardian_ids.append(actor_id)
			else:
				enemy_ids.append(actor_id)
	enemy_ids.sort()
	if enemy_ids.size() != 8 or guardian_ids.size() != 1:
		_fail("expected eight ordinary field monsters and one separate guardian, got ordinary=%d guardian=%d" % [enemy_ids.size(), guardian_ids.size()])
		_finish(1)
		return
	var guardian_body := actor_nodes[guardian_ids[0]] as CharacterBody3D
	if str(core.call("field_actor_kind", guardian_ids[0])) != "monster" or guardian_body.get_node_or_null("NavigationAgent3D") == null:
		_fail("separate guardian is missing its ordinary field actor registration or NavigationAgent")
		_finish(1)
		return
	if not _actor_visual_is_valid(guardian_body, "forest_guardian"):
		_finish(1)
		return
	var appearance_keys: Dictionary = {}
	for actor_id in enemy_ids:
		var body := actor_nodes.get(actor_id) as CharacterBody3D
		if body == null or body.get_node_or_null("NavigationAgent3D") == null:
			_fail("EntityId %d has no body or NavigationAgent3D" % actor_id)
			_finish(1)
			return
		if not _actor_visual_is_valid(body, str(body.get_meta("appearance_key", ""))):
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
	var initial_monster_positions: Dictionary = {}
	for actor_id in enemy_ids:
		initial_monster_positions[actor_id] = (actor_nodes[actor_id] as CharacterBody3D).global_position
	for _frame in range(1000):
		await physics_frame
	if not core.call("combat_session_summary").is_empty():
		_fail("field monsters started a session while the party remained outside their detection range")
		_finish(1)
		return
	var patrol_moved := false
	for actor_id in enemy_ids:
		var body := actor_nodes[actor_id] as CharacterBody3D
		if body.global_position.distance_to(initial_monster_positions[actor_id]) >= 0.25:
			patrol_moved = true
			break
	if not patrol_moved:
		_fail("Godot NavigationAgent did not move any idle monster along a reachable patrol candidate")
		_finish(1)
		return

	# E selects the nearest enemy first and then advances by distance and EntityId.
	var party_ids: Dictionary = main.get("entity_ids_by_role")
	var player_id := int(party_ids["player"])
	main.set("selected_entity_id", player_id)
	main.call("_cycle_enemy_target")
	var selectable_enemy_ids := enemy_ids.duplicate()
	selectable_enemy_ids.append_array(guardian_ids)
	if not selectable_enemy_ids.has(int(main.get("selected_entity_id"))):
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
	if not core.call("combat_session_summary").is_empty() or not str(main.get_node("HUD/Layout/CommandPanel/Content/TabHeader/MessagePreview").text).contains("生存中の敵"):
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
	var party_nodes: Dictionary = main.get("party_nodes")
	for index in range(enemy_ids.size()):
		var body := actor_nodes[enemy_ids[index]] as CharacterBody3D
		body.global_position = spawn_points[index]
	player_body.global_position = spawn_points[4] + Vector3(-5.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-3.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-4.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-6.0, 0.0, 2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not prepare the field actors near the spider home anchor")
		_finish(1)
		return

	# A proactive wolf starts a natural field session, then a same-species wolf joins over LOS.
	var wolf_home := spawn_points[2]
	var wolf_first := enemy_ids[2]
	var wolf_second := enemy_ids[3]
	(actor_nodes[wolf_first] as CharacterBody3D).global_position = wolf_home
	(actor_nodes[wolf_second] as CharacterBody3D).global_position = wolf_home + Vector3(0.0, 0.0, 6.0)
	player_body.global_position = wolf_home + Vector3(0.0, 0.0, -6.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = wolf_home + Vector3(1.0, 0.0, -6.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = wolf_home + Vector3(-1.0, 0.0, -6.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = wolf_home + Vector3(0.0, 0.0, -5.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not prepare the proactive wolf and social-link layout")
		_finish(1)
		return
	var wolf_spatial_queries: Array = core.call("npc_spatial_queries")
	var wolf_los: PackedInt64Array = main.call("_collect_combat_los", wolf_spatial_queries)
	if not _has_clear_los(wolf_los, wolf_first, player_id) or not _has_clear_los(wolf_los, wolf_second, wolf_first):
		_fail("Godot LOS adapter did not expose the intended wolf detection and social-link rays: %s" % str(wolf_los))
		_finish(1)
		return
	if int(main.call("_advance_core_combat_tick")) < 0 or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("proactive wolf did not start a session from its current visible party target: state=%s error=%s" % [str(core.call("party_state")), str(core.call("last_error"))])
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("natural wolf session could not finish through the ordinary retreat path")
		_finish(1)
		return
	var wolf_report: Dictionary = core.call("combat_report")
	if not _report_has_actor(wolf_report, wolf_first) or not _report_has_actor(wolf_report, wolf_second):
		_fail("same-species wolf did not join the natural session roster: %s" % str(wolf_report))
		_finish(1)
		return
	if not _report_actor_name(wolf_report, wolf_first).contains("森林狼") or not _report_actor_name(wolf_report, wolf_second).contains("森林狼"):
		_fail("natural aggro/join report lost registered monster identity: %s" % str(wolf_report.get("actors", [])))
		_finish(1)
		return
	for index in range(enemy_ids.size()):
		(actor_nodes[enemy_ids[index]] as CharacterBody3D).global_position = spawn_points[index]
	player_body.global_position = Vector3(0.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = Vector3(-1.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, -2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not clear the wolf detection area after retreat")
		_finish(1)
		return
	for _tick in range(81):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("aggro grace tick failed after the natural wolf retreat")
			_finish(1)
			return
	if not core.call("combat_session_summary").is_empty():
		_fail("natural wolf session immediately re-aggroed during the retreat grace window")
		_finish(1)
		return
	player_body.global_position = spawn_points[4] + Vector3(-5.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-3.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-4.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = spawn_points[4] + Vector3(-6.0, 0.0, 2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not restore the multi-enemy field acceptance layout")
		_finish(1)
		return
	if not core.call("set_perception_axis", "statuses", "precise"):
		_fail("could not enable status observation for the field poison acceptance")
		_finish(1)
		return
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
		_fail("multi-enemy cast did not keep its core telegraph and Godot visual keyed by the same ID: warnings=%s visuals=%s rejections=%s events=%s session=%s report=%s view=%s error=%s" % [str(warnings), str(telegraph_nodes.keys()), str(core.call("combat_rejections")), str(core.call("combat_events")), str(core.call("combat_session_summary")), str(core.call("combat_report")), str(core.call("perception_view").get("entities", [])), str(core.call("last_error"))])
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
	var combat_state := main.get_node("HUD/Layout/CommandPanel/Content/StatusRow/CombatState") as Label
	if combat_state.text != "休憩中" or core.call("combat_report").is_empty():
		_fail("latest result notification replaced the current Rest state or report")
		_finish(1)
		return
	main.call("_apply_party_order", "follow")
	for index in range(enemy_ids.size()):
		(actor_nodes[enemy_ids[index]] as CharacterBody3D).global_position = spawn_points[index]
	player_body.global_position = Vector3(0.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = Vector3(-1.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, -2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not clear proactive enemy detection before monster-specific combat checks")
		_finish(1)
		return
	for _tick in range(81):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field aggro grace tick failed before spider combat")
			_finish(1)
			return
	if not core.call("combat_session_summary").is_empty():
		_fail("field aggro resumed before the spider combat setup")
		_finish(1)
		return

	# Poison is a normal hostile skill and the player's ordinary Cleanse removes it.
	var spider_target_id := enemy_ids[4]
	var poison_tank_id := int(party_ids["tank"])
	var spider_home := spawn_points[4]
	(actor_nodes[spider_target_id] as CharacterBody3D).global_position = spider_home
	(actor_nodes[enemy_ids[5]] as CharacterBody3D).global_position = spawn_points[5] + Vector3(0.0, 0.0, 12.0)
	(actor_nodes[enemy_ids[6]] as CharacterBody3D).global_position = spawn_points[6] + Vector3(0.0, 0.0, 18.0)
	(actor_nodes[enemy_ids[7]] as CharacterBody3D).global_position = spawn_points[7] + Vector3(0.0, 0.0, 20.0)
	player_body.global_position = spider_home + Vector3(-3.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = spider_home + Vector3(-1.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = spider_home + Vector3(-2.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = spider_home + Vector3(-4.0, 0.0, 2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not prepare the spider and party positions")
		_finish(1)
		return
	var spider_queries: Array = core.call("npc_spatial_queries")
	var spider_los: PackedInt64Array = main.call("_collect_combat_los", spider_queries)
	if not _has_clear_los(spider_los, spider_target_id, poison_tank_id):
		_fail("Godot LOS adapter did not return a clear spider-to-tank ray: %s" % str(spider_los))
		_finish(1)
		return
	if int(main.call("_advance_core_combat_tick")) < 0 or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("visible field spider did not naturally start combat")
		_finish(1)
		return
	var spider_cast_started := _combat_event_started(core.call("diagnostic_combat_events"), spider_target_id, "spider_venom")
	for _tick in range(5):
		if spider_cast_started:
			break
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field spider poison request tick failed")
			_finish(1)
			return
		spider_cast_started = _combat_event_started(core.call("diagnostic_combat_events"), spider_target_id, "spider_venom")
	if not spider_cast_started:
		_fail("field spider AI did not request its content-defined poison skill: %s" % str(core.call("diagnostic_combat_events")))
		_finish(1)
		return
	var poison_applied := false
	for _tick in range(12):
		if _has_status(core.call("perception_view"), poison_tank_id, "poison"):
			poison_applied = true
			break
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field spider poison cast completion tick failed")
			_finish(1)
			return
	if not poison_applied:
		_fail("field spider poison did not resolve through the shared status path")
		_finish(1)
		return
	main.set("selected_entity_id", poison_tank_id)
	if not core.call("queue_skill", player_id, poison_tank_id, "cleanse") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("player Cleanse request failed during the field spider encounter: %s" % str(core.call("last_error")))
		_finish(1)
		return
	if _has_status(core.call("perception_view"), poison_tank_id, "poison"):
		_fail("the ordinary player Cleanse did not remove spider poison: hp=%d status=%s events=%s rejections=%s error=%s" % [_current_hp(core.call("perception_view"), poison_tank_id), str(core.call("combat_status", player_id)), str(core.call("diagnostic_combat_events")), str(core.call("combat_rejections")), str(core.call("last_error"))])
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("field spider test encounter could not retreat cleanly")
		_finish(1)
		return
	var spider_report: Dictionary = core.call("combat_report")
	if not _report_has_actor(spider_report, spider_target_id) or not _report_actor_name(spider_report, spider_target_id).contains("毒蜘蛛"):
		_fail("natural spider session report lost its actor identity: %s" % str(spider_report))
		_finish(1)
		return
	for index in range(enemy_ids.size()):
		(actor_nodes[enemy_ids[index]] as CharacterBody3D).global_position = spawn_points[index]
	player_body.global_position = Vector3(0.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = Vector3(-1.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = Vector3(-2.0, 0.0, -2.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not clear spider detection before caster combat")
		_finish(1)
		return
	for _tick in range(81):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field aggro grace tick failed before caster combat")
			_finish(1)
			return

	# The field caster uses its range band, LOS adapter, cast timer, and mana cost.
	var caster_target_id := enemy_ids[6]
	var caster_home := spawn_points[6]
	(actor_nodes[enemy_ids[7]] as CharacterBody3D).global_position = spawn_points[7] + Vector3(0.0, 0.0, 20.0)
	player_body.global_position = caster_home + Vector3(0.0, 0.0, 8.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = caster_home + Vector3(0.5, 0.0, 8.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = caster_home + Vector3(-0.5, 0.0, 8.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = caster_home + Vector3(0.0, 0.0, 9.0)
	if not main.call("_commit_demo_positions"):
		_fail("could not prepare the caster's eight-meter firing range")
		_finish(1)
		return
	var caster_queries: Array = core.call("npc_spatial_queries")
	var caster_los: PackedInt64Array = main.call("_collect_combat_los", caster_queries)
	if not _has_clear_los(caster_los, caster_target_id, int(party_ids["tank"])):
		_fail("Godot LOS adapter did not return a clear caster-to-party ray: %s" % str(caster_los))
		_finish(1)
		return
	var party_hp_before := {
		player_id: _current_hp(core.call("perception_view"), player_id),
		int(party_ids["tank"]): _current_hp(core.call("perception_view"), int(party_ids["tank"])),
		int(party_ids["melee_dps"]): _current_hp(core.call("perception_view"), int(party_ids["melee_dps"])),
		int(party_ids["magic_dps"]): _current_hp(core.call("perception_view"), int(party_ids["magic_dps"])),
	}
	if int(main.call("_advance_core_combat_tick")) < 0 or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("visible field caster did not naturally start combat")
		_finish(1)
		return
	var caster_cast_started := _combat_event_started(core.call("diagnostic_combat_events"), caster_target_id, "caster_bolt")
	for _tick in range(5):
		if caster_cast_started:
			break
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field caster cast request tick failed")
			_finish(1)
			return
		caster_cast_started = _combat_event_started(core.call("diagnostic_combat_events"), caster_target_id, "caster_bolt")
	if not caster_cast_started:
		_fail("field caster did not request its ranged skill through the normal path: %s" % str(core.call("diagnostic_combat_events")))
		_finish(1)
		return
	var caster_cast_completed := false
	for _tick in range(24):
		if _combat_event_seen(core.call("diagnostic_combat_events"), caster_target_id, "cast_completed", "caster_bolt"):
			caster_cast_completed = true
			break
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field caster cast completion tick failed")
			_finish(1)
			return
	var caster_hit_target := _combat_event_target(core.call("diagnostic_combat_events"), caster_target_id, "cast_completed", "caster_bolt")
	if not caster_cast_completed or caster_hit_target < 0 or _current_hp(core.call("perception_view"), caster_hit_target) >= int(party_hp_before.get(caster_hit_target, -1)):
		_fail("field caster bolt did not complete through its range/LOS and effect path: completed=%s target=%d current_hp=%d before=%d events=%s" % [str(caster_cast_completed), caster_hit_target, _current_hp(core.call("perception_view"), caster_hit_target), int(party_hp_before.get(caster_hit_target, -1)), str(core.call("diagnostic_combat_events"))])
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("field caster test encounter could not retreat cleanly")
		_finish(1)
		return

	# A normal single-target pull uses only the selected enemy and does not reuse the practice fixture.
	var kill_target := enemy_ids[4]
	main.set("selected_entity_id", kill_target)
	var target_body := actor_nodes[kill_target] as CharacterBody3D
	player_body.global_position = spawn_points[4] + Vector3(-2.0, 0.0, 0.0)
	target_body.global_position = spawn_points[4] + Vector3(2.0, 0.0, 0.0)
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
	var lethal_hit_number_seen := false
	var lethal_hit_amount := 0
	var target_body_present_on_ko_tick := false
	var overlay_layer := (main.get_node("HUD") as CanvasLayer).get_node("Layout/WorldOverlayLayer") as Control
	var shot_outcomes: Array = []
	for _shot in range(6):
		if not _is_alive(core.call("perception_view"), kill_target):
			break
		if not core.call("queue_skill", player_id, kill_target, "magic_bolt"):
			_fail("selected target could not receive the player's ordinary skill request")
			_finish(1)
			return
		for tick_index in range(42):
			var target_view_before_tick: Dictionary = core.call("perception_view")
			var target_alive_before_tick := _is_alive(target_view_before_tick, kill_target)
			var target_hp_before_tick := _current_hp(target_view_before_tick, kill_target)
			var active_target_number_labels_before_tick := _active_number_label_ids(overlay_layer, kill_target)
			if int(main.call("_advance_core_combat_tick")) < 0:
				_fail("core field combat tick failed during the selected pull")
				_finish(1)
				return
			var target_view_after_tick: Dictionary = core.call("perception_view")
			if target_alive_before_tick and not _is_alive(target_view_after_tick, kill_target):
				target_body_present_on_ko_tick = actor_nodes.has(kill_target) and is_instance_valid(target_body)
				var target_hp_after_tick := _current_hp(target_view_after_tick, kill_target)
				var actual_hp_loss := target_hp_before_tick - target_hp_after_tick
				var projected_hp_damage := 0
				for value in overlay_layer.get("_combat_number_pool"):
					if not value is Dictionary or not bool(value.get("active", false)) or int(value.get("actor_id", -1)) != kill_target:
						continue
					var number := value.get("label") as Label
					if number == null or number.get_instance_id() in active_target_number_labels_before_tick:
						continue
					if not number.text.begins_with("−") or not number.text.trim_prefix("−").is_valid_int():
						continue
					var effective_amount := int(number.text.trim_prefix("−"))
					if effective_amount > 0:
						projected_hp_damage += effective_amount
				if target_body_present_on_ko_tick and actual_hp_loss > 0 and projected_hp_damage == actual_hp_loss:
					lethal_hit_number_seen = true
					lethal_hit_amount = projected_hp_damage
				else:
					_fail("real core lethal hit did not produce its effective floating damage on the KO tick before corpse despawn: hp_loss=%d projected=%d body_present=%s" % [actual_hp_loss, projected_hp_damage, str(target_body_present_on_ko_tick)])
					_finish(1)
					return
			if tick_index == 0:
				shot_outcomes.append({"shot": _shot, "events": core.call("diagnostic_combat_events"), "rejections": core.call("combat_rejections"), "mp": core.call("combat_status", player_id).get("current_mp", -1)})
		for value in overlay_layer.get("_combat_number_pool"):
			if not value is Dictionary or not bool(value.get("active", false)) or int(value.get("actor_id", -1)) != kill_target:
				continue
			var number := value.get("label") as Label
			if number != null and number.text == "−20":
				target_number_seen = true
	if _is_alive(core.call("perception_view"), kill_target):
		_fail("selected monster did not reach KO through the shared skill path: hp=%d player_status=%s shots=%s session=%s report=%s error=%s target_position=%s player_position=%s" % [_current_hp(core.call("perception_view"), kill_target), str(core.call("combat_status", player_id)), str(shot_outcomes), str(core.call("combat_session_summary")), str(core.call("combat_report")), str(core.call("last_error")), str(target_body.global_position), str(player_body.global_position)])
		_finish(1)
		return
	if not target_number_seen:
		_fail("selected monster damage did not project a floating number onto the matching EntityId body")
		_finish(1)
		return
	if not lethal_hit_number_seen:
		_fail("the selected target reached KO without a newly projected effective damage number on its final core hit")
		_finish(1)
		return
	var victory_report: Dictionary = core.call("combat_report")
	if str(victory_report.get("outcome", "")) != "victory" or not _report_has_actor(victory_report, kill_target):
		_fail("KO did not settle the session report before despawn")
		_finish(1)
		return
	var maximum_id: int = enemy_ids.back()
	var despawn_navigation_key := str(kill_target)
	var follow_targets: Dictionary = main.get("last_follow_targets")
	var follow_target_frames: Dictionary = main.get("last_follow_target_frames")
	var movement_signatures: Dictionary = main.get("last_movement_signatures")
	var forced_target_updates: Dictionary = main.get("force_next_target_update")
	follow_targets[despawn_navigation_key] = target_body.global_position
	follow_target_frames[despawn_navigation_key] = Engine.get_physics_frames()
	movement_signatures[kill_target] = {"movement_kind": "approach", "target_id": player_id}
	forced_target_updates[kill_target] = true
	for _tick in range(40):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("corpse timer tick failed")
			_finish(1)
			return
	if actor_nodes.has(kill_target) or int(main.get("selected_entity_id")) != player_id or not _report_has_actor(core.call("combat_report"), kill_target) or follow_targets.has(despawn_navigation_key) or follow_target_frames.has(despawn_navigation_key) or movement_signatures.has(kill_target) or forced_target_updates.has(kill_target):
		_fail("despawn removed the body incorrectly, kept stale movement cache, or lost the frozen report actor")
		_finish(1)
		return
	for _tick in range(200):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("respawn timer tick failed")
			_finish(1)
			return
	var respawn_ids: Array[int] = []
	var guardian_present := false
	var roles_now: Dictionary = main.get("actor_roles_by_id")
	for raw_id in roles_now:
		if str(roles_now[raw_id]) != "enemy":
			continue
		var actor_id := int(raw_id)
		var body := actor_nodes.get(actor_id) as CharacterBody3D
		if body != null and str(body.get_meta("appearance_key", "")) == "forest_guardian":
			guardian_present = true
		else:
			respawn_ids.append(actor_id)
	respawn_ids.sort()
	if respawn_ids.size() != 8 or respawn_ids.back() <= maximum_id or not actor_nodes.has(respawn_ids.back()) or not guardian_present:
		_fail("field respawn did not create a body with a new EntityId and preserve the region count")
		_finish(1)
		return
	if core.call("field_actor_kind", respawn_ids.max()) != "monster":
		_fail("respawn did not attach a fresh Monster field registration")
		_finish(1)
		return
	var respawn_body := actor_nodes[respawn_ids.max()] as CharacterBody3D
	if not _actor_visual_is_valid(respawn_body, str(respawn_body.get_meta("appearance_key", ""))):
		_finish(1)
		return

	# Move the party to a passive slime's home and keep every other monster outside its search radius.
	var hunting_target := enemy_ids[1]
	var hunting_body := actor_nodes.get(hunting_target) as CharacterBody3D
	if hunting_body == null or not _is_alive(core.call("perception_view"), hunting_target):
		_fail("the passive slime hunting target is not alive")
		_finish(1)
		return
	var hunt_home := spawn_points[1]
	player_body.global_position = hunt_home + Vector3(-4.0, 0.0, 0.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = hunt_home + Vector3(-2.0, 0.0, 0.0)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = hunt_home + Vector3(-3.0, 0.0, 2.0)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = hunt_home + Vector3(-5.0, 0.0, 2.0)
	var far_index := 0
	for raw_id in actor_nodes:
		var actor_id := int(raw_id)
		if str(roles_by_id.get(actor_id, "")) != "enemy" or actor_id == hunting_target:
			continue
		var body := actor_nodes[actor_id] as CharacterBody3D
		body.global_position = player_body.global_position + Vector3(18.0 + float(far_index % 3) * 3.0, 0.0, 15.0 + float(far_index / 3) * 3.0)
		far_index += 1
	hunting_body.global_position = hunt_home
	if not main.call("_commit_demo_positions") or not core.call("set_party_hunting_mode", "camp"):
		_fail("could not prepare the main-scene Camp hunting layout")
		_finish(1)
		return
	main.call("_toggle_autonomous_hunting")
	var hunting_button := main.get_node("HUD/Layout/CommandPanel/Content/HuntingRow/HuntingControl/AutonomousHuntingButton") as Button
	if not bool(core.call("party_state").get("autonomous_hunting", false)) or not hunting_button.text.contains("停止"):
		_fail("H control did not start autonomous hunting or update the HUD")
		_finish(1)
		return
	main.call("_toggle_autonomous_hunting")
	if bool(core.call("party_state").get("autonomous_hunting", true)) or bool(core.call("combat_session_summary").get("active", false)):
		_fail("stopping before a pull did not leave the field idle")
		_finish(1)
		return
	main.call("_toggle_autonomous_hunting")
	var hunt_started := false
	for _frame in range(900):
		await physics_frame
		var state: Dictionary = core.call("party_state")
		var session: Dictionary = core.call("combat_session_summary")
		if bool(session.get("active", false)) and str(state.get("hunting_state", "")) == "fight":
			hunt_started = int(state.get("hunting_target_id", -1)) == hunting_target
			break
	if not hunt_started:
		_fail("main-scene Camp hunting did not pull the reachable passive slime: state=%s session=%s error=%s" % [str(core.call("party_state")), str(core.call("combat_session_summary")), str(core.call("last_error"))])
		_finish(1)
		return
	main.call("_toggle_autonomous_hunting")
	if bool(core.call("party_state").get("autonomous_hunting", true)) or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("stopping hunting changed or discarded the current active fight")
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("could not stop the main-scene autonomous test fight")
		_finish(1)
		return
	if str(core.call("combat_report").get("outcome", "")) != "retreat":
		_fail("stopped autonomous test fight did not keep the Retreat report")
		_finish(1)
		return

	print("FIELD_ROSTER_VERIFY_OK actors=8 types=4 cap=12 patrol=reachable-nav natural_aggro=wolf-los+social-join+report-identity spider=poison+player-cleanse caster=8m-los+cast+effect ray_click=EntityId target_ring=EntityId multi_session=outsider-unchanged telegraph_id=stable selected_pull=floating-number lethal_hit=core-effective-%d same_tick_body=true corpse_ticks=40 KO/despawn/respawn=new-EntityId auto_hunt=camp-passive-pull+toggle+retreat" % lethal_hit_amount)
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


func _active_number_label_ids(overlay_layer: Control, actor_id: int) -> Dictionary:
	var result: Dictionary = {}
	for value in overlay_layer.get("_combat_number_pool"):
		if not value is Dictionary or not bool(value.get("active", false)) or int(value.get("actor_id", -1)) != actor_id:
			continue
		var number := value.get("label") as Label
		if number != null:
			result[number.get_instance_id()] = true
	return result


func _report_has_actor(report: Dictionary, actor_id: int) -> bool:
	for actor in report.get("actors", []):
		if actor is Dictionary and int(actor.get("actor_id", -1)) == actor_id:
			return true
	return false


func _actor_visual_is_valid(body: CharacterBody3D, archetype: String) -> bool:
	var visual := body.get_node_or_null("ProfessionBody") as Node3D
	if visual == null or visual.get_class() != "Node3D" or str(visual.get_meta("visual_archetype", "")) != archetype:
		_fail("EntityId %d lost its %s visual root" % [int(body.get_meta("entity_id", -1)), archetype])
		return false
	if visual.get_node_or_null("ModelPose/HeadAnchor") == null or visual.get_node_or_null("ModelPose/WeaponAnchor") == null or visual.get_node_or_null("ModelPose/OffhandAnchor") == null or visual.find_children("*", "MeshInstance3D", true, false).size() < 5:
		_fail("EntityId %d lost its model parts or stable anchors" % int(body.get_meta("entity_id", -1)))
		return false
	return true


func _report_actor_name(report: Dictionary, actor_id: int) -> String:
	for actor in report.get("actors", []):
		if actor is Dictionary and int(actor.get("actor_id", -1)) == actor_id:
			return str(actor.get("display_name", ""))
	return ""


func _has_clear_los(results: PackedInt64Array, source_id: int, target_id: int) -> bool:
	for index in range(0, results.size(), 3):
		if results[index] == source_id and results[index + 1] == target_id and results[index + 2] == 0:
			return true
	return false


func _combat_event_started(events: Array, actor_id: int, skill_id: String) -> bool:
	for event in events:
		if event is Dictionary and str(event.get("kind", "")) == "cast_started" and int(event.get("actor", -1)) == actor_id and str(event.get("skill_id", "")) == skill_id:
			return true
	return false


func _combat_event_seen(events: Array, actor_id: int, kind: String, skill_id: String) -> bool:
	for event in events:
		if event is Dictionary and str(event.get("kind", "")) == kind and int(event.get("actor", -1)) == actor_id and str(event.get("skill_id", "")) == skill_id:
			return true
	return false


func _combat_event_target(events: Array, actor_id: int, kind: String, skill_id: String) -> int:
	for event in events:
		if event is Dictionary and str(event.get("kind", "")) == kind and int(event.get("actor", -1)) == actor_id and str(event.get("skill_id", "")) == skill_id:
			return int(event.get("target", -1))
	return -1


func _has_status(view: Dictionary, actor_id: int, status_id: String) -> bool:
	for entity in view.get("entities", []):
		if not entity is Dictionary or int(entity.get("id", -1)) != actor_id:
			continue
		for status in entity.get("statuses", []):
			if status is Dictionary and str(status.get("id", "")) == status_id:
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
