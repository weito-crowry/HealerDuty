extends SceneTree

const WATCHDOG_FRAMES := 2400
const VIEWPORT_SIZES := [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]
const ROUTINE_TICK_PERIOD := 4
const PERF_TICKS_PER_RUN := 24

var _finished := false
var _failures: Array[String] = []
var _main: Node


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(WATCHDOG_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-E main-scene verification exceeded its frame limit")


func _run() -> void:
	print("PHASE8NE_VERIFY_BEGIN")
	(root as Window).size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "normal main scene could not be loaded")
		return
	_main = packed_scene.instantiate()
	root.add_child(_main)
	var core: Object = _main.get("core")
	var pause_coordinator := _main.get_node_or_null("PauseCoordinator") as Node
	if core == null or not bool(_main.get("field_mode")) or bool(_main.get("training_fixture_mode")) or bool(core.call("is_practice_fixture_mode")):
		_finish(1, "verification requires the ordinary non-practice field")
		return

	var navigation_region := _main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		_finish(1, "ordinary field NavigationRegion is missing")
		return
	var nav_ready := false
	for _frame in range(360):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			nav_ready = true
			break
	if not nav_ready:
		_finish(1, "ordinary field NavigationServer map did not become ready")
		return
	var ordinary_monster_count := 0
	var guardian_id := -1
	for _frame in range(360):
		await physics_frame
		ordinary_monster_count = _ordinary_monster_count(core, _main)
		guardian_id = _find_actor_id(core, _main, "forest_guardian")
		if ordinary_monster_count >= 8 and guardian_id >= 0:
			break
	if ordinary_monster_count < 8 or guardian_id < 0:
		_finish(1, "ordinary monsters and the selectable field guardian did not finish spawning")
		return
	if pause_coordinator != null:
		pause_coordinator.set_process(false)
		pause_coordinator.set_physics_process(false)

	var player_id := int((_main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var tank_id := int((_main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var player := (_main.get("party_nodes") as Dictionary).get("player") as CharacterBody3D
	if player_id < 0 or tank_id < 0 or player == null:
		_finish(1, "ordinary player/tank actors are missing")
		return
	if player.get_node_or_null("NavigationAgent3D") == null:
		_fail("player body should have a NavigationAgent3D for opt-in target following")
	if bool(_main.get("_player_routine_auto_enabled")) or bool(_main.get("_player_routine_movement_enabled")):
		_fail("player behavior and movement should start disabled")
	if not core.has_method("player_behavior_slots") or not core.has_method("player_routine_status"):
		_finish(1, "GDExtension player-slot API is not connected")
		return
	var slots: Array = core.call("player_behavior_slots")
	if slots.size() != 4:
		_fail("default manifest should expose four selectable player slots; got %d" % slots.size())
	var routine_status: Dictionary = core.call("player_routine_status")
	if not str(routine_status.get("selected_slot_id", "")).is_empty():
		_fail("isolated settings should leave the initial player slot unselected")
	var hud := _main.get_node("HUD") as CanvasLayer
	var routine_indicator := hud.get_node_or_null("Layout/PlayerRoutineIndicator") as Label
	var menu := hud.get_node("Layout/PauseMenu") as Control
	var routine_page := menu.find_child("Routines", true, false) as Control
	if routine_page == null or routine_indicator == null:
		_finish(1, "pause routine page or normal-HUD indicator is missing")
		return
	if routine_indicator.text != "行動ルーチン OFF":
		_fail("normal HUD should initially show that player routines are off")

	_main.set_process(false)
	_main.set_physics_process(false)

	_main.call("_pause_game")
	hud.call("_on_pause_menu_action", "routines")
	if not paused or not bool(menu.call("is_routines_open")):
		_fail("routine controls should open within the paused management hierarchy")
	var pause_ticks_before := int(core.call("current_tick"))
	for viewport_size in VIEWPORT_SIZES:
		(root as Window).size = viewport_size
		await process_frame
		await physics_frame
		if (root as Window).size != viewport_size:
			_fail("headless viewport size did not change to %s" % str(viewport_size))
		if not _control_rect_is_inside(routine_page, viewport_size):
			_fail("routine page exceeds viewport %s" % str(viewport_size))
		if not _control_rect_is_inside(routine_indicator, viewport_size):
			_fail("normal-HUD routine indicator exceeds viewport %s" % str(viewport_size))
		print("PHASE8NE_LAYOUT viewport=%dx%d routine_rect=%s indicator_rect=%s" % [
			viewport_size.x, viewport_size.y,
			str(routine_page.get_global_rect()), str(routine_indicator.get_global_rect()),
		])
	if int(core.call("current_tick")) != pause_ticks_before:
		_fail("gameplay ticks advanced while the pause routine page was open")
	(root as Window).size = Vector2i(1280, 720)
	await process_frame
	if not _select_slot(menu, "attack-support"):
		_fail("attack-support slot was not selectable through the pause UI")
	var selected_after_click: Dictionary = core.call("player_routine_status")
	if str(selected_after_click.get("selected_slot_id", "")) != "attack-support":
		_fail("pause slot selection did not reach the core routine manager")
	var auto_toggle := menu.find_child("PlayerBehaviorEnabled", true, false) as CheckButton
	var movement_toggle := menu.find_child("PlayerAutoMovementEnabled", true, false) as CheckButton
	var stop_button := menu.find_child("RoutineStopButton", true, false) as Button
	if auto_toggle == null or movement_toggle == null or stop_button == null:
		_finish(1, "routine enable/movement/stop controls are missing")
		return
	auto_toggle.toggled.emit(true)
	if not bool(_main.get("_player_routine_auto_enabled")) or bool(_main.get("_player_routine_movement_enabled")):
		_fail("behavior enable should be independent from the initially-off movement option")
	var settings_store := preload("res://scripts/game_settings.gd").new()
	var saved_settings: Dictionary = settings_store.load_settings()
	if str(saved_settings.get("player_behavior_slot_id", "")) != "attack-support":
		_fail("only the selected player slot should persist in the isolated settings file")
	stop_button.pressed.emit()
	if bool(_main.get("_player_routine_auto_enabled")) or bool(_main.get("_player_routine_movement_enabled")):
		_fail("the pause routine stop control should disable both behavior and movement")
	auto_toggle.toggled.emit(true)
	if not bool(_main.get("_player_routine_auto_enabled")):
		_fail("routine could not be re-enabled from its pause controls")
	_main.call("_unhandled_input", _escape_event())
	if not paused or bool(menu.call("is_routines_open")) or not bool(menu.call("is_pause_active")):
		_fail("Escape in the routine subpage should return to the pause menu")
	_main.call("_unhandled_input", _escape_event())
	if paused:
		_fail("Escape at the pause root should resume the field")
	_main.set_process(false)
	_main.set_physics_process(false)
	# Use the real forest guardian as the ordinary combat target; no practice fixture or state setter.
	if not _position_party_for_combat(_main, guardian_id):
		_finish(1, "could not synchronize ordinary actor positions for guardian combat")
		return
	_main.call("_select_entity", guardian_id)
	_main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		_finish(1, "ordinary field combat session did not start: %s" % str(core.call("last_error")))
		return

	# A rejected manual request at a routine cadence still takes precedence over the Lua attack.
	while (int(core.call("current_tick")) + 1) % ROUTINE_TICK_PERIOD != 0:
		if int(_main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "ordinary core tick failed before manual-priority check")
			return
	if not bool(core.call("queue_skill", player_id, guardian_id, "basic_heal")):
		_fail("manual CombatRequest fixture was not queued")
	var manual_priority_tick := int(_main.call("_advance_core_combat_tick"))
	if manual_priority_tick < 0:
		_finish(1, "ordinary core tick failed while testing manual request priority")
		return
	if not _has_rejection(core, player_id, "basic_heal"):
		_fail("invalid manual request should reach normal core rejection while automatic action is suppressed")
	if _has_player_cast_event(core, player_id, "magic_bolt", ["cast_started", "cast_completed"]):
		_fail("player slot emitted an automatic request in the same tick as a queued manual request")

	# A legitimate manual friendly cast uses the normal game-demo request path and is not replaced.
	_main.call("_select_entity", player_id)
	_main.call("_submit_skill", "basic_heal")
	var manual_cast_started := false
	for _tick in range(8):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			break
		if _has_player_cast_event(core, player_id, "basic_heal", ["cast_started"]):
			manual_cast_started = true
			break
	if not manual_cast_started:
		_fail("normal HUD skill request did not start the manual basic_heal cast")
	else:
		_main.call("_select_entity", guardian_id)
		var cast_before: Dictionary = core.call("combat_status", player_id).get("cast", {})
		for _tick in range(2):
			_main.call("_advance_core_combat_tick")
		var cast_after: Dictionary = core.call("combat_status", player_id).get("cast", {})
		if not cast_after.is_empty() and str(cast_after.get("skill_id", "")) != "basic_heal":
			_fail("player routine replaced the active manual cast")
		if not cast_before.is_empty() and _has_player_rejection(core, player_id, "magic_bolt"):
			_fail("player routine attempted its attack while a manual cast was active")
		if not cast_after.is_empty():
			_main.call("_unhandled_input", _key_event(KEY_X))
			_main.call("_advance_core_combat_tick")
			if not core.call("combat_status", player_id).get("cast", {}).is_empty():
				_fail("X did not cancel the active manual cast through the normal request path")

	# Wait for the actual Lua slot to submit a learned magic_bolt into the normal combat path.
	_main.call("_select_entity", guardian_id)
	var auto_attack_started := false
	for _tick in range(48):
		if int(_main.call("_advance_core_combat_tick")) < 0:
			break
		if _has_player_cast_event(core, player_id, "magic_bolt", ["cast_started", "cast_completed"]):
			auto_attack_started = true
			break
	if not auto_attack_started:
		_fail("attack-support Lua slot did not produce an ordinary magic_bolt cast event")
	else:
		var automatic_cast: Dictionary = core.call("combat_status", player_id).get("cast", {})
		if str(automatic_cast.get("skill_id", "")) == "magic_bolt":
			_main.call("_unhandled_input", _key_event(KEY_X))
			_main.call("_advance_core_combat_tick")
			if not _has_player_cast_event(core, player_id, "magic_bolt", ["cast_cancelled"]):
				_fail("X did not cancel the Lua-started cast through the existing cancel API")

	# Switch to heal-first and let the live boss attack a real party target through core validation.
	_main.call("_pause_game")
	hud.call("_on_pause_menu_action", "routines")
	if not _select_slot(menu, "heal-first"):
		_fail("heal-first slot could not be selected while paused")
	_main.call("_unhandled_input", _escape_event())
	_main.call("_unhandled_input", _escape_event())
	var health_wounded := false
	var heal_cast_seen := false
	var heal_target_id := -1
	for strike in range(8):
		if bool(_main.get("knocked_out_roles").get(tank_id, false)):
			_fail("test tank was KO before the healing slot could act")
			break
		if not bool(core.call("queue_skill", guardian_id, tank_id, "guardian_strike")):
			_fail("guardian strike request could not be queued")
		for _tick in range(22):
			var wounded_before_tick: Array[int] = _party_health_needing_heal(core, _main)
			if int(_main.call("_advance_core_combat_tick")) < 0:
				break
			var wounded_after_tick: Array[int] = _party_health_needing_heal(core, _main)
			if not wounded_before_tick.is_empty() or not wounded_after_tick.is_empty():
				health_wounded = true
			if _has_player_cast_event(core, player_id, "basic_heal", ["cast_started"]):
				heal_cast_seen = true
				for event_value in core.call("diagnostic_combat_events"):
					if event_value is Dictionary and int(event_value.get("actor", -1)) == player_id and str(event_value.get("skill_id", "")) == "basic_heal":
						heal_target_id = int(event_value.get("target", -1))
						break
				if not wounded_before_tick.has(heal_target_id) and not wounded_after_tick.has(heal_target_id):
					_fail("Lua basic_heal target was not wounded in the player's public perception projection")
		if heal_cast_seen:
			break
	if not health_wounded:
		_fail("ordinary guardian combat did not expose a wounded party member through the player's existing HP projection")
	if not heal_cast_seen:
		_fail("heal-first Lua slot did not cast basic_heal after ordinary combat damage")
	elif heal_target_id != tank_id and heal_target_id != player_id:
		_fail("Lua healer selected a target outside the player's party projection: %d" % heal_target_id)
	var player_tiers: Dictionary = core.call("perception_tiers")
	if str(player_tiers.get("hp", "")) not in ["untrained", "life_sense"]:
		_fail("normal heal acceptance should retain a low HP sense tier, got %s" % str(player_tiers.get("hp", "")))

	# The opt-in movement slot may follow only the selected live session target via NavigationAgent.
	_main.call("_pause_game")
	hud.call("_on_pause_menu_action", "routines")
	if not _select_slot(menu, "attack-support"):
		_fail("attack-support slot could not be restored for movement acceptance")
	if not _set_movement_enabled(menu, true):
		_fail("movement option could not be enabled independently in the pause routine page")
	_main.call("_unhandled_input", _escape_event())
	_main.call("_unhandled_input", _escape_event())
	if not await _find_clear_far_player_position(_main, guardian_id):
		_fail("could not find a clear, in-field long-range position for Nav follow acceptance")
	else:
		_main.set_process(false)
		_main.set_physics_process(false)
		for _tick in range(ROUTINE_TICK_PERIOD + 14):
			_main.call("_advance_core_combat_tick")
		var follow_status: Dictionary = core.call("player_routine_status")
		if int(follow_status.get("movement_target_id", -1)) != guardian_id:
			_fail("Lua movement request did not resolve to the active selected session target")
		var position_before := player.global_position
		var distance_before := player.global_position.distance_to((_main.get("actor_nodes_by_id") as Dictionary)[guardian_id].global_position)
		if pause_coordinator != null:
			pause_coordinator.set_process(true)
			pause_coordinator.set_physics_process(true)
		for _frame in range(90):
			await physics_frame
		var distance_after := player.global_position.distance_to((_main.get("actor_nodes_by_id") as Dictionary)[guardian_id].global_position)
		if player.global_position.distance_to(position_before) < 0.2 or distance_after >= distance_before - 0.5:
			_fail("enabled routine did not move the player closer through the existing NavigationAgent")
		print("PHASE8NE_MOVEMENT target_id=%d start_distance=%.2f end_distance=%.2f navigation_agent=true" % [guardian_id, distance_before, distance_after])
		if pause_coordinator != null:
			pause_coordinator.set_process(false)
			pause_coordinator.set_physics_process(false)
		_main.set_process(false)
		_main.set_physics_process(false)

	# Simulated InputMap movement is exercised; OS keyboard acceptance remains separate.
	if not InputMap.has_action("move_forward"):
		_fail("existing move_forward action is missing")
	else:
		Input.action_press("move_forward")
		await physics_frame
		_main.call("_move_player", 1.0 / 60.0)
		Input.action_release("move_forward")
		if not bool(_main.get("_player_manual_movement_active")) or int(_main.get("_player_routine_manual_suppression_ticks")) != 10:
			_fail("manual movement did not clear the routine route and start the existing 10-tick suppression")
		var manual_status: Dictionary = core.call("player_routine_status")
		if int(manual_status.get("movement_target_id", -1)) >= 0:
			_fail("manual WASD input left the routine movement target active")
		_main.call("_move_player", 1.0 / 60.0)
		if bool(_main.get("_player_manual_movement_active")):
			_fail("manual InputMap movement state did not clear after key release")

	# A script execution error on an isolated copied source must stop auto mode, not manual play.
	var routines_root := OS.get_environment("HEALER_DUTY_ROUTINES_DIR")
	var heal_source_path := routines_root.path_join("player/behavior/slot_01.lua")
	var original_heal_source := FileAccess.get_file_as_string(heal_source_path)
	if original_heal_source.is_empty():
		_fail("isolated copy of the heal-first source is missing")
	else:
		var bad_source := FileAccess.open(heal_source_path, FileAccess.WRITE)
		if bad_source == null:
			_fail("could not write the isolated runtime-error fixture")
		else:
			bad_source.store_string("return { decide = function(ctx, state) error('8N-E isolated runtime failure') end }\n")
			bad_source.close()
			if not bool(core.call("reload_monster_routines")):
				_fail("a syntactically valid player error fixture did not reload")
			else:
				_main.call("_pause_game")
				hud.call("_on_pause_menu_action", "routines")
				if not _select_slot(menu, "heal-first"):
					_fail("error fixture could not select heal-first")
				if bool(_main.get("_player_routine_auto_enabled")):
					auto_toggle.toggled.emit(true)
				_main.call("_unhandled_input", _escape_event())
				_main.call("_unhandled_input", _escape_event())
				_main.set_process(false)
				_main.set_physics_process(false)
				var runtime_error_seen := false
				for _tick in range(ROUTINE_TICK_PERIOD + 1):
					_main.call("_advance_core_combat_tick")
					var status: Dictionary = core.call("player_routine_status")
					if not str(status.get("error", "")).is_empty():
						runtime_error_seen = true
						break
				if not runtime_error_seen or bool(_main.get("_player_routine_auto_enabled")):
					_fail("Lua runtime exception did not turn player auto mode off")
				var restore_source := FileAccess.open(heal_source_path, FileAccess.WRITE)
				if restore_source != null:
					restore_source.store_string(original_heal_source)
					restore_source.close()
				else:
					_fail("could not restore the isolated heal source")
				if not bool(core.call("reload_monster_routines")):
					_fail("restored isolated routines did not validate")

	if bool(core.call("combat_session_summary").get("active", false)):
		_main.call("_retreat_combat_session")
		_main.call("_advance_core_combat_tick")
	if not bool(core.call("save_allowed")):
		_fail("ordinary field did not return to the existing save-allowed boundary")
	else:
		_main.call("_save_game")
		var isolated_save_path := ProjectSettings.globalize_path(str(_main.get("_save_slot_path")))
		if not FileAccess.file_exists(isolated_save_path):
			_fail("main-scene save used by load acceptance was not written to isolated user data")
		else:
			# Profile a fresh ordinary field encounter after functional checks. The next load
			# restores the saved snapshot, so this benchmark cannot consume their test state.
			var perf_target_id := _find_actor_id(core, _main, "forest_guardian")
			if perf_target_id < 0:
				perf_target_id = _find_actor_id(core, _main, "forest_wolf")
			if perf_target_id < 0 or bool((_main.get("knocked_out_roles") as Dictionary).get(player_id, false)):
				_fail("ordinary field target/player was unavailable for the isolated active-combat performance sample")
			elif not _position_party_for_combat(_main, perf_target_id):
				_fail("ordinary field actors could not be positioned for the isolated performance sample")
			else:
				_main.call("_select_entity", perf_target_id)
				_main.call("_start_combat_session")
				if not bool(core.call("combat_session_summary").get("active", false)):
					_fail("ordinary performance encounter could not start: %s" % str(core.call("last_error")))
				else:
					_main.call("_pause_game")
					hud.call("_on_pause_menu_action", "routines")
					if not _select_slot(menu, "attack-support"):
						_fail("attack-support slot could not be selected for isolated performance sampling")
					if bool(_main.get("_player_routine_auto_enabled")):
						auto_toggle.toggled.emit(false)
					_main.call("_unhandled_input", _escape_event())
					_main.call("_unhandled_input", _escape_event())
					var baseline_runs: Array[Dictionary] = []
					for run_index in range(3):
						baseline_runs.append(_measure_tick_run(_main, core, "builtin-off-%d" % (run_index + 1), player_id))
					_main.call("_pause_game")
					hud.call("_on_pause_menu_action", "routines")
					auto_toggle.toggled.emit(true)
					_main.call("_unhandled_input", _escape_event())
					_main.call("_unhandled_input", _escape_event())
					var enabled_runs: Array[Dictionary] = []
					for run_index in range(3):
						enabled_runs.append(_measure_tick_run(_main, core, "lua-player-%d" % (run_index + 1), player_id))
					var candidate_total := 0.0
					var skill_event_total := 0
					for run in baseline_runs:
						candidate_total += float(run.get("candidate_average", 0.0))
					for run in enabled_runs:
						candidate_total += float(run.get("candidate_average", 0.0))
						skill_event_total += int(run.get("player_skill_events", 0))
					if candidate_total <= 0.0:
						_fail("isolated ordinary combat performance samples did not include spatial candidate queries")
					if skill_event_total <= 0:
						_fail("enabled ordinary combat performance samples did not exercise player skill events")
					_print_perf_runs(baseline_runs, enabled_runs)
					if bool(core.call("combat_session_summary").get("active", false)):
						_main.call("_retreat_combat_session")
						_main.call("_advance_core_combat_tick")
					if not bool(core.call("save_allowed")):
						_fail("isolated performance encounter did not return to save-allowed state")
			_main.call("_pause_game")
			hud.call("_on_pause_menu_action", "routines")
			if not bool(_main.get("_player_routine_auto_enabled")):
				auto_toggle.toggled.emit(true)
			_main.call("_load_from_slot", false)
			if bool(_main.get("_player_routine_auto_enabled")) or not bool(_main.get("_load_sync_pending")):
				_fail("load commit should turn routine auto off and enter the existing staged Nav synchronization")
			for _frame in range(360):
				await physics_frame
				if bool(_main.get("_load_sync_pending")):
					_main.call("_physics_process", 1.0 / 60.0)
				else:
					break
			if bool(_main.get("_load_sync_pending")) or not str(_main.get("_load_sync_error")).is_empty():
				_fail("isolated normal load did not finish its existing Nav synchronization")
			if bool(_main.get("_player_routine_auto_enabled")):
				_fail("player routine was enabled after load")
			_main.call("_start_new_game")
			if bool(_main.get("_player_routine_auto_enabled")) or not bool(_main.get("_load_sync_pending")):
				_fail("staged new-game commit should also turn player routine auto off")
			for _frame in range(360):
				await physics_frame
				if bool(_main.get("_load_sync_pending")):
					_main.call("_physics_process", 1.0 / 60.0)
				else:
					break
			if bool(_main.get("_load_sync_pending")) or bool(_main.get("_player_routine_auto_enabled")):
				_fail("new-game spatial synchronization did not finish with player auto off")
		if paused:
			_main.call("_unhandled_input", _escape_event())

	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	print("PHASE8NE_VERIFY_OK ordinary_field=true practice=false lua_attack=true lua_heal=true manual_priority=true cast_cancel_x=true routine_auto_error_off=true movement_nav=true load_new_game_auto_off=true viewport_sizes=3 gui=NOT_RUN os_keyboard=NOT_RUN os_mouse=NOT_RUN renderer_fps=NOT_RUN")
	_finish(0, "")


func _measure_tick_run(main: Node, core: Object, label: String, player_id: int) -> Dictionary:
	var samples: Array[int] = []
	var candidate_total := 0
	var initial_calls := int(core.call("monster_routine_status").get("calls", 0))
	var player_skill_events := 0
	var last_event_count := (core.call("diagnostic_combat_events") as Array).size()
	for _tick in range(PERF_TICKS_PER_RUN):
		candidate_total += (core.call("npc_spatial_queries") as Array).size()
		var started := Time.get_ticks_usec()
		var result := int(main.call("_advance_core_combat_tick"))
		samples.append(Time.get_ticks_usec() - started)
		if result < 0:
			_fail("headless performance sample %s encountered a failed core tick" % label)
		var events: Array = core.call("diagnostic_combat_events")
		for event_index in range(mini(last_event_count, events.size()), events.size()):
			var event_value: Variant = events[event_index]
			if event_value is Dictionary and int(event_value.get("actor", -1)) == player_id and str(event_value.get("kind", "")) in ["cast_started", "cast_completed"]:
				player_skill_events += 1
		last_event_count = events.size()
	var calls := int(core.call("monster_routine_status").get("calls", 0)) - initial_calls
	var summary := {
		"samples": samples,
		"calls": calls,
		"player_skill_events": player_skill_events,
		"candidate_average": float(candidate_total) / float(PERF_TICKS_PER_RUN),
	}
	return summary


func _print_perf_runs(baseline: Array[Dictionary], enabled: Array[Dictionary]) -> void:
	for index in range(3):
		for group in [["builtin-off", baseline[index]], ["lua-player", enabled[index]]]:
			var label: String = group[0]
			var run: Dictionary = group[1]
			var samples: Array[int] = run["samples"]
			print("PHASE8NE_PERF run=%d mode=%s scope=ordinary_guardian_active_combat_headless samples=%d p50_us=%d p95_us=%d p99_us=%d max_us=%d manager_calls=%d player_skill_events=%d spatial_query_pairs_avg=%.1f renderer_fps=NOT_RUN" % [
				index + 1, label, samples.size(), _percentile(samples, 0.50), _percentile(samples, 0.95), _percentile(samples, 0.99), samples.max(), int(run["calls"]), int(run["player_skill_events"]), float(run["candidate_average"]),
			])


func _percentile(samples: Array[int], percentile: float) -> int:
	if samples.is_empty():
		return 0
	var ordered := samples.duplicate()
	ordered.sort()
	var index := clampi(int(ceil(float(ordered.size()) * percentile)) - 1, 0, ordered.size() - 1)
	return ordered[index]


func _ordinary_monster_count(core: Object, main: Node) -> int:
	var count := 0
	var nodes: Dictionary = main.get("actor_nodes_by_id")
	for projection_value in core.call("field_actor_projections"):
		if not projection_value is Dictionary or str(projection_value.get("kind", "")) != "monster":
			continue
		if str(projection_value.get("definition_id", "")) == "forest_guardian":
			continue
		if nodes.has(int(projection_value.get("id", -1))):
			count += 1
	return count


func _find_actor_id(core: Object, main: Node, definition_id: String) -> int:
	var nodes: Dictionary = main.get("actor_nodes_by_id")
	for projection_value in core.call("field_actor_projections"):
		if projection_value is Dictionary and str(projection_value.get("definition_id", "")) == definition_id:
			var actor_id := int(projection_value.get("id", -1))
			if nodes.has(actor_id):
				return actor_id
	return -1


func _position_party_for_combat(main: Node, target_id: int) -> bool:
	var bodies: Dictionary = main.get("actor_nodes_by_id")
	var target := bodies.get(target_id) as CharacterBody3D
	if target == null:
		return false
	var center := target.global_position
	var party: Dictionary = main.get("party_nodes")
	party["player"].global_position = center + Vector3(0.0, 0.0, 3.0)
	party["tank"].global_position = center + Vector3(0.0, 0.0, 1.15)
	party["melee_dps"].global_position = center + Vector3(-1.35, 0.0, -0.2)
	party["magic_dps"].global_position = center + Vector3(1.45, 0.0, -0.2)
	return bool(main.call("_commit_demo_positions"))


func _select_slot(menu: Control, slot_id: String) -> bool:
	var option := menu.find_child("PlayerBehaviorSlot", true, false) as OptionButton
	if option == null:
		return false
	for index in range(option.item_count):
		if str(option.get_item_metadata(index)) == slot_id:
			option.item_selected.emit(index)
			return true
	return false


func _set_movement_enabled(menu: Control, enabled: bool) -> bool:
	var toggle := menu.find_child("PlayerAutoMovementEnabled", true, false) as CheckButton
	if toggle == null or toggle.disabled:
		return false
	toggle.toggled.emit(enabled)
	return bool(_main.get("_player_routine_movement_enabled")) == enabled


func _control_rect_is_inside(control: Control, size: Vector2i) -> bool:
	if control == null or not control.is_visible_in_tree():
		return false
	var rect := control.get_global_rect()
	return rect.size.x > 0.0 and rect.size.y > 0.0 and rect.position.x >= -1.0 and rect.position.y >= -1.0 and rect.end.x <= float(size.x) + 1.0 and rect.end.y <= float(size.y) + 1.0


func _has_rejection(core: Object, actor_id: int, skill_id: String) -> bool:
	for rejection_value in core.call("diagnostic_combat_rejections"):
		if rejection_value is Dictionary and int(rejection_value.get("actor", -1)) == actor_id and str(rejection_value.get("skill_id", "")) == skill_id:
			return true
	return false


func _has_player_rejection(core: Object, actor_id: int, skill_id: String) -> bool:
	return _has_rejection(core, actor_id, skill_id)


func _has_player_cast_event(core: Object, actor_id: int, skill_id: String, kinds: Array[String]) -> bool:
	for event_value in core.call("diagnostic_combat_events"):
		if event_value is Dictionary and int(event_value.get("actor", -1)) == actor_id and str(event_value.get("skill_id", "")) == skill_id and str(event_value.get("kind", "")) in kinds:
			return true
	return false


func _public_health_needs_heal(core: Object, target_id: int) -> bool:
	for entity_value in core.call("perception_view").get("entities", []):
		if not entity_value is Dictionary or int(entity_value.get("id", -1)) != target_id:
			continue
		var mode := str(entity_value.get("health_mode", ""))
		if mode == "qualitative":
			return str(entity_value.get("condition", "")) in ["wounded", "critical"]
		if mode == "percentage":
			return int(entity_value.get("rounded_percent", 100)) < 85
		if mode == "exact":
			var maximum := int(entity_value.get("maximum_hp", 0))
			return maximum > 0 and float(entity_value.get("current_hp", maximum)) / float(maximum) < 0.85
	return false


func _party_health_needing_heal(core: Object, main: Node) -> Array[int]:
	var result: Array[int] = []
	var role_ids: Dictionary = main.get("entity_ids_by_role")
	for role in ["player", "tank", "melee_dps", "magic_dps"]:
		var target_id := int(role_ids.get(role, -1))
		if target_id >= 0 and _public_health_needs_heal(core, target_id):
			result.append(target_id)
	return result


func _clear_line_to_target(main: Node, source_id: int, target_id: int) -> bool:
	var los: PackedInt64Array = main.call("_collect_combat_los", [])
	for index in range(0, los.size(), 3):
		if int(los[index]) == source_id and int(los[index + 1]) == target_id:
			return int(los[index + 2]) == 0
	return false


func _find_clear_far_player_position(main: Node, target_id: int) -> bool:
	var bodies: Dictionary = main.get("actor_nodes_by_id")
	var player := (main.get("party_nodes") as Dictionary).get("player") as CharacterBody3D
	var target := bodies.get(target_id) as CharacterBody3D
	if player == null or target == null:
		return false
	var center := target.global_position
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	for radius in [13.0, 15.0, 17.0]:
		for step in range(8):
			var angle := float(step) * TAU / 8.0
			var candidate := center + Vector3(cos(angle) * radius, 0.0, sin(angle) * radius)
			if absf(candidate.x) > 29.0 or absf(candidate.z) > 29.0:
				continue
			player.global_position = candidate
			if not bool(main.call("_commit_demo_positions")):
				continue
			await physics_frame
			if _clear_line_to_target(main, player_id, target_id):
				return true
	return false


func _key_event(key: Key) -> InputEventKey:
	var event := InputEventKey.new()
	event.keycode = key
	event.pressed = true
	return event


func _escape_event() -> InputEventKey:
	return _key_event(KEY_ESCAPE)


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8NE_FAIL: " + message)


func _finish(code: int, summary: String) -> void:
	if _finished:
		return
	_finished = true
	if not summary.is_empty():
		print("PHASE8NE_VERIFY_RESULT %s %s" % ["FAIL" if code != 0 else "PASS", summary])
	else:
		print("PHASE8NE_VERIFY_RESULT %s" % ["FAIL" if code != 0 else "PASS"])
	if _main != null and is_instance_valid(_main):
		_main.queue_free()
		_main = null
		await process_frame
	quit(code)
