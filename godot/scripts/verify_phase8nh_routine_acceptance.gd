extends SceneTree

const WATCHDOG_FRAMES := 24000
const VIEWPORT_SIZES := [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]
const PERF_RUNS := 3
const PERF_TICKS := 200
const PERF_METRIC_NAMES := ["total_tick", "core_advance", "core_spatial_plan", "core_los_replan", "combat_los", "candidate_query", "spawn_query", "growth_scheduler", "hud_projection", "lua_runtime", "lua_projection", "telegraph_update"]

var _finished := false
var _failures: Array[String] = []


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(WATCHDOG_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-H verifier exceeded its frame limit")


func _run() -> void:
	print("PHASE8NH_VERIFY_BEGIN")
	var routine_root := OS.get_environment("HEALER_DUTY_ROUTINES_DIR")
	if routine_root.is_empty() or not FileAccess.file_exists(routine_root.path_join("manifest.toml")):
		_finish(1, "isolated external routine root is not configured")
		return
	var packed := load("res://scenes/main.tscn") as PackedScene
	if packed == null:
		_finish(1, "ordinary main scene could not be loaded")
		return
	var main := packed.instantiate()
	root.add_child(main)
	var core: Object = main.get("core")
	var hud := main.get_node_or_null("HUD") as CanvasLayer
	if core == null or hud == null or not bool(main.get("field_mode")) or bool(main.get("training_fixture_mode")) or bool(core.call("is_practice_fixture_mode")):
		_finish(1, "8N-H requires the ordinary non-practice field")
		return
	if not await _wait_for_normal_field(main):
		_finish(1, "normal field NavigationServer or eight region monsters did not become ready")
		return
	var coordinator := main.get_node("PauseCoordinator") as Node
	coordinator.set_process(false)
	coordinator.set_physics_process(false)
	main.set_process(false)
	main.set_physics_process(false)
	if not core.has_method("routine_manager_status") or not core.has_method("reload_routines") or not core.has_method("routine_tick_metrics") or not core.has_method("routine_diagnostics"):
		_fail("shared routine manager status/reload/metrics/diagnostics API is missing")
		_finish(1)
		return
	var initial_status: Dictionary = core.call("routine_manager_status")
	if not bool(initial_status.get("ready", false)) or not bool(initial_status.get("source_valid", false)):
		_fail("isolated external routines did not validate and activate: %s" % str(initial_status.get("source_error", "")))
	if str(initial_status.get("root", "")) != routine_root:
		_fail("manager status did not report the configured routine root")
	if str(initial_status.get("active_revision", "")).is_empty() or str(initial_status.get("source_revision", "")).is_empty():
		_fail("active/source revisions were not reported")
	if int(initial_status.get("runtime_instances", 0)) > 24:
		_fail("routine instances exceeded the shared 24-instance cap")
	if not core.call("routine_manager_list") is Array or not core.call("routine_diagnostics") is Array:
		_fail("routine list or diagnostic ring API returned an unexpected type")
	if not core.call("validate_routines"):
		_fail("explicit validate operation rejected the active root")
	var skill_source := FileAccess.get_file_as_string(routine_root.path_join("player/growth/offensive_magic.lua"))
	if not skill_source.contains("starter_meditation") or skill_source.contains('"meditation"'):
		_fail("offensive-magic growth route does not use the actual starter_meditation node ID")

	# Empty growth passes must leave the cached UI signature intact.
	var signature := {"h_sentinel": "stable"}
	main.set("_player_growth_ui_signature", signature.duplicate(true))
	var growth_actions := int(main.call("_process_growth_routines"))
	var after_empty_growth: Dictionary = main.get("_player_growth_ui_signature")
	if growth_actions != 0 or str(after_empty_growth.get("h_sentinel", "")) != "stable":
		_fail("an empty growth pass rebuilt the player growth UI signature")

	# The routine page is reached through the existing pause hierarchy and remains inside the viewport.
	main.call("_pause_game")
	hud.call("_on_pause_menu_action", "routines")
	var pause_menu := hud.get_node("Layout/PauseMenu") as Control
	var routine_page := pause_menu.find_child("Routines", true, false) as Control
	var manager_label := pause_menu.find_child("RoutineManagerStatus", true, false) as Label
	var reload_button := pause_menu.find_child("RoutineReloadButton", true, false) as Button
	if routine_page == null or manager_label == null or reload_button == null:
		_fail("routine page is missing manager status or explicit reload control")
		_finish(1)
		return
	for viewport_size in VIEWPORT_SIZES:
		(root as Window).size = viewport_size
		await process_frame
		if not _control_inside(routine_page, viewport_size):
			_fail("routine page exceeded viewport %s: %s" % [str(viewport_size), str(routine_page.get_global_rect())])
	if int(core.call("current_tick")) < 0:
		_fail("invalid core tick while paused")
	if not manager_label.text.contains("source:") or not manager_label.text.contains("active:") or not manager_label.text.contains(routine_root):
		_fail("routine manager root/revisions were not rendered on the pause page")
	if not manager_label.text.contains("routes:") or not manager_label.text.contains("player.attack_support") or not manager_label.text.contains("party.camp_hunting"):
		_fail("registered routine IDs were not grouped by domain on the pause page: %s; active_count=%s; list=%s" % [manager_label.text, str(initial_status.get("active_routine_count", -1)), str(core.call("routine_manager_list"))])
		_finish(1)
		return
	var pause_tick := int(core.call("current_tick"))
	var session_before: Dictionary = core.call("combat_session_summary")
	var common_path := routine_root.path_join("common/monster_combat.lua")
	var original_common := FileAccess.get_file_as_string(common_path)
	if not _write_text(common_path, original_common + "\n-- phase8nh explicit reload revision probe\n"):
		_fail("could not edit isolated routine source")
		_finish(1)
		return
	reload_button.pressed.emit()
	var edited_status: Dictionary = core.call("routine_manager_status")
	if str(edited_status.get("active_revision", "")) == str(initial_status.get("active_revision", "")) or str(edited_status.get("source_revision", "")) != str(edited_status.get("active_revision", "")):
		_fail("valid edited source was not activated by the in-game reload button")
	if int(core.call("current_tick")) != pause_tick or core.call("combat_session_summary") != session_before:
		_fail("routine reload changed the paused Simulation tick or session")
	print("PHASE8NH_RELOAD source=%s active=%s root=%s" % [str(edited_status.get("source_revision", "")), str(edited_status.get("active_revision", "")), str(edited_status.get("root", ""))])

	# An invalid global candidate keeps the previously active version and reports source failure.
	var valid_after_edit := FileAccess.get_file_as_string(common_path)
	var recovered_status: Dictionary = {}
	if not _write_text(common_path, "local =\n"):
		_fail("could not write the isolated invalid-candidate probe")
	else:
		reload_button.pressed.emit()
		var invalid_status: Dictionary = core.call("routine_manager_status")
		if bool(invalid_status.get("source_valid", true)) or str(invalid_status.get("active_revision", "")) != str(edited_status.get("active_revision", "")):
			_fail("invalid candidate did not preserve the previous active revision")
		if not manager_label.text.contains("source不正"):
			_fail("invalid source was displayed as a normal manager state")
		print("PHASE8NH_INVALID source_error=%s active=%s" % [str(invalid_status.get("source_error", "")), str(invalid_status.get("active_revision", ""))])
		if not _write_text(common_path, valid_after_edit):
			_fail("could not restore the isolated valid source")
		else:
			reload_button.pressed.emit()
			recovered_status = core.call("routine_manager_status")
			if not bool(recovered_status.get("source_valid", false)) or str(recovered_status.get("source_revision", "")) != str(recovered_status.get("active_revision", "")):
				_fail("corrected source did not reactivate normally")

	# Removing selected slots during a successful reload must stop automation and disable stale controls.
	var behavior_option := pause_menu.find_child("PlayerBehaviorSlot", true, false) as OptionButton
	var behavior_toggle := pause_menu.find_child("PlayerBehaviorEnabled", true, false) as CheckButton
	var growth_option := pause_menu.find_child("PlayerGrowthSlot", true, false) as OptionButton
	var growth_stats_toggle := pause_menu.find_child("PlayerGrowthStatsEnabled", true, false) as CheckButton
	if behavior_option == null or behavior_toggle == null or growth_option == null or growth_stats_toggle == null:
		_fail("routine page is missing expected behavior/growth selectors")
	else:
		var removed_behavior_status: Dictionary = {}
		var removed_growth_status: Dictionary = {}
		behavior_option.item_selected.emit(1)
		behavior_toggle.toggled.emit(true)
		growth_option.item_selected.emit(1)
		growth_stats_toggle.toggled.emit(true)
		if not bool(main.get("_player_routine_auto_enabled")) or not bool(core.call("player_growth_status").get("stats_enabled", false)):
			_fail("selected player behavior and growth slots could not be enabled for reload-state coverage")
		var manifest_path := routine_root.path_join("manifest.toml")
		var original_manifest := FileAccess.get_file_as_string(manifest_path)
		var player_slot_marker := original_manifest.find("[[player_slots]]")
		var stale_behavior_control_disabled := false
		var stale_growth_control_disabled := false
		if player_slot_marker < 0:
			_fail("isolated manifest did not contain player slot declarations")
		else:
			if not _write_text(manifest_path, original_manifest.substr(0, player_slot_marker)):
				_fail("could not remove isolated player slots")
			reload_button.pressed.emit()
			removed_behavior_status = core.call("player_routine_status")
			removed_growth_status = core.call("player_growth_status")
			if bool(main.get("_player_routine_auto_enabled")) or bool(removed_growth_status.get("stats_enabled", false)) or bool(removed_growth_status.get("skills_enabled", false)):
				_fail("removed slots remained active after a successful reload")
			stale_behavior_control_disabled = behavior_toggle.disabled
			stale_growth_control_disabled = growth_stats_toggle.disabled
		if not _write_text(manifest_path, original_manifest):
			_fail("could not restore isolated manifest")
		else:
			reload_button.pressed.emit()
			if bool(main.get("_player_routine_auto_enabled")) or bool(core.call("player_growth_status").get("stats_enabled", true)):
				_fail("restoring a slot unexpectedly re-enabled automation")
			if player_slot_marker >= 0 and (not stale_behavior_control_disabled or not stale_growth_control_disabled):
				_fail("missing slot controls were not disabled while their selected ID was absent")
			print("PHASE8NH_SLOT_REMOVAL behavior=%s growth=%s" % [str(removed_behavior_status.get("selected_slot_id", "")), str(removed_growth_status.get("selected_slot_id", ""))])

	main.call("_resume_game")
	main.set("performance_diagnostics_enabled", true)
	main.get("performance_physics_samples").clear()
	var target_id := _find_monster(main, "forest_wolf")
	if target_id < 0:
		_fail("ordinary forest wolf target was unavailable for active-route verification")
	else:
		main.set("selected_entity_id", target_id)
		main.call("_start_combat_session")
		if not bool(core.call("combat_session_summary").get("active", false)):
			_fail("normal field did not start a combat session for the selected wolf")
	var tick_before := int(core.call("current_tick"))
	var tick_result := -1
	var tick_metrics: Dictionary = {}
	for _tick in range(20):
		tick_result = int(main.call("_advance_core_combat_tick"))
		tick_metrics = core.call("routine_tick_metrics")
		if int(tick_metrics.get("calls", 0)) > 0:
			break
	if tick_result < 0 or int(core.call("current_tick")) <= tick_before:
		_fail("normal main-scene core tick did not continue after a bad-source reload was repaired")
	var latest_status: Dictionary = core.call("routine_manager_status")
	if int(latest_status.get("calls", 0)) <= 0:
		_fail("real normal-field core tick did not invoke any external routines")
	if int(tick_metrics.get("instructions", 0)) > int(recovered_status.get("tick_instruction_limit", 200000)):
		_fail("external routine tick exceeded the instruction budget")
	print("PHASE8NH_RUNTIME tick=%s calls=%s instructions=%s runtime_us=%s projection_us=%s candidates=%s diagnostics=%s" % [
		str(core.call("current_tick")),
		str(tick_metrics.get("calls", 0)),
		str(tick_metrics.get("instructions", 0)),
		str(tick_metrics.get("lua_elapsed_micros", 0)),
		str(tick_metrics.get("projection_micros", 0)),
		str(tick_metrics.get("party_candidates", 0)),
		str((core.call("routine_diagnostics") as Array).size()),
	])
	if int(latest_status.get("runtime_instances", 0)) > 24:
		_fail("active routine instance count exceeded 24")
	main.queue_free()
	await process_frame
	await _run_performance_suite(packed, routine_root)
	if _failures.is_empty():
		print("PHASE8NH_VERIFY_OK")
		_finish(0)
	else:
		_finish(1)


func _wait_for_normal_field(main: Node) -> bool:
	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		return false
	for _frame in range(360):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			break
	if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) == 0:
		return false
	for _tick in range(100):
		if _live_monster_count(main) >= 8:
			return true
		if int(main.call("_advance_core_combat_tick")) < 0:
			return false
		await physics_frame
	return _live_monster_count(main) >= 8


func _live_monster_count(main: Node) -> int:
	var count := 0
	for value in (main.get("actor_nodes_by_id") as Dictionary).values():
		var body := value as CharacterBody3D
		if body != null and str(body.get_meta("role", "")) == "enemy":
			count += 1
	return count


func _find_monster(main: Node, appearance_key: String) -> int:
	for actor_id_value in (main.get("actor_nodes_by_id") as Dictionary).keys():
		var body := (main.get("actor_nodes_by_id") as Dictionary)[actor_id_value] as CharacterBody3D
		if body != null and str(body.get_meta("appearance_key", "")) == appearance_key:
			return int(actor_id_value)
	return -1


func _run_performance_suite(packed: PackedScene, routine_root: String) -> void:
	var builtin_root := routine_root.path_join("builtin-only")
	if DirAccess.make_dir_recursive_absolute(builtin_root) != OK:
		_fail("could not create an isolated built-in-provider root")
		return
	var builtin_manifest := "schema_version = 1\napi_version = 1\n\n[[routines]]\nid = \"benchmark.unused\"\nkind = \"behavior\"\npath = \"unused.lua\"\n"
	var builtin_script := "return { decide = function(ctx, state) return { decision = { reason = 'unused benchmark route' }, state = state or {} } end }\n"
	if not _write_text(builtin_root.path_join("manifest.toml"), builtin_manifest) or not _write_text(builtin_root.path_join("unused.lua"), builtin_script):
		_fail("could not create a valid isolated manifest with no monster, party, growth or player-slot routes")
		return
	OS.set_environment("HEALER_DUTY_ROUTINES_DIR", builtin_root)
	var baseline_main := packed.instantiate()
	root.add_child(baseline_main)
	var baseline_core: Object = baseline_main.get("core")
	if baseline_core == null or not await _wait_for_normal_field(baseline_main):
		_fail("built-in baseline field did not initialize for a comparable performance snapshot")
		baseline_main.queue_free()
		await process_frame
		return
	var guardian_id := _find_monster(baseline_main, "forest_guardian")
	for _tick in range(60):
		if guardian_id >= 0:
			break
		if int(baseline_main.call("_advance_core_combat_tick")) < 0:
			_fail("normal field tick failed while preparing the guardian snapshot")
			break
		await physics_frame
		guardian_id = _find_monster(baseline_main, "forest_guardian")
	if guardian_id < 0 or bool(baseline_core.call("combat_session_summary").get("active", false)):
		_fail("normal, non-practice guardian snapshot could not be prepared at a saveable boundary")
		baseline_main.queue_free()
		await process_frame
		return
	var snapshot_path := str(baseline_main.get("_save_slot_path"))
	if not bool(baseline_core.call("save_to_path", snapshot_path, "forest")):
		_fail("could not save the isolated normal-field performance snapshot: %s" % str(baseline_core.call("last_error")))
		baseline_main.queue_free()
		await process_frame
		return
	var snapshot_hash := FileAccess.get_sha256(snapshot_path)
	var baseline_signature := _simulation_signature(baseline_core)
	var baseline_tick := int(baseline_core.call("current_tick"))
	print("PHASE8NH_PERF_BASELINE sha256=%s tick=%d actors=%d practice=false" % [snapshot_hash, baseline_tick, (baseline_core.call("field_actor_projections") as Array).size()])
	baseline_main.queue_free()
	await process_frame
	await physics_frame

	for scenario in ["field", "guardian"]:
		for mode in ["builtin", "lua-player-off", "lua-player-on"]:
			var source_root := builtin_root if mode == "builtin" else routine_root
			for run_index in range(PERF_RUNS):
				var result: Dictionary = await _measure_comparable_run(
					packed,
					source_root,
					mode,
					scenario,
					snapshot_path,
					snapshot_hash,
					baseline_signature,
					run_index + 1
				)
				if not bool(result.get("ok", false)):
					_fail("performance sample %s/%s run %d failed: %s" % [scenario, mode, run_index + 1, str(result.get("error", "unknown"))])
				else:
					_print_performance_result(result)
	OS.set_environment("HEALER_DUTY_ROUTINES_DIR", routine_root)


func _measure_comparable_run(packed: PackedScene, routine_root: String, mode: String, scenario: String, snapshot_path: String, snapshot_hash: String, baseline_signature: String, run_index: int) -> Dictionary:
	OS.set_environment("HEALER_DUTY_ROUTINES_DIR", routine_root)
	var main := packed.instantiate()
	root.add_child(main)
	var pause_coordinator := main.get_node_or_null("PauseCoordinator") as Node
	if pause_coordinator != null:
		pause_coordinator.set_process(false)
		pause_coordinator.set_physics_process(false)
	var core: Object = main.get("core")
	if core == null:
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "core did not initialize"}
	var navigation := main.get("navigation_region") as NavigationRegion3D
	for _frame in range(360):
		await physics_frame
		if navigation != null and NavigationServer3D.map_get_iteration_id(navigation.get_navigation_map()) > 0:
			break
	if navigation == null or NavigationServer3D.map_get_iteration_id(navigation.get_navigation_map()) == 0:
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "Nav map did not become ready"}
	main.set("_save_slot_path", snapshot_path)
	main.call("_load_from_slot", false)
	main.set_physics_process(true)
	for _frame in range(360):
		await physics_frame
		if not bool(main.get("_load_sync_pending")):
			break
	main.set_physics_process(false)
	if bool(main.get("_load_sync_pending")):
		var sync_error := str(main.get("_load_sync_error"))
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "snapshot spatial sync failed: %s" % sync_error}
	core = main.get("core")
	var loaded_routine_status: Dictionary = core.call("routine_manager_status")
	if not bool(loaded_routine_status.get("source_valid", false)) or str(loaded_routine_status.get("root", "")) != routine_root:
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "external routines did not remain configured after snapshot load"}
	if _simulation_signature(core) != baseline_signature:
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "loaded run did not match the saved snapshot %s" % snapshot_hash}
	var target_id := _find_monster(main, "forest_guardian") if scenario == "guardian" else _find_monster(main, "forest_wolf")
	if target_id < 0:
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "requested target was missing from the saved snapshot"}
	if mode == "lua-player-on":
		main.call("_on_player_routine_control_requested", "attack-support", true, false)
	main.set("selected_entity_id", target_id)
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		main.queue_free()
		await process_frame
		return {"ok": false, "error": "normal combat session did not start"}
	main.set("performance_diagnostics_enabled", true)
	main.get("performance_physics_samples").clear()
	var metric_samples: Dictionary = {}
	var count_samples: Dictionary = {}
	for name in PERF_METRIC_NAMES:
		metric_samples[name] = []
		count_samples[name] = []
	var runtime_samples := {
		"calls": [],
		"instructions": [],
		"party_candidate_rows": [],
		"party_candidates": [],
	}
	var player_skill_events := 0
	var cast_events := {"player": 0, "party": 0, "enemy": 0}
	var player_id := int(main.get("entity_ids_by_role").get("player", -1))
	var positions_before := _actor_positions(main)
	var last_event_count := (core.call("diagnostic_combat_events") as Array).size()
	main.set_process(true)
	main.set_physics_process(true)
	for _tick in range(PERF_TICKS):
		for _frame in range(3):
			await physics_frame
		var values: Dictionary = main.get("last_performance_metrics")
		for name in PERF_METRIC_NAMES:
			(metric_samples[name] as Array).append(int(values.get("%s_usec" % name, 0)))
			(count_samples[name] as Array).append(int(values.get("%s_count" % name, 0)))
		var routine_metrics: Dictionary = core.call("routine_tick_metrics")
		for name in runtime_samples:
			(runtime_samples[name] as Array).append(int(routine_metrics.get(name, 0)))
		var events: Array = core.call("diagnostic_combat_events")
		for index in range(last_event_count, events.size()):
			var event: Variant = events[index]
			if event is Dictionary and str(event.get("kind", "")) == "cast_started":
				var caster_id := int(event.get("actor", -1))
				if caster_id == player_id:
					player_skill_events += 1
					cast_events["player"] += 1
				else:
					var caster := (main.get("actor_nodes_by_id") as Dictionary).get(caster_id) as CharacterBody3D
					if caster != null:
						var caster_role := str(caster.get_meta("role", ""))
						var cast_group := "enemy" if caster_role == "enemy" else "party"
						cast_events[cast_group] += 1
		last_event_count = events.size()
	main.set_physics_process(false)
	main.set_process(false)
	var performance_samples: Array = main.get("performance_physics_samples")
	var movement_counts := _actor_movement_counts(main, positions_before)
	var status: Dictionary = core.call("monster_routine_status")
	var result := {
		"ok": true,
		"scenario": scenario,
		"mode": mode,
		"run": run_index,
		"ticks": PERF_TICKS,
		"snapshot_hash": snapshot_hash,
		"metric_samples": metric_samples,
		"count_samples": count_samples,
		"runtime_samples": runtime_samples,
		"physics_samples": performance_samples.duplicate(),
		"calls": int(status.get("calls", 0)),
		"instances": int(status.get("runtime_instances", 0)),
		"memory_bytes": int(status.get("memory_bytes", 0)),
		"memory_peak_bytes": int(status.get("memory_peak_bytes", 0)),
		"player_skill_events": player_skill_events,
		"cast_events": cast_events,
		"moved_actors": int(movement_counts.get("actors", 0)),
		"moved_party": int(movement_counts.get("party", 0)),
		"moved_enemy": int(movement_counts.get("enemy", 0)),
		"movement_meters": float(movement_counts.get("meters", 0.0)),
		"candidate_total": _sum(count_samples["candidate_query"]),
		"spawn_candidate_total": _sum(count_samples["spawn_query"]),
		"spatial_pair_total": _sum(count_samples["core_spatial_plan"]) + _sum(count_samples["core_los_replan"]),
		"combat_los_total": _sum(count_samples["combat_los"]),
		"growth_attempts": _sum(count_samples["growth_scheduler"]),
	}
	main.queue_free()
	await process_frame
	await physics_frame
	return result


func _simulation_signature(core: Object) -> String:
	var rows: Array[String] = []
	for value in core.call("field_actor_projections"):
		if not value is Dictionary:
			continue
		rows.append("%s:%s:%s:%s" % [str(value.get("id", "")), str(value.get("kind", "")), str(value.get("definition_id", "")), str(value.get("position", Vector3.ZERO))])
	rows.sort()
	return "%s|%s|%s|%s" % [str(core.call("current_tick")), str(core.call("party_positions")), ";".join(rows), str(core.call("combat_report"))]


func _print_performance_result(result: Dictionary) -> void:
	var metrics: Dictionary = result.get("metric_samples", {})
	var count_samples: Dictionary = result.get("count_samples", {})
	var runtime_samples: Dictionary = result.get("runtime_samples", {})
	var physics_samples: Array = result.get("physics_samples", [])
	var phase_stats: Array[String] = []
	for name in PERF_METRIC_NAMES:
		var values: Array = metrics.get(name, [])
		phase_stats.append("%s=%d/%d/%d/%d/%d" % [name, _percentile(values, 0.50), _percentile(values, 0.95), _percentile(values, 0.99), _maximum(values), _count_over(values, 50000)])
	var candidate_rows: Array = runtime_samples.get("party_candidate_rows", [])
	var lua_candidates: Array = runtime_samples.get("party_candidates", [])
	var lua_instructions: Array = runtime_samples.get("instructions", [])
	var lua_calls: Array = runtime_samples.get("calls", [])
	var cast_events: Dictionary = result.get("cast_events", {})
	print("PHASE8NH_PERF scenario=%s mode=%s run=%d ticks=%d snapshot=%s phases_us_p50_p95_p99_max_over50={%s} physics_callback_us_p50_p95_p99_max_over50=%d/%d/%d/%d/%d physics_callbacks=%d lua_calls=%d lua_instructions=%d party_candidate_rows=%d party_candidates=%d spatial_pairs=%d combat_los_rays=%d nav_candidates=%d spawn_candidates=%d growth_attempts=%d memory_bytes=%d instance_memory_peak_bytes=%d instances=%d casts_player_party_enemy=%d/%d/%d moved_actors_party_enemy=%d/%d/%d moved_meters=%.2f player_casts=%d renderer_fps=NOT_RUN" % [
		str(result.get("scenario", "")), str(result.get("mode", "")), int(result.get("run", 0)), int(result.get("ticks", 0)), str(result.get("snapshot_hash", "")), ";".join(phase_stats),
		_percentile(physics_samples, 0.50), _percentile(physics_samples, 0.95), _percentile(physics_samples, 0.99), _maximum(physics_samples), _count_over(physics_samples, 50000), physics_samples.size(),
		_sum(lua_calls), _sum(lua_instructions), _sum(candidate_rows), _sum(lua_candidates), int(result.get("spatial_pair_total", 0)), int(result.get("combat_los_total", 0)), int(result.get("candidate_total", 0)), int(result.get("spawn_candidate_total", 0)), int(result.get("growth_attempts", 0)),
		int(result.get("memory_bytes", 0)), int(result.get("memory_peak_bytes", 0)), int(result.get("instances", 0)), int(cast_events.get("player", 0)), int(cast_events.get("party", 0)), int(cast_events.get("enemy", 0)), int(result.get("moved_actors", 0)), int(result.get("moved_party", 0)), int(result.get("moved_enemy", 0)), float(result.get("movement_meters", 0.0)), int(result.get("player_skill_events", 0)),
	])


func _actor_positions(main: Node) -> Dictionary:
	var positions: Dictionary = {}
	for actor_id_value in (main.get("actor_nodes_by_id") as Dictionary):
		var body := (main.get("actor_nodes_by_id") as Dictionary)[actor_id_value] as CharacterBody3D
		if body != null:
			positions[int(actor_id_value)] = body.global_position
	return positions


func _actor_movement_counts(main: Node, positions_before: Dictionary) -> Dictionary:
	var moved_actors := 0
	var moved_party := 0
	var moved_enemy := 0
	var meters := 0.0
	for actor_id_value in positions_before:
		var body := (main.get("actor_nodes_by_id") as Dictionary).get(actor_id_value) as CharacterBody3D
		if body == null:
			continue
		var before_position: Vector3 = positions_before[actor_id_value]
		var distance := before_position.distance_to(body.global_position)
		meters += distance
		if distance < 0.20:
			continue
		moved_actors += 1
		if str(body.get_meta("role", "")) == "enemy":
			moved_enemy += 1
		else:
			moved_party += 1
	return {"actors": moved_actors, "party": moved_party, "enemy": moved_enemy, "meters": meters}


func _percentile(values: Array, quantile: float) -> int:
	if values.is_empty():
		return 0
	var sorted: Array = values.duplicate()
	sorted.sort()
	var index := clampi(int(ceil(float(sorted.size()) * quantile)) - 1, 0, sorted.size() - 1)
	return int(sorted[index])


func _maximum(values: Array) -> int:
	return _percentile(values, 1.0)


func _sum(values: Array) -> int:
	var total := 0
	for value in values:
		total += int(value)
	return total


func _count_over(values: Array, limit: int) -> int:
	var count := 0
	for value in values:
		if int(value) > limit:
			count += 1
	return count


func _write_text(path: String, text_value: String) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(text_value)
	file.close()
	return true


func _control_inside(control: Control, viewport_size: Vector2i) -> bool:
	var rectangle := control.get_global_rect()
	return rectangle.position.x >= -1.0 and rectangle.position.y >= -1.0 \
		and rectangle.end.x <= float(viewport_size.x) + 1.0 \
		and rectangle.end.y <= float(viewport_size.y) + 1.0


func _fail(message: String) -> void:
	_failures.append(message)
	push_error(message)
	print("PHASE8NH_FAIL %s" % message)


func _finish(code: int, message: String = "") -> void:
	if _finished:
		return
	_finished = true
	if not message.is_empty():
		push_error(message)
		print("PHASE8NH_ERROR %s" % message)
	if not _failures.is_empty():
		code = maxi(code, 1)
	quit(code)
