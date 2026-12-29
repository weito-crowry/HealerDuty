extends SceneTree

const WATCHDOG_FRAMES := 7200
const NAV_WAIT_FRAMES := 360
const MAX_REWARD_ENCOUNTERS := 8
const VIEWPORT_SIZES := [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]

var _finished := false
var _failures: Array[String] = []
var _main: Node
var _core: Object
var _hud: CanvasLayer
var _loop_runner: Node
var _monster_home_positions: Dictionary = {}
var _initial_party_positions: Dictionary = {}


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(WATCHDOG_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-G main-scene verification exceeded its frame limit")


func _run() -> void:
	print("PHASE8NG_VERIFY_BEGIN")
	(root as Window).size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "ordinary main scene could not be loaded")
		return
	_main = packed_scene.instantiate()
	root.add_child(_main)
	_core = _main.get("core")
	_hud = _main.get_node_or_null("HUD") as CanvasLayer
	_loop_runner = _main.get_node_or_null("PauseCoordinator") as Node
	if _core == null or _hud == null or _loop_runner == null:
		_finish(1, "core, HUD or coordinated loop is missing")
		return
	if not bool(_main.get("field_mode")) or bool(_main.get("training_fixture_mode")) or bool(_core.call("is_practice_fixture_mode")):
		_finish(1, "verification requires the ordinary non-practice field")
		return
	var navigation_region := _main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		_finish(1, "ordinary field NavigationRegion is missing")
		return
	var nav_ready := false
	for _frame in range(NAV_WAIT_FRAMES):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			nav_ready = true
			break
	if not nav_ready:
		_finish(1, "ordinary field NavigationServer map did not become ready")
		return
	var monsters_ready := false
	for _frame in range(NAV_WAIT_FRAMES):
		await physics_frame
		if _live_monster_count() >= 8:
			monsters_ready = true
			break
	if not monsters_ready:
		_finish(1, "ordinary field did not finish spawning its default monsters")
		return
	for projection in _core.call("field_actor_projections"):
		if projection is Dictionary and str(projection.get("kind", "")) == "monster":
			_monster_home_positions[int(projection.get("id", -1))] = projection.get("position", Vector3.ZERO)
	for role in (_main.get("party_nodes") as Dictionary):
		var party_body := (_main.get("party_nodes") as Dictionary).get(role) as CharacterBody3D
		if party_body != null:
			_initial_party_positions[str(role)] = party_body.global_position

	_loop_runner.set_process(false)
	_loop_runner.set_physics_process(false)
	_main.set_process(false)
	_main.set_physics_process(false)
	if not _core.has_method("player_growth_slots") or not _core.has_method("player_growth_status") or not _core.has_method("process_growth_routines"):
		_finish(1, "GDExtension growth-routine API is not connected")
		return
	var growth_slots: Array = _core.call("player_growth_slots")
	if growth_slots.size() != 4:
		_fail("manifest should expose four selectable player growth slots; got %d" % growth_slots.size())
	var growth_status: Dictionary = _core.call("player_growth_status")
	if not str(growth_status.get("selected_slot_id", "")).is_empty() or bool(growth_status.get("stats_enabled", true)) or bool(growth_status.get("skills_enabled", true)):
		_fail("player growth selection and both automation domains should start OFF")
	var hud_routine_indicator := _hud.get_node_or_null("Layout/PlayerRoutineIndicator") as Label
	var pause_menu := _hud.get_node("Layout/PauseMenu") as Control
	var routine_page := pause_menu.find_child("Routines", true, false) as Control
	var growth_slot_option := pause_menu.find_child("PlayerGrowthSlot", true, false) as OptionButton
	var stats_toggle := pause_menu.find_child("PlayerGrowthStatsEnabled", true, false) as CheckButton
	var skills_toggle := pause_menu.find_child("PlayerGrowthSkillsEnabled", true, false) as CheckButton
	var growth_status_label := pause_menu.find_child("PlayerGrowthStatus", true, false) as Label
	var growth_stop_button := pause_menu.find_child("GrowthRoutineStopButton", true, false) as Button
	var routine_scroll := routine_page as ScrollContainer
	if routine_page == null or growth_slot_option == null or stats_toggle == null or skills_toggle == null or growth_status_label == null or growth_stop_button == null or hud_routine_indicator == null:
		_finish(1, "pause routine page is missing a growth slot, independent toggles, status or stop control")
		return
	if routine_scroll == null:
		_finish(1, "routine page must keep its existing vertical scroll container")
		return
	_main.call("_pause_game")
	_hud.call("_on_pause_menu_action", "routines")
	if not paused or not bool(pause_menu.call("is_routines_open")):
		_fail("growth configuration must open inside the paused routine page")
	var pause_tick := int(_core.call("current_tick"))
	for viewport_size in VIEWPORT_SIZES:
		(root as Window).size = viewport_size
		await process_frame
		await physics_frame
		if not _control_rect_is_inside(routine_page, viewport_size):
			_fail("routine page exceeds viewport %s: %s" % [str(viewport_size), str(routine_page.get_global_rect())])
		routine_scroll.scroll_vertical = int(routine_scroll.get_v_scroll_bar().max_value)
		await process_frame
		await process_frame
		if not _control_rect_is_inside(growth_slot_option, viewport_size) or not _control_rect_is_inside(stats_toggle, viewport_size) or not _control_rect_is_inside(skills_toggle, viewport_size) or not _control_rect_is_inside(growth_status_label, viewport_size) or not _control_rect_is_inside(growth_stop_button, viewport_size):
			_fail("growth controls are not reachable inside the scrollable viewport %s" % str(viewport_size))
		print("PHASE8NG_LAYOUT viewport=%dx%d routine=%s growth_slot=%s status=%s" % [viewport_size.x, viewport_size.y, str(routine_page.get_global_rect()), str(growth_slot_option.get_global_rect()), str(growth_status_label.get_global_rect())])
		routine_scroll.scroll_vertical = 0
		await process_frame
	if int(_core.call("current_tick")) != pause_tick:
		_fail("opening the growth controls advanced the paused world")
	(root as Window).size = Vector2i(1280, 720)
	await process_frame
	if not _select_slot(pause_menu.find_child("PlayerBehaviorSlot", true, false) as OptionButton, "attack-support"):
		_fail("existing behavior slot could not be selected alongside growth slots")
	if not _select_slot(growth_slot_option, "balanced"):
		_fail("balanced player growth slot was not selectable")
	growth_status = _core.call("player_growth_status")
	if str(growth_status.get("selected_slot_id", "")) != "balanced":
		_fail("growth slot selection did not reach the core")
	var behavior_status: Dictionary = _core.call("player_routine_status")
	if str(behavior_status.get("selected_slot_id", "")) != "attack-support":
		_fail("selecting a growth slot changed the independent behavior slot")
	var settings_store := preload("res://scripts/game_settings.gd").new()
	var saved_settings: Dictionary = settings_store.load_settings()
	if str(saved_settings.get("player_behavior_slot_id", "")) != "attack-support" or str(saved_settings.get("player_growth_slot_id", "")) != "balanced" or saved_settings.has("player_growth_stats_enabled") or saved_settings.has("player_growth_skills_enabled"):
		_fail("settings should persist only independent behavior/growth slot ids, never automation toggles")
	stats_toggle.set_pressed_no_signal(true)
	stats_toggle.toggled.emit(true)
	growth_status = _core.call("player_growth_status")
	if not bool(growth_status.get("stats_enabled", false)) or bool(growth_status.get("skills_enabled", true)):
		_fail("stat automation toggle should be independent from skill automation")
	skills_toggle.set_pressed_no_signal(true)
	skills_toggle.toggled.emit(true)
	growth_status = _core.call("player_growth_status")
	if not bool(growth_status.get("stats_enabled", false)) or not bool(growth_status.get("skills_enabled", false)):
		_fail("enabling skill automation should preserve the independent stat choice")
	var stop_tick := int(_core.call("current_tick"))
	growth_stop_button.pressed.emit()
	growth_status = _core.call("player_growth_status")
	if bool(growth_status.get("stats_enabled", true)) or bool(growth_status.get("skills_enabled", true)) or int(_core.call("current_tick")) != stop_tick:
		_fail("growth stop should disable both domains without advancing the paused field")
	_main.call("_unhandled_input", _escape_event())
	_main.call("_unhandled_input", _escape_event())
	if paused:
		_fail("Escape should return from routines and resume the ordinary field")

	# Keep player automation OFF while earning real progression from ordinary field victories.
	var initial_player_progression: Dictionary = _core.call("player_progression")
	var initial_skill_tree: Dictionary = _core.call("player_skill_tree")
	var initial_vitality := int((initial_player_progression.get("base_stats", {}) as Dictionary).get("vit", 0))
	var initial_learned := _learned_node_ids(initial_skill_tree)
	var encounter_count := 0
	var npc_growth_seen := false
	while encounter_count < MAX_REWARD_ENCOUNTERS:
		var player_progression: Dictionary = _core.call("player_progression")
		if int(player_progression.get("unspent_stat_points", 0)) >= 2 and int(player_progression.get("unspent_skill_points", 0)) >= 2:
			break
		if not _win_one_ordinary_encounter():
			_finish(1, "ordinary field CombatRequest did not produce a normal victory after %d attempts" % encounter_count)
			return
		encounter_count += 1
		npc_growth_seen = npc_growth_seen or _has_npc_growth_message()
		print("PHASE8NG_REWARD encounter=%d report=%s player_progression=%s npc_growth_message=%s" % [encounter_count, str(_core.call("combat_report").get("outcome", "")), str(_core.call("player_progression")), str(npc_growth_seen)])
	var rewarded_player: Dictionary = _core.call("player_progression")
	if int(rewarded_player.get("unspent_stat_points", 0)) < 2 or int(rewarded_player.get("unspent_skill_points", 0)) < 2:
		_fail("ordinary victories did not provide enough normal points for independent manual and automatic checks: %s" % str(rewarded_player))
	if not npc_growth_seen:
		_fail("no ordinary victory was followed by a visible NPC stat auto-allocation message")
	if not initial_learned.is_empty() and _learned_node_ids(_core.call("player_skill_tree")) == initial_learned and int(rewarded_player.get("unspent_skill_points", 0)) <= 0:
		_fail("normal reward progression did not expose a learnable player-tree point")
	if not _player_alive():
		print("PHASE8NG_RECOVERY before available=%s reason=%s save_reason=%s" % [str(_core.call("camp_recovery_available")), str(_core.call("camp_recovery_reason")), str(_core.call("save_blocking_reason"))])
		_main.call("_apply_party_order", "rest")
		for _tick in range(120):
			if bool(_core.call("camp_recovery_available")):
				break
			if bool(_core.call("combat_session_summary").get("active", false)):
				break
			if not str(_core.call("camp_recovery_reason")).contains("cast") and not str(_core.call("camp_recovery_reason")).contains("詠唱"):
				break
			if int(_main.call("_advance_core_combat_tick")) < 0:
				break
		_main.call("_return_party_to_camp")
		print("PHASE8NG_RECOVERY after alive=%s available=%s reason=%s error=%s" % [str(_player_alive()), str(_core.call("camp_recovery_available")), str(_core.call("camp_recovery_reason")), str(_core.call("last_error"))])
		if not _player_alive():
			_finish(1, "normal camp recovery did not restore the KO player before the explicit growth test: %s" % str(_core.call("camp_recovery_reason")))
			return

	# Manual progression is routed through the existing main-scene adapter. With automation ON,
	# the next corresponding scheduler pass must be skipped once; later passes may resume normally.
	_main.call("_pause_game")
	_hud.call("_on_pause_menu_action", "routines")
	if not _select_slot(growth_slot_option, "balanced"):
		_fail("growth slot could not be restored after the reward sequence")
	stats_toggle = pause_menu.find_child("PlayerGrowthStatsEnabled", true, false) as CheckButton
	skills_toggle = pause_menu.find_child("PlayerGrowthSkillsEnabled", true, false) as CheckButton
	stats_toggle.set_pressed_no_signal(true)
	stats_toggle.toggled.emit(true)
	skills_toggle.set_pressed_no_signal(true)
	skills_toggle.toggled.emit(true)
	print("PHASE8NG_AUTOSTATUS before_manual status=%s combat=%s paused=%s alive=%s save_reason=%s calls=%s" % [str(_core.call("player_growth_status")), str(_core.call("combat_session_summary")), str(paused), str(_player_alive()), str(_core.call("save_blocking_reason")), str(_core.call("monster_routine_status").get("calls", -1))])
	var before_manual: Dictionary = _core.call("player_progression")
	var stats_before_manual: Dictionary = before_manual.get("base_stats", {})
	var manual_vitality_before := int(stats_before_manual.get("vit", 0))
	var stat_points_before_manual := int(before_manual.get("unspent_stat_points", 0))
	if stat_points_before_manual < 2:
		_fail("manual-priority check needs a remaining stat point after one legal manual allocation")
		_finish(1, "; ".join(_failures))
		return
	_main.call("_allocate_progression_stat", "vit", 1)
	var after_manual_stat: Dictionary = _core.call("player_progression")
	if int((after_manual_stat.get("base_stats", {}) as Dictionary).get("vit", 0)) != manual_vitality_before + 1 or int(after_manual_stat.get("unspent_stat_points", 0)) != stat_points_before_manual - 2:
		_fail("manual stat allocation did not use the normal core progression request")
	var tree_before_manual: Dictionary = _core.call("player_skill_tree")
	var skill_points_before_manual := int(tree_before_manual.get("skill_points", 0))
	var manual_learned := false
	if skill_points_before_manual > 0 and not _learned_node_ids(tree_before_manual).has("acolyte_al_heal_rank_2"):
		_main.call("_learn_skill_node", "acolyte_al_heal_rank_2")
		var tree_after_manual: Dictionary = _core.call("player_skill_tree")
		manual_learned = _learned_node_ids(tree_after_manual).has("acolyte_al_heal_rank_2")
		if not manual_learned or int(tree_after_manual.get("skill_points", 0)) != skill_points_before_manual - 1:
			_fail("manual skill learning did not use the normal core tree request")
	if not manual_learned:
		_fail("ordinary reward sequence did not produce an eligible AL_HEAL rank 2 for manual-priority verification")
	var paused_tick_after_manual := int(_core.call("current_tick"))
	for _frame in range(8):
		await physics_frame
	if int(_core.call("current_tick")) != paused_tick_after_manual:
		_fail("manual progression in the management page advanced world tick")

	_main.call("_unhandled_input", _escape_event())
	_main.call("_unhandled_input", _escape_event())
	var tick_after_resume := int(_main.call("_advance_core_combat_tick"))
	print("PHASE8NG_AUTOSTATUS first_pass tick=%d status=%s paused=%s alive=%s stat_points=%d skill_points=%d calls=%s" % [tick_after_resume, str(_core.call("player_growth_status")), str(paused), str(_player_alive()), int(_core.call("player_progression").get("unspent_stat_points", -1)), int(_core.call("player_skill_tree").get("skill_points", -1)), str(_core.call("monster_routine_status").get("calls", -1))])
	if tick_after_resume < 0:
		_finish(1, "first post-manual core tick failed")
		return
	var after_suppressed_pass: Dictionary = _core.call("player_progression")
	if int((after_suppressed_pass.get("base_stats", {}) as Dictionary).get("vit", 0)) != manual_vitality_before + 1 or int(after_suppressed_pass.get("unspent_stat_points", 0)) != int(after_manual_stat.get("unspent_stat_points", 0)):
		_fail("the first matching automatic pass should be suppressed after a manual stat allocation")
	var tree_after_suppressed_pass: Dictionary = _core.call("player_skill_tree")
	if _learned_node_ids(tree_after_suppressed_pass).has("barrier"):
		_fail("the first automatic skill pass should be suppressed after manual learning")
	var second_growth_tick := int(_main.call("_advance_core_combat_tick"))
	print("PHASE8NG_AUTOSTATUS second_pass tick=%d status=%s paused=%s alive=%s stat_points=%d skill_points=%d calls=%s" % [second_growth_tick, str(_core.call("player_growth_status")), str(paused), str(_player_alive()), int(_core.call("player_progression").get("unspent_stat_points", -1)), int(_core.call("player_skill_tree").get("skill_points", -1)), str(_core.call("monster_routine_status").get("calls", -1))])
	if second_growth_tick < 0:
		_finish(1, "second post-manual core tick failed")
		return
	var after_automatic_stat: Dictionary = _core.call("player_progression")
	if int(after_automatic_stat.get("unspent_stat_points", 0)) >= int(after_suppressed_pass.get("unspent_stat_points", 0)) or int((after_automatic_stat.get("base_stats", {}) as Dictionary).get("vit", 0)) <= manual_vitality_before + 1:
		_fail("balanced Lua growth should resume on the next pass and allocate the remaining vitality point")
	var tree_after_automatic: Dictionary = _core.call("player_skill_tree")
	if int(tree_after_automatic.get("skill_points", 0)) != maxi(0, int(tree_after_suppressed_pass.get("skill_points", 0)) - 1):
		_fail("skill automation should consume exactly one core-owned skill point independently from stat allocation")
	var automatic_skill_seen := _learned_node_ids(tree_after_automatic).has("barrier")
	if not automatic_skill_seen:
		_fail("balanced Lua growth did not acquire the next legal skill-tree node from ordinary Job XP")
	if int(tree_after_automatic.get("skill_points", 0)) >= skill_points_before_manual:
		_fail("automatic player skill acquisition did not consume a core-owned skill point")
	print("PHASE8NG_AUTOMATION_OK encounters=%d manual_stat=true manual_skill=%s first_pass_suppressed=true stat_auto=true skill_auto=%s npc_stat_auto=%s" % [encounter_count, str(manual_learned), str(automatic_skill_seen), str(npc_growth_seen)])

	# A save/load and new-game boundary must retain the selected slot only; runtime switches restart OFF.
	_main.call("_pause_game")
	var pause_actions := pause_menu.get_node("Panel/Pages/Main/Actions") as GridContainer
	var save_button := pause_actions.get_node("SaveButton") as Button
	var load_button := pause_actions.get_node("LoadButton") as Button
	_main.call("_update_save_controls")
	if save_button.disabled:
		_fail("ordinary noncombat field should permit an isolated verifier save and load: %s" % str(_core.call("save_blocking_reason")))
		_finish(1, "; ".join(_failures))
		return
	save_button.pressed.emit()
	var isolated_save_path := ProjectSettings.globalize_path("user://HealerDuty/save.json")
	if not FileAccess.file_exists(isolated_save_path):
		_finish(1, "normal save flow did not create the verifier's isolated save file")
		return
	_main.call("_update_save_controls")
	if load_button.disabled:
		_finish(1, "the freshly created isolated save should enable the normal load control")
		return
	_core.call("set_player_growth_automation", true, true)
	if not bool((_core.call("player_growth_status") as Dictionary).get("stats_enabled", false)):
		_fail("runtime growth toggle could not be enabled before staged load")
	_hud.call("_on_pause_menu_action", "load")
	var confirmation := _hud.find_child("SaveActionConfirmation", true, false) as ConfirmationDialog
	if confirmation == null or not confirmation.visible:
		_fail("load should retain its existing confirmation flow")
		_finish(1, "; ".join(_failures))
		return
	confirmation.get_ok_button().pressed.emit()
	_loop_runner.set_physics_process(true)
	if not await _wait_for_sync():
		_finish(1, "staged load did not finish its normal spatial synchronization")
		return
	growth_status = _core.call("player_growth_status")
	if bool(growth_status.get("stats_enabled", true)) or bool(growth_status.get("skills_enabled", true)) or str(growth_status.get("selected_slot_id", "")) != "balanced":
		_fail("load should restore the selected setting but reset both runtime automation switches")
	_loop_runner.set_physics_process(false)
	_hud.call("_on_pause_menu_action", "new_game")
	if confirmation == null or not confirmation.visible:
		_fail("new game should retain its existing confirmation flow")
		_finish(1, "; ".join(_failures))
		return
	confirmation.get_ok_button().pressed.emit()
	_loop_runner.set_physics_process(true)
	if not await _wait_for_sync():
		_finish(1, "new-game scene did not finish its normal spatial synchronization")
		return
	growth_status = _core.call("player_growth_status")
	if bool(growth_status.get("stats_enabled", true)) or bool(growth_status.get("skills_enabled", true)) or str(growth_status.get("selected_slot_id", "")) != "balanced":
		_fail("new game should keep selected settings and start both runtime automation switches OFF")
	_loop_runner.set_physics_process(false)
	print("PHASE8NG_LIFECYCLE_OK save_schema_unchanged=true load_auto_off=true new_game_auto_off=true selected_slot_persisted=true")
	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	print("PHASE8NG_VERIFY_OK normal_rewards=true npc_growth=true player_manual_priority=true player_auto_stat_skill=true pause_ui=true load_new_game_auto_off=true gui=NOT_RUN os_input=NOT_RUN renderer_fps=NOT_RUN")
	_finish(0, "")


func _win_one_ordinary_encounter() -> bool:
	var target_id := _find_living_target()
	if target_id < 0:
		print("PHASE8NG_REWARD_SETUP_FAIL reason=no_live_target")
		return false
	var bodies: Dictionary = _main.get("actor_nodes_by_id")
	var target_body := bodies.get(target_id) as CharacterBody3D
	if target_body == null:
		print("PHASE8NG_REWARD_SETUP_FAIL reason=missing_target_body target=%d" % target_id)
		return false
	_park_other_monsters(target_id)
	_place_party_near(target_body.global_position)
	if not bool(_main.call("_commit_demo_positions")):
		print("PHASE8NG_REWARD_SETUP_FAIL reason=initial_position_commit target=%d" % target_id)
		return false
	_main.call("_select_entity", target_id)
	if int(_main.get("selected_entity_id")) != target_id:
		print("PHASE8NG_REWARD_SETUP_FAIL reason=target_not_in_current_perception target=%d selected=%d" % [target_id, int(_main.get("selected_entity_id"))])
		return false
	print("PHASE8NG_REWARD_TARGET id=%d" % target_id)
	_main.call("_start_combat_session")
	if not bool(_core.call("combat_session_summary").get("active", false)):
		print("PHASE8NG_REWARD_SETUP_FAIL reason=session_not_started target=%d state=%s error=%s" % [target_id, str(_core.call("combat_session_summary")), str(_core.call("last_error"))])
		return false
	var report_before: Dictionary = _core.call("combat_report")
	var report_end_before := int(report_before.get("ended_at_tick", -1))
	for tick in range(1400):
		if bool(_core.call("combat_session_summary").get("active", false)):
			_queue_growth_verifier_action(target_id)
		_main.call("_move_followers", 1.0 / 20.0)
		if not bool(_main.call("_commit_demo_positions")):
			print("PHASE8NG_REWARD_SETUP_FAIL reason=position_commit tick=%d target=%d" % [tick, target_id])
			return false
		var tick_result := int(_main.call("_advance_core_combat_tick"))
		if tick_result < 0:
			print("PHASE8NG_REWARD_SETUP_FAIL reason=core_tick tick=%d result=%d error=%s report=%s active=%s" % [tick, tick_result, str(_core.call("last_error")), str(_core.call("combat_report")), str(_core.call("combat_session_summary"))])
			return false
		var report: Dictionary = _core.call("combat_report")
		if int(report.get("ended_at_tick", -1)) > report_end_before and str(report.get("outcome", "")) == "victory":
			return _restore_party_to_initial_positions()
		if not bool(_core.call("combat_session_summary").get("active", false)):
			print("PHASE8NG_REWARD_SETUP_FAIL reason=ended_without_new_victory tick=%d report=%s" % [tick, str(report)])
			return false
	print("PHASE8NG_REWARD_SETUP_FAIL reason=tick_limit target=%d report=%s active=%s" % [target_id, str(_core.call("combat_report")), str(_core.call("combat_session_summary"))])
	return false


func _queue_growth_verifier_action(target_id: int) -> void:
	var player_id := int((_main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	if player_id < 0:
		return
	var status: Dictionary = _core.call("combat_status", player_id)
	if status.is_empty() or not (status.get("cast", {}) as Dictionary).is_empty() or int(status.get("gcd_remaining_ticks", 0)) > 0 or int(status.get("recovery_remaining_ticks", 0)) > 0:
		return
	var cooldowns: Dictionary = status.get("cooldowns", {})
	var skill_costs := {"quick_heal": 12, "al_heal": 8, "magic_bolt": 5, "meditation": 0}
	var learned: Dictionary = {}
	for skill in _core.call("skill_presentations"):
		if skill is Dictionary:
			learned[str(skill.get("id", ""))] = bool(skill.get("learned", false))
	var can_use := func(skill_id: String) -> bool:
		return bool(learned.get(skill_id, false)) and int(status.get("current_mp", 0)) >= int(skill_costs.get(skill_id, 0)) and int(cooldowns.get(skill_id, 0)) == 0
	var view: Dictionary = _core.call("perception_view")
	var entities: Dictionary = {}
	for entity in view.get("entities", []):
		if entity is Dictionary:
			entities[int(entity.get("id", -1))] = entity
	var self_view: Dictionary = entities.get(player_id, {})
	if bool(self_view.get("alive", false)) and str(self_view.get("health_mode", "")) == "exact":
		var maximum_hp := maxi(1, int(self_view.get("maximum_hp", 1)))
		if int(self_view.get("current_hp", 0)) * 100 <= maximum_hp * 75:
			if can_use.call("quick_heal"):
				_core.call("queue_skill", player_id, player_id, "quick_heal")
				return
			if can_use.call("al_heal"):
				_core.call("queue_skill", player_id, player_id, "al_heal")
				return
	var tank_id := int((_main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var tank_view: Dictionary = entities.get(tank_id, {})
	var tank_needs_healing := false
	if bool(tank_view.get("alive", false)):
		match str(tank_view.get("health_mode", "")):
			"qualitative":
				tank_needs_healing = str(tank_view.get("condition", "healthy")) in ["critical", "wounded"]
			"percentage":
				tank_needs_healing = int(tank_view.get("rounded_percent", 100)) <= 70
			"exact":
				var maximum_hp := maxi(1, int(tank_view.get("maximum_hp", 1)))
				tank_needs_healing = int(tank_view.get("current_hp", maximum_hp)) * 100 <= maximum_hp * 70
	if tank_needs_healing:
		if can_use.call("quick_heal"):
			_core.call("queue_skill", player_id, tank_id, "quick_heal")
			return
		if can_use.call("al_heal"):
			_core.call("queue_skill", player_id, tank_id, "al_heal")
			return
	if int(status.get("current_mp", 0)) < 14 and can_use.call("meditation"):
		_core.call("queue_skill", player_id, player_id, "meditation")
		return
	if can_use.call("magic_bolt"):
		_main.call("_select_entity", target_id)
		_main.call("_submit_skill", "magic_bolt")


func _find_living_target() -> int:
	var fallback := -1
	var visible_alive_enemies: Dictionary = {}
	for entity in _core.call("perception_view").get("entities", []):
		if entity is Dictionary and str(entity.get("faction", "")) == "enemy" and bool(entity.get("alive", false)):
			visible_alive_enemies[int(entity.get("id", -1))] = true
	for projection in _core.call("field_actor_projections"):
		if not projection is Dictionary or str(projection.get("kind", "")) != "monster":
			continue
		var actor_id := int(projection.get("id", -1))
		if actor_id < 0 or not visible_alive_enemies.has(actor_id) or not (_main.get("actor_nodes_by_id") as Dictionary).has(actor_id):
			continue
		if str(projection.get("definition_id", "")) == "slime":
			return actor_id
		if fallback < 0 and str(projection.get("definition_id", "")) != "forest_guardian":
			fallback = actor_id
	return fallback


func _park_other_monsters(target_id: int) -> void:
	var bodies: Dictionary = _main.get("actor_nodes_by_id")
	for projection in _core.call("field_actor_projections"):
		if not projection is Dictionary or str(projection.get("kind", "")) != "monster":
			continue
		var actor_id := int(projection.get("id", -1))
		if actor_id == target_id:
			continue
		var body := bodies.get(actor_id) as CharacterBody3D
		if body == null:
			continue
		if not _monster_home_positions.has(actor_id):
			_monster_home_positions[actor_id] = projection.get("position", body.global_position)
		body.global_position = _monster_home_positions[actor_id]
		body.velocity = Vector3.ZERO


func _place_party_near(center: Vector3) -> void:
	var party_nodes: Dictionary = _main.get("party_nodes")
	party_nodes["player"].global_position = center + Vector3(0.0, 0.0, 2.3)
	party_nodes["tank"].global_position = center + Vector3(0.0, 0.0, 1.1)
	party_nodes["melee_dps"].global_position = center + Vector3(-1.1, 0.0, 0.0)
	party_nodes["magic_dps"].global_position = center + Vector3(1.1, 0.0, 0.0)
	for body_value in party_nodes.values():
		var body := body_value as CharacterBody3D
		body.velocity = Vector3.ZERO


func _restore_party_to_initial_positions() -> bool:
	if bool(_core.call("combat_session_summary").get("active", false)):
		print("PHASE8NG_REWARD_SETUP_FAIL reason=victory_report_still_active session=%s" % str(_core.call("combat_session_summary")))
		return false
	_main.call("_apply_party_order", "follow")
	var party_nodes: Dictionary = _main.get("party_nodes")
	for role in _initial_party_positions:
		var body := party_nodes.get(role) as CharacterBody3D
		if body != null:
			body.global_position = _initial_party_positions[role]
			body.velocity = Vector3.ZERO
	return bool(_main.call("_commit_demo_positions"))


func _has_npc_growth_message() -> bool:
	for entry in _hud.call("messages"):
		if not entry is Dictionary or str(entry.get("category", "")) != "育成":
			continue
		var message := str(entry.get("message", ""))
		if message.contains("自動育成") and not message.contains("自分の自動育成"):
			return true
	return false


func _live_monster_count() -> int:
	var count := 0
	for projection in _core.call("field_actor_projections"):
		if projection is Dictionary and str(projection.get("kind", "")) == "monster" and bool(projection.get("alive", true)):
			count += 1
	return count


func _player_alive() -> bool:
	var player_id := int((_main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	for projection in _core.call("perception_view").get("entities", []):
		if projection is Dictionary and int(projection.get("id", -2)) == player_id:
			return bool(projection.get("alive", false))
	return false


func _learned_node_ids(tree: Dictionary) -> Array[String]:
	var result: Array[String] = []
	for branch in tree.get("branches", []):
		if not branch is Dictionary:
			continue
		for node in branch.get("nodes", []):
			if node is Dictionary and bool(node.get("learned", false)):
				result.append(str(node.get("id", "")))
	return result


func _select_slot(option: OptionButton, wanted_slot_id: String) -> bool:
	if option == null:
		return false
	for index in range(option.item_count):
		if str(option.get_item_metadata(index)) == wanted_slot_id:
			option.select(index)
			option.item_selected.emit(index)
			return true
	return false


func _control_rect_is_inside(control: Control, size: Vector2i) -> bool:
	if control == null or not control.is_visible_in_tree():
		return false
	var rect := control.get_global_rect()
	return rect.position.x >= 0.0 and rect.position.y >= 0.0 and rect.end.x <= float(size.x) and rect.end.y <= float(size.y)


func _wait_for_sync() -> bool:
	for _frame in range(360):
		await physics_frame
		if not bool(_main.get("_load_sync_pending")):
			return str(_main.get("_load_sync_error")).is_empty()
	return false


func _escape_event() -> InputEventKey:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = KEY_ESCAPE
	return event


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8NG_FAIL: " + message)


func _finish(exit_code: int, message: String) -> void:
	if _finished:
		return
	_finished = true
	if not message.is_empty():
		push_error("PHASE8NG_ERROR: " + message)
	if _main != null and is_instance_valid(_main):
		_main.queue_free()
		_main = null
		await process_frame
	quit(exit_code)
