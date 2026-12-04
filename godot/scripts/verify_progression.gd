extends SceneTree

var verification_finished := false
var failures: Array[String] = []

const MAX_VERIFICATION_FRAMES := 9600
const MAX_FIGHT_TICKS := 1500
const REQUIRED_PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_progression")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("progression verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_progression() -> void:
	print("PROGRESSION_VERIFY_BEGIN")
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
	main.set_physics_process(false)
	var core: Object = main.get("core")
	if core == null or not bool(main.get("field_mode")) or bool(main.get("training_fixture_mode")):
		_fail("the normal forest main scene did not initialize the field core")
		_finish(1)
		return
	if not await _wait_for_navigation(main):
		_fail("forest NavigationServer map did not become ready")
		_finish(1)
		return
	var spawned := false
	for _tick in range(30):
		await physics_frame
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("normal field spawn tick failed: %s" % str(core.call("last_error")))
			_finish(1)
			return
		main.call("_refresh_hud")
		if _alive_monsters(core, "slime").size() >= 2:
			spawned = true
			break
	if not spawned:
		_fail("normal field did not spawn its two initial slime actors")
		_finish(1)
		return
	if not core.call("set_perception_axis", "hp", "precise") or not core.call("set_perception_axis", "mana", "precise") or not core.call("set_perception_axis", "statuses", "precise"):
		_fail("the finite-frame healer fixture could not select the precise HP/status information tier")
		_finish(1)
		return
	main.call("_refresh_hud")

	var hud := main.get_node("HUD") as CanvasLayer
	var progression_panel := hud.get_node("Layout/ProgressionPanel") as Control
	var report_panel := hud.get_node("Layout/ReportPanel") as Control
	var save_note := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/SaveNote") as Label
	if save_note == null or not save_note.text.contains("アプリを終了すると成長と所持品は失われます"):
		_fail("growth panel must state that progress is lost on application exit")
		_finish(1)
		return
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var first_target := _alive_monsters(core, "slime")[0]
	var first_report := await _fight_target(main, first_target, 1)
	if not failures.is_empty():
		_finish(1)
		return
	if not _validate_reward_report(first_report, first_target, player_id):
		_fail("first real field report did not include the selected slime and four granted party rewards: %s" % str(first_report.get("rewards", {})))
		_finish(1)
		return
	var first_growth: Dictionary = core.call("player_progression")
	if int(first_growth.get("base_xp", 0)) < 25 or int(first_growth.get("job_xp", 0)) < 15:
		_fail("first slime victory did not grant core-owned Base/Job XP")
		_finish(1)
		return
	main.call("_refresh_hud")
	hud.call("_set_open_dock", "report")
	var reward_summary := str(report_panel.get_node("Content/ReportScroll/Sections/RewardSummary").text)
	var reward_rows := report_panel.get_node("Content/ReportScroll/Sections/RewardRows") as VBoxContainer
	var first_defeated_count: int = first_report.get("rewards", {}).get("defeated_monsters", []).size()
	if not report_panel.visible or not reward_summary.contains("報酬対象 %d体" % first_defeated_count) or not _labels_contain(reward_rows, "Base XP +"):
		_fail("the actual post-fight report did not display the reward summary separately")
		_finish(1)
		return
	var first_player_row := hud.call("party_row_for", player_id) as Control
	if first_player_row == null or not str(first_player_row.get_node("Content/IdentityRow/NameRole").text).contains("Lv%d" % int(first_growth.get("base_level", 1))):
		_fail("party level projection did not keep the published player level visible")
		_finish(1)
		return
	if not await _rest_party(main, 1):
		_finish(1)
		return

	var second_target := -1
	for enemy_id in _alive_monsters(core, "slime"):
		if enemy_id != first_target:
			second_target = enemy_id
			break
	if second_target < 0:
		_fail("the second initial slime was unavailable for the progression loop")
		_finish(1)
		return
	var xp_before_second := int(core.call("player_progression").get("base_xp", 0))
	var second_report := await _fight_target(main, second_target, 2)
	if not failures.is_empty():
		_finish(1)
		return
	if not _validate_reward_report(second_report, second_target, player_id):
		_fail("second real field report did not include the selected slime and four granted party rewards")
		_finish(1)
		return
	if not await _rest_party(main, 2):
		_finish(1)
		return
	var second_growth: Dictionary = core.call("player_progression")
	if int(second_growth.get("base_xp", 0)) <= xp_before_second or int(second_growth.get("base_level", 1)) < 2 or int(second_growth.get("job_level", 1)) < 2 or int(second_growth.get("unspent_stat_points", 0)) < 3 or int(second_growth.get("unspent_skill_points", 0)) < 1:
		_fail("two field victories did not reach the first Base/Job level and their separate point pools")
		_finish(1)
		return
	for role in REQUIRED_PARTY_ROLES:
		var member_id := int((main.get("entity_ids_by_role") as Dictionary).get(role, -1))
		var member := _entity_by_id(core, member_id)
		if int(member.get("base_level", 1)) < 2 or int(member.get("job_level", 1)) < 2:
			_fail("%s progression did not receive its individual actor record" % role)
			_finish(1)
			return

	hud.call("_set_open_dock", "progression")
	main.call("_refresh_hud")
	var class_label := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/ClassAndLevel") as Label
	var points_label := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/PointsLabel") as Label
	var stat_select := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/StatSelect") as OptionButton
	var count := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/Count") as SpinBox
	var allocate_button := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/AllocationRow/AllocateButton") as Button
	var earned_level_text := "Base Lv.%d / Job Lv.%d" % [int(second_growth.get("base_level", 1)), int(second_growth.get("job_level", 1))]
	if not progression_panel.visible or report_panel.visible or not class_label.text.contains(earned_level_text) or not points_label.text.contains("能力") or allocate_button.disabled:
		_fail("growth panel did not display the earned levels/points or enable out-of-combat allocation")
		_finish(1)
		return
	var int_option := -1
	for index in range(stat_select.item_count):
		if str(stat_select.get_item_metadata(index)) == "int":
			int_option = index
			break
	if int_option < 0:
		_fail("growth panel is missing the typed INT allocation option")
		_finish(1)
		return
	stat_select.select(int_option)
	count.value = 3
	var before_allocation := _entity_by_id(core, player_id)
	var before_max_mp := int(before_allocation.get("maximum_mp", 0))
	var before_current_mp := int(before_allocation.get("current_mp", -1))
	var before_stat_points := int(second_growth.get("unspent_stat_points", 0))
	allocate_button.emit_signal("pressed")
	main.call("_refresh_hud")
	var after_allocation := _entity_by_id(core, player_id)
	var allocated_growth: Dictionary = core.call("player_progression")
	if int(after_allocation.get("maximum_mp", 0)) != before_max_mp + 24 or int(after_allocation.get("current_mp", -1)) != before_current_mp or int(allocated_growth.get("unspent_stat_points", -1)) != before_stat_points - 3:
		_fail("INT allocation did not update maximum MP by +24, preserve current MP, and consume exactly three points")
		_finish(1)
		return
	if not await _rest_party(main, 2):
		_finish(1)
		return

	# Starting a new session clears the previous result but leaves core progression intact.
	var next_target := _find_live_monster(core)
	if next_target < 0:
		_fail("no live forest monster remained for the post-allocation battle")
		_finish(1)
		return
	var xp_before_next := int(allocated_growth.get("base_xp", 0))
	var next_report := await _fight_target(main, next_target, 3)
	if not failures.is_empty():
		_finish(1)
		return
	var post_battle_growth: Dictionary = core.call("player_progression")
	if not _validate_reward_report(next_report, next_target, player_id) or int(post_battle_growth.get("base_xp", 0)) <= xp_before_next:
		printerr("PROGRESSION_POST_BATTLE_DIAGNOSTIC report=%s growth=%s xp_before=%d" % [str(next_report), str(post_battle_growth), xp_before_next])
		_fail("post-allocation forest battle did not preserve growth and grant its own victory reward")
		_finish(1)
		return
	hud.call("_set_open_dock", "report")
	main.call("_refresh_hud")
	if not report_panel.visible or progression_panel.visible or report_panel.get_node("Content/ReportScroll/Sections/RewardRows").get_child_count() <= 0:
		_fail("post-allocation report and growth panel did not retain the single-dock behavior")
		_finish(1)
		return
	var final_growth: Dictionary = core.call("player_progression")
	print("PROGRESSION_VERIFY_PASS base_xp=%d job_xp=%d base_level=%d job_level=%d stat_points=%d skill_points=%d max_mp=%d wallet=%d next_enemy=%d" % [
		int(final_growth.get("base_xp", 0)),
		int(final_growth.get("job_xp", 0)),
		int(final_growth.get("base_level", 1)),
		int(final_growth.get("job_level", 1)),
		int(final_growth.get("unspent_stat_points", 0)),
		int(final_growth.get("unspent_skill_points", 0)),
		int(_entity_by_id(core, player_id).get("maximum_mp", 0)),
		int(final_growth.get("wallet", 0)),
		next_target,
	])
	_finish(0)


func _wait_for_navigation(main: Node) -> bool:
	var navigation_region := main.get("navigation_region") as NavigationRegion3D
	if navigation_region == null:
		return false
	for _frame in range(240):
		await physics_frame
		if NavigationServer3D.map_get_iteration_id(navigation_region.get_navigation_map()) > 0:
			return true
	return false


func _fight_target(main: Node, target_id: int, encounter_number: int) -> Dictionary:
	var core: Object = main.get("core")
	var body := (main.get("actor_nodes_by_id") as Dictionary).get(target_id) as CharacterBody3D
	if body == null or not _entity_by_id(core, target_id).get("alive", false):
		_fail("encounter %d target %d is not a live field actor" % [encounter_number, target_id])
		return {}
	var party_nodes: Dictionary = main.get("party_nodes")
	var target_position := body.global_position
	(party_nodes["player"] as CharacterBody3D).global_position = target_position + Vector3(0.0, 0.0, -4.0)
	(party_nodes["tank"] as CharacterBody3D).global_position = target_position + Vector3(0.0, 0.0, 1.5)
	(party_nodes["melee_dps"] as CharacterBody3D).global_position = target_position + Vector3(1.6, 0.0, 0.3)
	(party_nodes["magic_dps"] as CharacterBody3D).global_position = target_position + Vector3(-1.6, 0.0, 0.3)
	if not bool(main.call("_commit_demo_positions")):
		_fail("encounter %d party positions did not reach the core" % encounter_number)
		return {}
	main.set("selected_entity_id", target_id)
	main.call("_start_combat_session")
	main.call("_refresh_hud")
	var session: Dictionary = core.call("combat_session_summary")
	if not bool(session.get("active", false)) or int(core.call("party_state").get("target_id", -1)) != target_id:
		_fail("encounter %d did not begin through the normal selected-target Attack path" % encounter_number)
		return {}
	if not core.call("combat_report").is_empty():
		_fail("encounter %d retained the previous result after a new session began" % encounter_number)
		return {}
	var hud := main.get_node("HUD") as CanvasLayer
	var report_panel := hud.get_node("Layout/ReportPanel") as Control
	if report_panel.visible or bool(report_panel.call("has_report")):
		_fail("encounter %d did not clear the previous result panel" % encounter_number)
		return {}
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	for tick in range(MAX_FIGHT_TICKS):
		if not core.call("combat_report").is_empty():
			return core.call("combat_report")
		_queue_supported_player_action(core, player_id, target_id, main.get("entity_ids_by_role"))
		for _physics_step in range(3):
			await physics_frame
			var previous_tick := int(core.call("current_tick"))
			main.call("_physics_process", 1.0 / 60.0)
			if int(core.call("current_tick")) > previous_tick:
				if not core.call("combat_report").is_empty():
					return core.call("combat_report")
				main.call("_refresh_hud")
				main.call("_refresh_telegraphs")
				break
	var report: Dictionary = core.call("combat_report")
	if report.is_empty():
		_fail("encounter %d did not finish within %d real main-scene combat ticks; actions=%s rejections=%s" % [encounter_number, MAX_FIGHT_TICKS, str(core.call("npc_actions")), str(core.call("combat_rejections"))])
		return {}
	if str(report.get("outcome", "")) != "victory":
		_fail("encounter %d finished as %s instead of Victory" % [encounter_number, str(report.get("outcome", ""))])
		return {}
	return report


func _rest_party(main: Node, encounter_number: int) -> bool:
	var core: Object = main.get("core")
	main.call("_apply_party_order", "rest")
	if str(core.call("party_state").get("order", "")) != "rest":
		_fail("party Rest was not accepted between encounters %d and %d" % [encounter_number, encounter_number + 1])
		return false
	var ids: Dictionary = main.get("entity_ids_by_role")
	for _tick in range(600):
		var restored := true
		for role in REQUIRED_PARTY_ROLES:
			var actor_id := int(ids.get(role, -1))
			var entity := _entity_by_id(core, actor_id)
			if entity.is_empty() or not bool(entity.get("alive", false)) or int(entity.get("current_hp", -1)) < int(entity.get("maximum_hp", 0)) or int(entity.get("current_mp", -1)) < int(entity.get("maximum_mp", 0)):
				restored = false
				break
		if restored:
			main.call("_refresh_hud")
			return true
		for _physics_step in range(3):
			await physics_frame
			var previous_tick := int(core.call("current_tick"))
			main.call("_physics_process", 1.0 / 60.0)
			if int(core.call("current_tick")) > previous_tick:
				main.call("_refresh_hud")
				main.call("_refresh_telegraphs")
				break
	_fail("party did not recover to full HP/MP during the ordinary Rest interval after encounter %d" % encounter_number)
	return false


func _alive_monsters(core: Object, definition_id: String) -> Array[int]:
	var matches: Array[int] = []
	var view: Dictionary = core.call("perception_view")
	for entity in view.get("entities", []):
		if entity is Dictionary and str(entity.get("faction", "")) == "enemy" and bool(entity.get("alive", false)) and str(entity.get("definition_id", "")) == definition_id:
			matches.append(int(entity.get("id", -1)))
	matches.sort()
	return matches


func _find_live_monster(core: Object) -> int:
	var view: Dictionary = core.call("perception_view")
	var candidates: Array[Dictionary] = []
	for entity in view.get("entities", []):
		if entity is Dictionary and str(entity.get("faction", "")) == "enemy" and bool(entity.get("alive", false)) and not str(entity.get("definition_id", "")).is_empty():
			candidates.append(entity)
	candidates.sort_custom(func(left: Dictionary, right: Dictionary) -> bool:
		var left_wolf := str(left.get("definition_id", "")) == "forest_wolf"
		var right_wolf := str(right.get("definition_id", "")) == "forest_wolf"
		if left_wolf != right_wolf:
			return left_wolf
		return int(left.get("id", -1)) < int(right.get("id", -1))
	)
	return int(candidates[0].get("id", -1)) if not candidates.is_empty() else -1


func _validate_reward_report(report: Dictionary, target_id: int, player_id: int) -> bool:
	if str(report.get("outcome", "")) != "victory":
		return false
	var rewards: Dictionary = report.get("rewards", {})
	var defeated: Array = rewards.get("defeated_monsters", [])
	var selected_defeated := false
	for monster in defeated:
		if monster is Dictionary and int(monster.get("actor_id", -1)) == target_id and not str(monster.get("definition_id", "")).is_empty():
			selected_defeated = true
	var recipients: Array = rewards.get("recipients", [])
	var player_received := false
	if recipients.size() != REQUIRED_PARTY_ROLES.size():
		return false
	for recipient in recipients:
		if not recipient is Dictionary or not bool(recipient.get("granted", false)):
			return false
		if int(recipient.get("actor_id", -1)) == player_id and int(recipient.get("base_xp", 0)) > 0 and int(recipient.get("job_xp", 0)) > 0:
			player_received = true
	return selected_defeated and player_received


func _entity_by_id(core: Object, entity_id: int) -> Dictionary:
	var view: Dictionary = core.call("perception_view")
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			return entity
	return {}


func _queue_supported_player_action(core: Object, player_id: int, target_id: int, ids_by_role: Dictionary) -> void:
	var status: Dictionary = core.call("combat_status", player_id)
	if status.is_empty() or not status.get("cast", {}).is_empty() or int(status.get("gcd_remaining_ticks", 0)) > 0 or int(status.get("recovery_remaining_ticks", 0)) > 0:
		return
	var cooldowns: Dictionary = status.get("cooldowns", {})
	var view: Dictionary = core.call("perception_view")
	var by_id: Dictionary = {}
	for entity in view.get("entities", []):
		if entity is Dictionary:
			by_id[int(entity.get("id", -1))] = entity
	var can_use := func(skill_id: String, cost: int) -> bool:
		return int(status.get("current_mp", 0)) >= cost and int(cooldowns.get(skill_id, 0)) == 0
	var living: Array[Dictionary] = []
	var knocked_out: Array[int] = []
	for role in ["tank", "melee_dps", "magic_dps"]:
		var actor_id := int(ids_by_role.get(role, -1))
		var actor: Dictionary = by_id.get(actor_id, {})
		if bool(actor.get("alive", false)):
			living.append(actor)
			for value in actor.get("statuses", []):
				if value is Dictionary and str(value.get("id", "")) == "poison" and can_use.call("cleanse", 8):
					core.call("queue_skill", player_id, actor_id, "cleanse")
					return
		else:
			knocked_out.append(actor_id)
	if not knocked_out.is_empty() and can_use.call("resurrection", 30):
		core.call("queue_skill", player_id, knocked_out[0], "resurrection")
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
		core.call("queue_skill", player_id, lowest_actor_id, "quick_heal")
		return
	var tank_id := int(ids_by_role.get("tank", -1))
	var tank: Dictionary = by_id.get(tank_id, {})
	var tank_is_alive := bool(tank.get("alive", false))
	var tank_statuses: Dictionary = {}
	for value in tank.get("statuses", []):
		if value is Dictionary:
			tank_statuses[str(value.get("id", ""))] = true
	if tank_is_alive and not tank_statuses.has("protection") and can_use.call("protection", 12):
		core.call("queue_skill", player_id, tank_id, "protection")
		return
	if tank_is_alive and not tank_statuses.has("barrier") and can_use.call("barrier", 14):
		core.call("queue_skill", player_id, tank_id, "barrier")
		return
	if int(status.get("current_mp", 0)) < 12 and can_use.call("meditation", 0):
		core.call("queue_skill", player_id, player_id, "meditation")
		return
	if can_use.call("magic_bolt", 5):
		core.call("queue_skill", player_id, target_id, "magic_bolt")


func _labels_contain(container: VBoxContainer, needle: String) -> bool:
	for child in container.get_children():
		if child is Label and str(child.text).contains(needle):
			return true
	return false


func _fail(message: String) -> void:
	failures.append(message)
	printerr("PROGRESSION_VERIFY_FAIL %s" % message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	if exit_code == 0:
		print("PROGRESSION_VERIFY_END PASS")
	else:
		printerr("PROGRESSION_VERIFY_END FAIL")
	quit(exit_code)
