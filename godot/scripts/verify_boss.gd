extends SceneTree

var verification_finished := false
var failures: Array[String] = []
var observed_phases: Array[String] = []
var summoned_ids: Dictionary = {}
var summon_navigation_verified: Dictionary = {}
var cone_visual_seen := false
var circle_visual_seen := false
var circle_mesh_reused := false
var poison_seen := false
var support_action_counts: Dictionary = {}
var support_rejection_counts: Dictionary = {}
var measured_combat_ticks := 0
var measured_tick_usec_total := 0
var measured_tick_usec_max := 0
var measured_tick_usec_samples: Array[int] = []
var measured_physics_callback_usec_samples: Array[int] = []
var measured_npc_query_pairs := 0
var measured_spatial_candidates := 0
var measured_los_rays := 0
var measured_candidate_los_rays := 0
var measured_operation_counts: Dictionary = {}
var measured_stage_totals: Dictionary = {}
var measured_stage_max: Dictionary = {}
var measured_actor_nodes_max := 0

const MAX_VERIFICATION_FRAMES := 7200
const MAX_BOSS_TICKS := 1200


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_boss")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("boss verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_boss() -> void:
	print("BOSS_VERIFY_BEGIN")
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	main.get_node("PauseCoordinator").set_physics_process(false)
	var core: Object = main.get("core")
	if core == null or not bool(main.get("field_mode")):
		_fail("normal forest scene did not initialize the Rust field core")
		_finish(1)
		return
	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	for _frame in range(240):
		await physics_frame
		if navigation_region != null and NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			break
	if navigation_region == null or NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) == 0:
		_fail("forest NavigationServer map did not become ready")
		_finish(1)
		return
	var guardian_id := -1
	for _tick in range(30):
		await physics_frame
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("field spawn tick failed: %s" % str(core.call("last_error")))
			_finish(1)
			return
		guardian_id = _guardian_id(main)
		if guardian_id >= 0 and _ordinary_enemy_ids(main).size() == 8:
			break
	if guardian_id < 0 or _ordinary_enemy_ids(main).size() != 8:
		_fail("expected eight ordinary region monsters plus one separate guardian")
		_finish(1)
		return
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var guardian := actor_nodes[guardian_id] as CharacterBody3D
	var safe_camp := main.get_node_or_null("SafeCampMarker") as Node3D
	var guardian_area := main.get_node_or_null("GuardianAreaMarker") as Node3D
	var safe_label := safe_camp.get_node_or_null("Label") as Label3D if safe_camp != null else null
	var guardian_label := guardian_area.get_node_or_null("Label") as Label3D if guardian_area != null else null
	if safe_camp == null or guardian_area == null or safe_label == null or guardian_label == null or safe_camp.global_position.distance_to(guardian_area.global_position) < 12.0 or safe_label.text != "安全なキャンプ" or guardian_label.text != "守護者エリア":
		_fail("the forest scene does not visually distinguish the safe camp and northern guardian area")
		_finish(1)
		return
	if guardian == null or str(guardian.get_meta("appearance_key", "")) != "forest_guardian":
		_fail("guardian lifecycle event did not create the typed body")
		_finish(1)
		return
	var guardian_shape := guardian.get_node("CollisionShape3D").shape as CapsuleShape3D
	var guardian_agent := guardian.get_node("NavigationAgent3D") as NavigationAgent3D
	if guardian_shape == null or guardian_shape.radius < 0.8 or guardian_shape.height < 2.6 or guardian_agent == null or guardian_agent.radius < guardian_shape.radius:
		_fail("guardian visual, collision and NavigationAgent scale are inconsistent")
		_finish(1)
		return
	var ring_nodes: Dictionary = main.get("selection_ring_nodes")
	main.set("selected_entity_id", guardian_id)
	main.call("_refresh_hud")
	if not ring_nodes.has(guardian_id) or not (ring_nodes[guardian_id] as MeshInstance3D).visible:
		_fail("guardian EntityId selection did not update the target ring")
		_finish(1)
		return
	if not core.call("enable_practice_fixture_access"):
		_fail("boss combat acceptance could not enable its explicit no-reward practice fixture")
		_finish(1)
		return
	(main.get_node("HUD") as CanvasLayer).set_practice_fixture_mode(true)
	if not core.call("set_perception_axis", "hp", "precise") or not core.call("set_perception_axis", "statuses", "precise") or not core.call("set_perception_axis", "telegraph", "basic"):
		_fail("could not configure precise HP/status and shape-only telegraph observations for the scene fixture")
		_finish(1)
		return
	var default_feedback := str(main.get_node("HUD/Layout/CommandPanel/Content/TabHeader/MessagePreview").text)
	if default_feedback.contains("50%") or default_feedback.contains("20%"):
		_fail("default phase presentation disclosed a threshold")
		_finish(1)
		return
	var party_nodes: Dictionary = main.get("party_nodes")
	var boss_position := guardian.global_position
	(main.get("player") as CharacterBody3D).global_position = boss_position + Vector3(0.0, 0.0, 7.5)
	(party_nodes["tank"] as CharacterBody3D).global_position = boss_position + Vector3(0.0, 0.0, 2.2)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = boss_position + Vector3(1.2, 0.0, 2.8)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = boss_position + Vector3(-1.5, 0.0, 3.3)
	if not main.call("_commit_demo_positions"):
		_fail("could not place the party in the guardian arena")
		_finish(1)
		return
	main.set("performance_diagnostics_enabled", true)
	var initial_region_ids := _ordinary_enemy_ids(main)
	main.set("selected_entity_id", guardian_id)
	main.call("_start_combat_session")
	if str(core.call("party_state").get("order", "")) != "attack" or int(core.call("party_state").get("target_id", -1)) != guardian_id:
		_fail("F5/Attack did not explicitly target the selected guardian")
		_finish(1)
		return
	if int(main.call("_advance_core_combat_tick")) < 0 or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("the selected guardian did not start its isolated session")
		_finish(1)
		return
	var ambient_id := int(_ordinary_enemy_ids(main)[0])
	var player_id := int(main.get("entity_ids_by_role")["player"])
	if not core.call("queue_skill", player_id, ambient_id, "magic_bolt") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("could not test the guardian session boundary against a normal monster")
		_finish(1)
		return
	var outside_session_rejected := false
	for rejection in core.call("combat_rejections"):
		if rejection is Dictionary and str(rejection.get("reason", "")) == "outside_active_session":
			outside_session_rejected = true
	if not outside_session_rejected:
		_fail("ordinary region monster joined the guardian encounter without an explicit request")
		_finish(1)
		return
	var session_start_tick := int(core.call("current_tick"))
	var last_support_tick := -1
	var ticks := 0
	var combat_navigation_speed_verified := false
	while ticks < MAX_BOSS_TICKS and core.call("combat_report").is_empty():
		if int(main.get("combat_frame_accumulator")) == 2:
			var current_tick := int(core.call("current_tick"))
			if current_tick != last_support_tick:
				_queue_supported_player_action(core, player_id, guardian_id, main.get("entity_ids_by_role"))
				last_support_tick = current_tick
		await physics_frame
		var previous_tick := int(core.call("current_tick"))
		var tick_started_usec := Time.get_ticks_usec()
		main.call("_physics_process", 1.0 / 60.0)
		var tick_elapsed_usec := Time.get_ticks_usec() - tick_started_usec
		if not combat_navigation_speed_verified:
			for party_role in ["tank", "melee_dps", "magic_dps"]:
				var party_agent := (party_nodes[party_role] as CharacterBody3D).get_node("NavigationAgent3D") as NavigationAgent3D
				if not is_equal_approx(party_agent.max_speed, 5.5):
					_fail("party navigation speed should preserve 5.5m/s during boss combat (role=%s speed=%.3f)" % [party_role, party_agent.max_speed])
			combat_navigation_speed_verified = true
		measured_physics_callback_usec_samples.append(tick_elapsed_usec)
		if int(core.call("current_tick")) <= previous_tick:
			continue
		ticks += 1
		measured_combat_ticks += 1
		measured_tick_usec_total += tick_elapsed_usec
		measured_tick_usec_max = maxi(measured_tick_usec_max, tick_elapsed_usec)
		measured_tick_usec_samples.append(tick_elapsed_usec)
		var performance_metrics: Dictionary = main.get("last_performance_metrics")
		if not performance_metrics.has("candidate_nav_closest_point_request_count") or not performance_metrics.has("candidate_nav_closest_point_cache_hit_count"):
			_fail("performance sampling must report candidate closest-point cache requests and hits")
			_finish(1)
			return
		if int(performance_metrics.get("candidate_nav_closest_point_cache_hit_count", 0)) <= 0:
			_fail("static navigation candidate checks should reuse closest-point results for repeated positions")
			_finish(1)
			return
		_record_performance_sample(performance_metrics)
		measured_npc_query_pairs += int(performance_metrics.get("core_los_replan_count", 0))
		measured_spatial_candidates += int(performance_metrics.get("candidate_query_count", 0))
		measured_los_rays += int(performance_metrics.get("combat_los_count", 0))
		measured_candidate_los_rays += int(performance_metrics.get("candidate_los_count", 0))
		measured_actor_nodes_max = maxi(measured_actor_nodes_max, (main.get("actor_nodes_by_id") as Dictionary).size())
		_observe_tick(main, core, guardian_id, player_id)
		for rejection in core.call("combat_rejections"):
			if rejection is Dictionary:
				var reason := str(rejection.get("reason", "unknown"))
				support_rejection_counts[reason] = int(support_rejection_counts.get(reason, 0)) + 1
		if not failures.is_empty():
			_finish(1)
			return
		var roles: Dictionary = main.get("actor_roles_by_id")
		var actor_nodes_now: Dictionary = main.get("actor_nodes_by_id")
		for actor_id_value in roles.keys():
			var actor_id := int(actor_id_value)
			var body := actor_nodes_now.get(actor_id) as CharacterBody3D
			if body != null and str(body.get_meta("appearance_key", "")) == "poison_spider" and not initial_region_ids.has(actor_id):
				summoned_ids[actor_id] = true
				var add_agent := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
				if add_agent != null:
					summon_navigation_verified[actor_id] = true
	if core.call("combat_report").is_empty():
		_fail("supported guardian fight did not freeze a report within %d ticks" % MAX_BOSS_TICKS)
		_finish(1)
		return
	var report: Dictionary = core.call("combat_report")
	if str(report.get("outcome", "")) != "victory":
		print("BOSS_VERIFY_DIAGNOSTIC ticks=%d phases=%s adds=%s actions=%s rejections=%s report=%s positions=%s" % [ticks, str(observed_phases), str(summoned_ids.keys()), str(support_action_counts), str(support_rejection_counts), str(report), str([(main.get("player") as CharacterBody3D).global_position, (party_nodes["tank"] as CharacterBody3D).global_position, (party_nodes["melee_dps"] as CharacterBody3D).global_position, (party_nodes["magic_dps"] as CharacterBody3D).global_position])])
		_fail("supported main-scene guardian encounter ended as %s after %d ticks" % [str(report.get("outcome", "")), ticks])
		_finish(1)
		return
	if observed_phases != ["毒気", "激昂"] or not cone_visual_seen or not circle_visual_seen or not circle_mesh_reused:
		_fail("main-scene phase/area acceptance missed: phases=%s cone=%s circle=%s mesh_reused=%s" % [str(observed_phases), str(cone_visual_seen), str(circle_visual_seen), str(circle_mesh_reused)])
		_finish(1)
		return
	if not poison_seen or summoned_ids.size() != 2:
		_fail("main-scene poison or two-summon acceptance missed: poison=%s adds=%d" % [str(poison_seen), summoned_ids.size()])
		_finish(1)
		return
	if summon_navigation_verified.size() != 2:
		_fail("summoned spiders did not receive shared field NavigationAgent bodies")
		_finish(1)
		return
	var player_report := _report_actor(report, player_id)
	if player_report.is_empty() or int(player_report.get("mana_spent", 0)) <= 0 or int(player_report.get("cleansed_status_count", 0)) <= 0:
		_fail("player support/cleanse did not reach the normal boss report row: %s" % str(player_report))
		_finish(1)
		return
	var frozen_report := report.duplicate(true)
	for _tick in range(42):
		await physics_frame
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("post-victory corpse retirement tick failed")
			_finish(1)
			return
	if core.call("combat_report") != frozen_report or actor_nodes.has(guardian_id):
		_fail("victory report did not stay frozen through normal boss corpse retirement")
		_finish(1)
		return
	for actor_id in summoned_ids:
		if actor_nodes.has(actor_id):
			_fail("normally retired summon body remained after the corpse window")
			_finish(1)
			return
	if not core.call("can_rechallenge_boss", "forest_guardian"):
		_fail("victory plus normal corpse retirement did not enable explicit guardian rechallenge")
		_finish(1)
		return
	main.call("_rechallenge_boss")
	var first_rechallenge_id := int(main.get("selected_entity_id"))
	if first_rechallenge_id < 0 or first_rechallenge_id == guardian_id:
		_fail("explicit victory rechallenge did not allocate a fresh guardian EntityId")
		_finish(1)
		return
	main.call("_start_combat_session")
	if int(main.call("_advance_core_combat_tick")) < 0 or not bool(core.call("combat_session_summary").get("active", false)):
		_fail("rechallenged guardian did not start a fresh session")
		_finish(1)
		return
	if not core.call("request_combat_retreat") or int(main.call("_advance_core_combat_tick")) < 0:
		_fail("rechallenged guardian session did not use the normal retreat path")
		_finish(1)
		return
	if str(core.call("combat_report").get("outcome", "")) != "retreat" or actor_nodes.has(first_rechallenge_id):
		_fail("retreat report did not freeze before guardian body cleanup")
		_finish(1)
		return
	await physics_frame
	if int(main.call("_advance_core_combat_tick")) < 0 or not core.call("can_rechallenge_boss", "forest_guardian"):
		_fail("retreat cleanup did not refresh the adapter-confirmed guardian spawn point")
		_finish(1)
		return
	main.call("_rechallenge_boss")
	var second_rechallenge_id := int(main.get("selected_entity_id"))
	core.call("set_perception_axis", "hp", "precise")
	if second_rechallenge_id < 0 or second_rechallenge_id == first_rechallenge_id or _hp_for_actor(core.call("perception_view"), second_rechallenge_id) != 600:
		_fail("rechallenge after retreat did not reset the guardian to fresh HP/state")
		_finish(1)
		return
	print("BOSS_VERIFY_RESULT fixture=explicit-practice rewards=none outcome=victory ticks=%d phases=%s summons=%d poison=%s cleanse=%d retreat=PASS fresh_rechallenge=PASS" % [ticks, str(observed_phases), summoned_ids.size(), str(poison_seen), int(player_report.get("cleansed_status_count", 0))])
	print("BOSS_VERIFY_FRAME_RATE physics=60Hz combat=20Hz; visual_nodes=%d" % (main.get("telegraph_nodes") as Dictionary).size())
	print("BOSS_VERIFY_PHYSICS_CALLBACK sampled_callbacks=%d scope=headless_manual_main_physics_process avg_ms=%.3f median_ms=%.3f p95_ms=%.3f p99_ms=%.3f max_ms=%.3f over_16_7ms=%d over_50ms=%d" % [measured_physics_callback_usec_samples.size(), float(_mean_usec(measured_physics_callback_usec_samples)) / 1000.0, float(_percentile_usec(measured_physics_callback_usec_samples, 0.50)) / 1000.0, float(_percentile_usec(measured_physics_callback_usec_samples, 0.95)) / 1000.0, float(_percentile_usec(measured_physics_callback_usec_samples, 0.99)) / 1000.0, float(_max_usec(measured_physics_callback_usec_samples)) / 1000.0, _count_over_budget(measured_physics_callback_usec_samples, 16700), _count_over_budget(measured_physics_callback_usec_samples, 50000)])
	var average_tick_ms := float(measured_tick_usec_total) / float(maxi(1, measured_combat_ticks)) / 1000.0
	print("BOSS_VERIFY_PERF sampled_ticks=%d scope=headless_game_demo_physics_process avg_ms=%.3f median_ms=%.3f p95_ms=%.3f p99_ms=%.3f max_ms=%.3f over_50ms=%d over_16_7ms=%d" % [measured_combat_ticks, average_tick_ms, float(_percentile_usec(measured_tick_usec_samples, 0.50)) / 1000.0, float(_percentile_usec(measured_tick_usec_samples, 0.95)) / 1000.0, float(_percentile_usec(measured_tick_usec_samples, 0.99)) / 1000.0, float(measured_tick_usec_max) / 1000.0, _count_over_budget(measured_tick_usec_samples, 50000), _count_over_budget(measured_tick_usec_samples, 16700)])
	print("BOSS_VERIFY_QUERY_LOAD sampled_ticks=%d actor_nodes_max=%d npc_pairs=%d candidates=%d combat_los_rays=%d candidate_los_rays=%d candidate_nav_requests=%d candidate_nav_calls=%d candidate_nav_cache_hits=%d spawn_nav_requests=%d spawn_nav_calls=%d spawn_nav_cache_hits=%d nav_paths=%d spawn_points=%d" % [measured_combat_ticks, measured_actor_nodes_max, measured_npc_query_pairs, measured_spatial_candidates, measured_los_rays, measured_candidate_los_rays, int(measured_operation_counts.get("candidate_nav_closest_point_request", 0)), int(measured_operation_counts.get("nav_closest_point", 0)), int(measured_operation_counts.get("candidate_nav_closest_point_cache_hit", 0)), int(measured_operation_counts.get("spawn_nav_closest_point_request", 0)), int(measured_operation_counts.get("spawn_nav_closest_point", 0)), int(measured_operation_counts.get("spawn_nav_closest_point_cache_hit", 0)), int(measured_operation_counts.get("nav_path", 0)), int(measured_operation_counts.get("spawn_query", 0))])
	_print_performance_stages()
	_finish(0)


func _record_performance_sample(metrics: Dictionary) -> void:
	for key_value in metrics.keys():
		var key := str(key_value)
		if key.ends_with("_count"):
			var operation := key.trim_suffix("_count")
			measured_operation_counts[operation] = int(measured_operation_counts.get(operation, 0)) + int(metrics[key])
		elif key.ends_with("_usec"):
			var stage := key.trim_suffix("_usec")
			var elapsed := int(metrics[key])
			measured_stage_totals[stage] = int(measured_stage_totals.get(stage, 0)) + elapsed
			measured_stage_max[stage] = maxi(int(measured_stage_max.get(stage, 0)), elapsed)


func _percentile_usec(samples: Array[int], percentile: float) -> int:
	if samples.is_empty():
		return 0
	var ordered := samples.duplicate()
	ordered.sort()
	var index := clampi(int(ceil(float(ordered.size()) * percentile)) - 1, 0, ordered.size() - 1)
	return ordered[index]


func _mean_usec(samples: Array[int]) -> int:
	var total := 0
	for sample in samples:
		total += sample
	return int(round(float(total) / float(maxi(1, samples.size()))))


func _max_usec(samples: Array[int]) -> int:
	var result := 0
	for sample in samples:
		result = maxi(result, sample)
	return result


func _count_over_budget(samples: Array[int], budget_usec: int) -> int:
	var count := 0
	for sample in samples:
		if sample > budget_usec:
			count += 1
	return count


func _print_performance_stages() -> void:
	var stages := measured_stage_totals.keys()
	stages.sort()
	for stage_value in stages:
		var stage := str(stage_value)
		var average_ms := float(measured_stage_totals[stage]) / float(maxi(1, measured_combat_ticks)) / 1000.0
		var maximum_ms := float(measured_stage_max[stage]) / 1000.0
		var operation_count := int(measured_operation_counts.get(stage, 0))
		print("BOSS_VERIFY_PERF_STAGE name=%s avg_ms=%.3f max_ms=%.3f operations=%d" % [stage, average_ms, maximum_ms, operation_count])


func _queue_supported_player_action(core: Object, player_id: int, guardian_id: int, ids_by_role: Dictionary) -> void:
	var status: Dictionary = core.call("combat_status", player_id)
	if status.is_empty() or not status.get("cast", {}).is_empty() or int(status.get("gcd_remaining_ticks", 0)) > 0 or int(status.get("recovery_remaining_ticks", 0)) > 0:
		return
	var cooldowns: Dictionary = status.get("cooldowns", {})
	var view: Dictionary = core.call("perception_view")
	var entities: Array = view.get("entities", [])
	var by_id: Dictionary = {}
	for entity in entities:
		if entity is Dictionary:
			by_id[int(entity.get("id", -1))] = entity
	var can_use := func(skill_id: String, cost: int) -> bool:
		return int(status.get("current_mp", 0)) >= cost and int(cooldowns.get(skill_id, 0)) == 0
	var living: Array[Dictionary] = []
	var knocked_out: Array[int] = []
	for role in ["tank", "melee_dps", "magic_dps"]:
		var actor_id := int(ids_by_role[role])
		var actor: Dictionary = by_id.get(actor_id, {})
		if bool(actor.get("alive", false)):
			living.append(actor)
			for value in actor.get("statuses", []):
				if value is Dictionary and str(value.get("id", "")) == "poison" and can_use.call("cleanse", 8):
					_submit_support(core, player_id, actor_id, "cleanse")
					return
		else:
			knocked_out.append(actor_id)
	if not knocked_out.is_empty() and can_use.call("resurrection", 30):
		_submit_support(core, player_id, knocked_out[0], "resurrection")
		return
	var lowest_actor_id := -1
	var lowest_percent := 100
	for actor in living:
		var maximum_hp := maxi(1, int(actor.get("maximum_hp", 1)))
		var percent := int(actor.get("current_hp", 0)) * 100 / maximum_hp
		if percent < lowest_percent:
			lowest_percent = percent
			lowest_actor_id = int(actor.get("id", -1))
	if lowest_actor_id >= 0 and lowest_percent <= 85 and can_use.call("quick_heal", 12):
		_submit_support(core, player_id, lowest_actor_id, "quick_heal")
		return
	var tank_id := int(ids_by_role["tank"])
	var tank: Dictionary = by_id.get(tank_id, {})
	var tank_is_alive := bool(tank.get("alive", false))
	var tank_statuses: Dictionary = {}
	for value in tank.get("statuses", []):
		if value is Dictionary:
			tank_statuses[str(value.get("id", ""))] = true
	if tank_is_alive and not tank_statuses.has("protection") and can_use.call("protection", 12):
		_submit_support(core, player_id, tank_id, "protection")
		return
	var barrier_target := tank_id if tank_is_alive else lowest_actor_id
	var barrier_statuses := tank_statuses if tank_is_alive else {}
	if barrier_target >= 0 and not barrier_statuses.has("barrier") and can_use.call("barrier", 14):
		_submit_support(core, player_id, barrier_target, "barrier")
		return
	if int(status.get("current_mp", 0)) < 12 and can_use.call("meditation", 0):
		_submit_support(core, player_id, player_id, "meditation")
		return
	if can_use.call("magic_bolt", 5):
		_submit_support(core, player_id, guardian_id, "magic_bolt")


func _submit_support(core: Object, player_id: int, target_id: int, skill_id: String) -> void:
	if core.call("queue_skill", player_id, target_id, skill_id):
		support_action_counts[skill_id] = int(support_action_counts.get(skill_id, 0)) + 1


func _observe_tick(main: Node, core: Object, guardian_id: int, player_id: int) -> void:
	for event in core.call("combat_events"):
		if not event is Dictionary or int(event.get("actor", -1)) != guardian_id:
			continue
		if str(event.get("kind", "")) == "boss_phase_changed":
			var phase_name := str(event.get("phase_name", ""))
			if phase_name not in observed_phases:
				observed_phases.append(phase_name)
			var phase_feedback := str(main.get_node("HUD/Layout/CommandPanel/Content/TabHeader/MessagePreview").text)
			if phase_feedback.contains("50%") or phase_feedback.contains("20%") or phase_feedback.contains("HP"):
				_fail("phase notification included hidden HP threshold data: %s" % phase_feedback)
		var skill := str(event.get("skill_id", ""))
		if str(event.get("kind", "")) == "cast_started" and skill == "guardian_crush":
			cone_visual_seen = true
	var warnings: Array = core.call("perceived_telegraphs")
	for warning in warnings:
		if not warning is Dictionary:
			continue
		var shape := str(warning.get("shape", ""))
		if shape == "cone":
			cone_visual_seen = true
		elif shape == "circle":
			circle_visual_seen = true
			var visual_id := int(warning.get("id", -1))
			var visuals: Dictionary = main.get("telegraph_nodes")
			if not visuals.has(visual_id):
				continue
			var visual := visuals[visual_id] as MeshInstance3D
			var mesh := visual.mesh
			main.call("_refresh_telegraphs")
			var updated: Dictionary = main.get("telegraph_nodes")
			circle_mesh_reused = updated.has(visual_id) and updated[visual_id] == visual and (updated[visual_id] as MeshInstance3D).mesh == mesh
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary:
			for status in entity.get("statuses", []):
				if status is Dictionary and str(status.get("id", "")) == "poison":
					poison_seen = true


func _guardian_id(main: Node) -> int:
	var nodes: Dictionary = main.get("actor_nodes_by_id")
	for actor_id_value in nodes.keys():
		var body := nodes[actor_id_value] as CharacterBody3D
		if body != null and str(body.get_meta("appearance_key", "")) == "forest_guardian":
			return int(actor_id_value)
	return -1


func _ordinary_enemy_ids(main: Node) -> Array[int]:
	var nodes: Dictionary = main.get("actor_nodes_by_id")
	var result: Array[int] = []
	for actor_id_value in nodes.keys():
		var body := nodes[actor_id_value] as CharacterBody3D
		if body != null and str(body.get_meta("role", "")) == "enemy" and str(body.get_meta("appearance_key", "")) != "forest_guardian":
			result.append(int(actor_id_value))
	result.sort()
	return result


func _query_load_snapshot(main: Node, core: Object) -> Dictionary:
	var queries: Array = core.call("npc_spatial_queries")
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var npc_pairs := 0
	var candidate_count := 0
	var los_pairs: Dictionary = {}
	for query in queries:
		if not query is Dictionary:
			continue
		var actor_id := int(query.get("actor_id", -1))
		var target_id := int(query.get("target_id", -1))
		if actor_id < 0 or target_id < 0 or actor_id == target_id or not actor_nodes.has(actor_id) or not actor_nodes.has(target_id):
			continue
		npc_pairs += 1
		candidate_count += (query.get("candidates", PackedVector3Array()) as PackedVector3Array).size()
		los_pairs["%d:%d" % [actor_id, target_id]] = true
	var role_ids: Dictionary = main.get("entity_ids_by_role")
	var player_id := int(role_ids.get("player", -1))
	if player_id >= 0:
		for role in ["tank", "melee_dps", "magic_dps"]:
			var party_id := int(role_ids.get(role, -1))
			if party_id >= 0 and actor_nodes.has(player_id) and actor_nodes.has(party_id):
				los_pairs["%d:%d" % [player_id, party_id]] = true
		var selected_id := int(main.get("selected_entity_id"))
		if selected_id >= 0 and selected_id != player_id and actor_nodes.has(selected_id):
			los_pairs["%d:%d" % [player_id, selected_id]] = true
	return {"npc_pairs": npc_pairs, "spatial_candidates": candidate_count, "los_rays": los_pairs.size()}


func _report_actor(report: Dictionary, actor_id: int) -> Dictionary:
	for actor in report.get("actors", []):
		if actor is Dictionary and int(actor.get("actor_id", -1)) == actor_id:
			return actor
	return {}


func _hp_for_actor(view: Dictionary, actor_id: int) -> int:
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == actor_id:
			return int(entity.get("current_hp", -1))
	return -1


func _fail(message: String) -> void:
	failures.append(message)
	push_error(message)


func _finish(exit_code: int) -> void:
	verification_finished = true
	if exit_code == 0:
		print("BOSS_VERIFY_PASS")
	else:
		print("BOSS_VERIFY_FAIL %s" % str(failures))
	quit(exit_code)
