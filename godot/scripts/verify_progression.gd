extends SceneTree

var verification_finished := false
var failures: Array[String] = []
var locked_skill_rejected := false
var learned_skill_used := false
var mana_potion_used := false

const MAX_VERIFICATION_FRAMES := 9600
const MAX_FIGHT_TICKS := 1500
const REQUIRED_PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]
const SkillIconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")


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
	main.get_node("PauseCoordinator").set_physics_process(false)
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
	var hud := main.get_node("HUD") as CanvasLayer
	var progression_panel := hud.get_node("Layout/ProgressionPanel") as Control
	var report_panel := hud.get_node("Layout/ReportPanel") as Control
	var save_note := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/StatsPage/SaveNote") as Label
	if save_note == null or not save_note.text.contains("保存slotへ保存できます") or not save_note.text.contains("戦闘中"):
		_fail("growth panel must explain field saves and their combat boundary")
		_finish(1)
		return
	var player_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	var locked_barrier: Dictionary = hud.call("skill_presentation", "barrier")
	var skill_slots := hud.get_node("Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots") as GridContainer
	var locked_barrier_hidden := false
	for slot in skill_slots.get_children():
		if str(slot.get("skill_id")) == "barrier":
			locked_barrier_hidden = not bool(slot.visible) and slot.get_node("Icon").texture == null and str(slot.tooltip_text).is_empty()
	if not bool(locked_barrier.get("locked", false)) or not locked_barrier_hidden:
		_fail("normal field hotbar must hide the locked barrier icon before the player learns it")
		_finish(1)
		return
	if core.call("set_perception_axis", "hp", "precise") or str(core.call("perception_tiers").get("hp", "")) != "untrained":
		_fail("normal field must reject direct free perception changes outside a practice fixture")
		_finish(1)
		return
	var initial_growth: Dictionary = core.call("player_progression")
	var initial_stats: Dictionary = initial_growth.get("base_stats", {})
	var initial_actor := _entity_by_id(core, player_id)
	if initial_stats.size() != 6 or initial_stats.values().count(1) != 6 or int(initial_growth.get("unspent_stat_points", 0)) != 48 or int(initial_actor.get("maximum_hp", 0)) != 100 or int(initial_actor.get("maximum_mp", 0)) != 100:
		_fail("initial growth must leave 48 points unspent and maintain normal player resources")
		_finish(1)
		return
	if not core.call("allocate_progression_stat", "int", 7):
		_fail("normal field acceptance could not spend available starting points on INT before the first encounter")
		_finish(1)
		return
	var first_target := _alive_monsters(core, "slime")[0]
	var first_report := await _fight_target(main, first_target, 1, true)
	if not failures.is_empty():
		_finish(1)
		return
	if not locked_skill_rejected:
		_fail("normal field CombatRequest did not reject the locked barrier skill")
		_finish(1)
		return
	if not _validate_reward_report(first_report, first_target, player_id):
		_fail("first real field report did not include the selected slime and four granted party rewards: report=%s party=%s events=%s rejections=%s npcs=%s" % [str(first_report), str(core.call("party_state")), str(core.call("combat_events")), str(core.call("combat_rejections")), str(core.call("npc_actions"))])
		_finish(1)
		return
	var first_growth: Dictionary = core.call("player_progression")
	var projected_stats: Dictionary = first_growth.get("stats", {})
	if projected_stats.size() != 6 or projected_stats.has("mnd"):
		_fail("Godot progression projection did not expose exactly the six current stats")
		_finish(1)
		return
	for stat in ["str", "agi", "vit", "int", "dex", "luk"]:
		if not projected_stats.has(stat):
			_fail("Godot progression projection is missing stat %s" % stat)
			_finish(1)
			return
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
	var self_level := str(hud.get_node("Layout/SelfPanel/Content/IdentityRow/SelfLevel").text)
	if not self_level.contains("Base Lv.%d" % int(first_growth.get("base_level", 1))):
		_fail("dedicated self panel did not keep the published player level visible")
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
	if int(second_growth.get("base_xp", 0)) <= xp_before_second or int(second_growth.get("base_level", 1)) < 2 or int(second_growth.get("job_level", 1)) < 2 or int(second_growth.get("unspent_stat_points", 0)) < 37 or int(second_growth.get("unspent_skill_points", 0)) < 1:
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
	var progression_dock := hud.get_node("Layout/ProgressionPanel") as Control
	hud.call("_set_open_dock", "progression")
	main.call("_refresh_hud")
	var tree_rows := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillTreeGraphScroll/SkillTreeGraph") as Control
	var skill_graph := hud.get("_skill_tree_graph") as Node
	if skill_graph == null or not skill_graph.is_connected("node_use_requested", Callable(hud, "_on_skill_graph_node_use_requested")):
		_fail("the skill tree graph should forward a learned skill rank to the normal HUD combat request path")
		_finish(1)
		return
	var barrier_button: Button
	var barrier_node_debug: Dictionary = {}
	var tree_debug: Dictionary = core.call("player_skill_tree")
	for skill_id in ["al_incagi", "al_decagi"]:
		var agi_skill: Dictionary = hud.call("skill_presentation", skill_id)
		var rank_values: Array = agi_skill.get("rank_parameters", [])
		if int(agi_skill.get("max_rank", 0)) != 10 or rank_values.size() != 10:
			_fail("%s should expose all ten content ranks to the progression HUD" % skill_id)
			_finish(1)
			return
	for status_pair in [["increase_agi", "beneficial"], ["decrease_agi", "harmful"]]:
		if SkillIconRegistry.status_icon(str(status_pair[0]), str(status_pair[1])) == null:
			_fail("%s should have a dedicated status icon in the progression HUD" % str(status_pair[0]))
			_finish(1)
			return
	var agi_rank_ten_button := _find_button_meta(tree_rows, "skill_node_id", "acolyte_al_incagi_rank_10")
	var decagi_rank_ten_button := _find_button_meta(tree_rows, "skill_node_id", "acolyte_al_decagi_rank_10")
	if agi_rank_ten_button == null or decagi_rank_ten_button == null:
		_fail("both AGI skills should expose their rank-ten learned nodes in the skill tree")
		_finish(1)
		return
	var agi_rank_ten_data: Dictionary = agi_rank_ten_button.get_meta("node_data", {})
	var decagi_rank_ten_data: Dictionary = decagi_rank_ten_button.get_meta("node_data", {})
	if str(agi_rank_ten_data.get("grant_id", "")) != "al_incagi" or int(agi_rank_ten_data.get("grant_rank", 0)) != 10 or str(decagi_rank_ten_data.get("grant_id", "")) != "al_decagi" or int(decagi_rank_ten_data.get("grant_rank", 0)) != 10:
		_fail("AGI rank nodes should retain their exact skill IDs and rank for HUD use")
		_finish(1)
		return
	for branch in tree_debug.get("branches", []):
		if branch is Dictionary:
			for node in branch.get("nodes", []):
				if node is Dictionary and str(node.get("id", "")) == "barrier":
					barrier_node_debug = node
	for button in tree_rows.find_children("*", "Button", true, false):
		if str(button.get_meta("skill_node_id", "")) == "barrier":
			barrier_button = button as Button
			break
	if barrier_button == null or not bool(barrier_button.get_meta("available", false)) or not progression_dock.visible:
		_fail("earned Job points did not expose the available barrier card: growth=%s node=%s fixture=%s session=%s order=%s field=%s button=%s nodes=%d panel=%s error=%s" % [str(second_growth), str(barrier_node_debug), str(tree_debug.get("practice_fixture", "missing")), str(core.call("combat_session_summary")), str(core.call("party_state")), str(main.get("field_mode")), str(barrier_button), tree_rows.get("node_buttons_by_id").size(), str(progression_dock.visible), str(core.call("last_error"))])
		_finish(1)
		return
	var protection_button := _find_button_meta(tree_rows, "skill_node_id", "protection")
	var points_before_unavailable_click := int(core.call("player_progression").get("unspent_skill_points", -1))
	if protection_button == null or bool(protection_button.get_meta("available", true)):
		_fail("the protection card should remain unavailable until its core prerequisite is learned")
		_finish(1)
		return
	protection_button.emit_signal("pressed")
	if int(core.call("player_progression").get("unspent_skill_points", -2)) != points_before_unavailable_click:
		_fail("clicking an unavailable skill card must not consume points")
		_finish(1)
		return
	barrier_button.emit_signal("mouse_entered")
	if not str(hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillNodeDetails/SkillNodeDetailContent/Details").text).contains("必要point"):
		_fail("hovering a skill card should update the side detail view")
		_finish(1)
		return
	barrier_button.emit_signal("pressed")
	if is_instance_valid(barrier_button):
		barrier_button.emit_signal("pressed")
	var after_learning: Dictionary = core.call("player_progression")
	var learned_barrier: Dictionary = hud.call("skill_presentation", "barrier")
	if int(after_learning.get("unspent_skill_points", -1)) != int(second_growth.get("unspent_skill_points", 0)) - 1 or bool(learned_barrier.get("locked", true)):
		_fail("the tree control did not atomically consume one point and unlock barrier")
		_finish(1)
		return

	main.call("_refresh_hud")
	var class_label := hud.find_child("ClassAndLevel", true, false) as Label
	var points_label := hud.find_child("PointsLabel", true, false) as Label
	var stat_select := hud.find_child("StatSelect", true, false) as OptionButton
	var count := hud.find_child("Count", true, false) as SpinBox
	var allocate_button := hud.find_child("AllocateButton", true, false) as Button
	var earned_level_text := "Base Lv.%d / Job Lv.%d" % [int(second_growth.get("base_level", 1)), int(second_growth.get("job_level", 1))]
	if not progression_panel.visible or report_panel.visible or not class_label.text.contains(earned_level_text) or not points_label.text.contains("能力") or allocate_button.disabled:
		_fail("growth panel did not display the earned levels/points or enable out-of-combat allocation: progression=%s report=%s class=%s points=%s allocate_disabled=%s" % [str(progression_panel.visible), str(report_panel.visible), class_label.text, points_label.text, str(allocate_button.disabled)])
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
	stat_select.emit_signal("item_selected", int_option)
	var allocation_status := hud.find_child("AllocationStatus", true, false) as Label
	var int_quote: Dictionary = second_growth.get("stat_allocations", {}).get("int", {})
	var int_costs: PackedInt32Array = int_quote.get("affordable_costs", PackedInt32Array())
	count.value = 11
	if int(count.max_value) != int_costs.size() or not allocation_status.text.contains("必要 30 点") or not allocation_status.text.contains("配分可能 +%d" % int_costs.size()):
		_fail("unexpected cumulative INT price: count=%d maximum=%d label=%s quote=%s" % [
			int(count.value), int(count.max_value), allocation_status.text, str(int_quote),
		])
		_finish(1)
		return
	count.value = 3
	if not allocation_status.text.contains("必要 6 点"):
		_fail("growth panel did not refresh the cumulative price when the count changed")
		_finish(1)
		return
	var before_allocation := _entity_by_id(core, player_id)
	var before_max_mp := int(before_allocation.get("maximum_mp", 0))
	var before_current_mp := int(before_allocation.get("current_mp", -1))
	var before_stat_points := int(second_growth.get("unspent_stat_points", 0))
	allocate_button.emit_signal("pressed")
	main.call("_refresh_hud")
	var after_allocation := _entity_by_id(core, player_id)
	var allocated_growth: Dictionary = core.call("player_progression")
	if int(after_allocation.get("maximum_mp", 0)) != before_max_mp + 24 or int(after_allocation.get("current_mp", -1)) != before_current_mp or int(allocated_growth.get("unspent_stat_points", -1)) != before_stat_points - 6:
		_fail("INT allocation did not update maximum MP by +24, preserve current MP, and consume exactly six points")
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
	var next_report := await _fight_target(main, next_target, 3, false, "barrier")
	if not failures.is_empty():
		_finish(1)
		return
	var post_battle_growth: Dictionary = core.call("player_progression")
	if not _validate_reward_report(next_report, next_target, player_id) or int(post_battle_growth.get("base_xp", 0)) <= xp_before_next:
		printerr("PROGRESSION_POST_BATTLE_DIAGNOSTIC report=%s growth=%s xp_before=%d" % [str(next_report), str(post_battle_growth), xp_before_next])
		_fail("post-allocation forest battle did not preserve growth and grant its own victory reward")
		_finish(1)
		return
	if not learned_skill_used:
		_fail("the newly learned barrier did not pass the ordinary field CombatRequest path: report=%s events=%s rejections=%s player=%s tank=%s skill=%s" % [str(next_report), str(core.call("combat_events")), str(core.call("combat_rejections")), str(core.call("combat_status", player_id)), str(core.call("combat_status", int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1)))), str(hud.call("skill_presentation", "barrier"))])
		_finish(1)
		return
	if not await _rest_party(main, 3):
		_finish(1)
		return

	var latest_target := next_target
	var latest_growth: Dictionary = post_battle_growth
	var encounter_number := 4
	while int(latest_growth.get("job_level", 1)) < 4 or int(latest_growth.get("wallet", 0)) < 44:
		if encounter_number > 12:
			_fail("real field victories did not reach Job Lv.4 and enough ordinary currency for the 7D shop flow")
			_finish(1)
			return
		var farming_target := _find_live_monster(core)
		if farming_target < 0:
			_fail("no live forest monster remained for the ordinary reward loop")
			_finish(1)
			return
		var farming_report := await _fight_target(main, farming_target, encounter_number)
		if not failures.is_empty() or not _validate_reward_report(farming_report, farming_target, player_id):
			_fail("ordinary victory %d did not grant the expected report/reward record: target=%d report=%s growth=%s" % [encounter_number, farming_target, str(farming_report), str(core.call("player_progression"))])
			_finish(1)
			return
		latest_target = farming_target
		latest_growth = core.call("player_progression")
		if not await _rest_party(main, encounter_number):
			_finish(1)
			return
		encounter_number += 1
	if int(latest_growth.get("unspent_skill_points", 0)) < 2:
		_fail("Job Lv.4 should retain two skill points after the barrier purchase")
		_finish(1)
		return

	# Move the live field actor to the published safe-camp point through the Godot spatial adapter.
	var player_body := ((main.get("party_nodes") as Dictionary)["player"]) as CharacterBody3D
	player_body.global_position = Vector3.ZERO
	player_body.velocity = Vector3.ZERO
	if not bool(main.call("_commit_demo_positions")):
		_fail("the player could not reach the safe-camp point through the normal position adapter")
		_finish(1)
		return
	main.call("_refresh_hud")
	hud.call("_set_open_dock", "progression")
	main.call("_refresh_hud")
	hud.call("_select_progression_tab", "shop")
	var shop_rows := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/ShopPage/ShopRows") as VBoxContainer
	for shop in core.call("shop_view"):
		if shop is Dictionary and str(shop.get("id", "")) == "safe_camp" and not bool(shop.get("available", false)):
			_fail("safe-camp shop did not become available at its authored marker")
			_finish(1)
			return
	var mana_potions_before_shop := _inventory_stack_count(core, "minor_mana_potion")
	for item_id in ["healing_staff", "sensing_charm", "minor_mana_potion"]:
		var buy_button := _find_button_meta(shop_rows, "shop_item_id", item_id)
		if buy_button == null or buy_button.disabled:
			_fail("safe-camp shop UI did not expose the affordable %s listing" % item_id)
			_finish(1)
			return
		buy_button.emit_signal("pressed")
	var purchased: Dictionary = core.call("player_progression")
	var staff_instance := _equipment_instance_for(core, "healing_staff")
	var charm_instance := _equipment_instance_for(core, "sensing_charm")
	if staff_instance.is_empty() or charm_instance.is_empty() or _inventory_stack_count(core, "minor_mana_potion") != mana_potions_before_shop + 1 or int(purchased.get("wallet", 0)) != int(latest_growth.get("wallet", 0)) - 44:
		_fail("the shop did not grant unique equipment instances and one potion stack")
		_finish(1)
		return

	hud.call("_select_progression_tab", "inventory")
	var progression_tree_rows := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/InventoryPage/InventoryRows") as VBoxContainer
	var hp_tier_before_gear := str(core.call("perception_tiers").get("hp", ""))
	var charm_equip := _find_button_meta(progression_tree_rows, "equipment_instance_id", charm_instance.get("instance_id", -1))
	if charm_equip == null or charm_equip.disabled:
		_fail("inventory UI did not expose the purchased sensing charm for equip")
		_finish(1)
		return
	charm_equip.emit_signal("pressed")
	if str(core.call("perception_tiers").get("hp", "")) != "life_sense":
		_fail("equipping the charm did not add its HP Basic perception tier")
		_finish(1)
		return
	var charm_unequip := _find_button_meta(progression_tree_rows, "equipment_slot", "accessory")
	if charm_unequip == null:
		_fail("inventory UI did not expose the equipped charm slot")
		_finish(1)
		return
	charm_unequip.emit_signal("pressed")
	if hp_tier_before_gear != "untrained" or str(core.call("perception_tiers").get("hp", "")) != "untrained" or not hud.call("combat_log_messages").is_empty():
		_fail("removing the only HP perception source did not clear its tier and old projected log")
		_finish(1)
		return

	if not _learn_node_through_hud(hud, main, core, "hp_basic") or str(core.call("perception_tiers").get("hp", "")) != "life_sense":
		_fail("real Job points did not unlock HP Basic through the skill tree UI")
		_finish(1)
		return
	main.call("_refresh_hud")
	charm_equip = _find_button_meta(progression_tree_rows, "equipment_instance_id", charm_instance.get("instance_id", -1))
	if charm_equip == null:
		_fail("the unequipped charm disappeared from the inventory projection")
		_finish(1)
		return
	charm_equip.emit_signal("pressed")
	charm_unequip = _find_button_meta(progression_tree_rows, "equipment_slot", "accessory")
	if charm_unequip == null:
		_fail("the equipped charm could not be removed after learning HP Basic")
		_finish(1)
		return
	charm_unequip.emit_signal("pressed")
	if str(core.call("perception_tiers").get("hp", "")) != "life_sense":
		_fail("removing gear incorrectly removed the separately learned HP Basic tier")
		_finish(1)
		return
	if not _learn_node_through_hud(hud, main, core, "hp_precise") or str(core.call("perception_tiers").get("hp", "")) != "precise":
		_fail("HP Precise did not unlock after its Basic prerequisite and update the observer projection")
		_finish(1)
		return
	main.call("_refresh_hud")
	if str(_entity_by_id(core, int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))).get("health_mode", "")) != "exact":
		_fail("learned HP Precise did not restore exact party HP in the permitted projection")
		_finish(1)
		return

	var before_staff: Dictionary = _entity_by_id(core, player_id)
	var before_staff_mp := int(before_staff.get("current_mp", -1))
	var before_staff_max_mp := int(before_staff.get("maximum_mp", -1))
	var staff_equip := _find_button_meta(progression_tree_rows, "equipment_instance_id", staff_instance.get("instance_id", -1))
	if staff_equip == null or staff_equip.disabled:
		_fail("inventory UI did not expose the purchased healing staff for equip")
		_finish(1)
		return
	staff_equip.emit_signal("pressed")
	var after_staff: Dictionary = _entity_by_id(core, player_id)
	var after_staff_growth: Dictionary = core.call("player_progression")
	if int(after_staff.get("maximum_mp", 0)) != before_staff_max_mp + 16 or int(after_staff.get("current_mp", -1)) != before_staff_mp or int(after_staff_growth.get("stats", {}).get("int", 0)) < int(purchased.get("stats", {}).get("int", 0)) + 2:
		_fail("healing staff did not add INT/max MP while preserving current MP")
		_finish(1)
		return
	var potion_target := _find_live_monster(core)
	if potion_target < 0:
		_fail("no live forest monster remained for the ordinary mana potion use")
		_finish(1)
		return
	var potion_report := await _fight_target(main, potion_target, encounter_number, false, "", "minor_mana_potion")
	if not failures.is_empty() or not _validate_reward_report(potion_report, potion_target, player_id):
		_fail("mana potion fixture did not complete its ordinary report-bearing field fight")
		_finish(1)
		return
	if not mana_potion_used or _inventory_stack_count(core, "minor_mana_potion") >= mana_potions_before_shop + 1:
		var player_status: Dictionary = core.call("combat_status", player_id)
		_fail("the purchased mana potion was not consumed through a valid ordinary in-combat item request: used=%s before=%d after=%d mp=%d/%d report=%s rejections=%s" % [str(mana_potion_used), mana_potions_before_shop + 1, _inventory_stack_count(core, "minor_mana_potion"), int(player_status.get("current_mp", -1)), int(player_status.get("maximum_mp", -1)), str(potion_report.get("outcome", "")), str(core.call("combat_rejections"))])
		_finish(1)
		return
	latest_target = potion_target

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
		latest_target,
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


func _fight_target(main: Node, target_id: int, encounter_number: int, probe_locked: bool = false, expected_skill_id: String = "", consume_item_id: String = "") -> Dictionary:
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
	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	for tick in range(MAX_FIGHT_TICKS):
		if not core.call("combat_report").is_empty():
			return core.call("combat_report")
		var item_count_before := _inventory_stack_count(core, consume_item_id) if not consume_item_id.is_empty() else 0
		var item_request_queued := false
		if probe_locked and not locked_skill_rejected:
			core.call("queue_skill", player_id, tank_id, "barrier")
		elif not expected_skill_id.is_empty() and not learned_skill_used:
			var expected_target_id := tank_id if expected_skill_id == "barrier" else target_id
			core.call("queue_skill", player_id, expected_target_id, expected_skill_id)
		elif not consume_item_id.is_empty() and _can_use_mana_item(core, player_id, consume_item_id):
			var inventory_rows := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/InventoryPage/InventoryRows") as VBoxContainer
			var use_button := _find_button_meta(inventory_rows, "item_use_id", consume_item_id)
			if use_button != null and not use_button.disabled:
				use_button.emit_signal("pressed")
				item_request_queued = true
		else:
			_queue_supported_player_action(core, player_id, target_id, main.get("entity_ids_by_role"))
		for _physics_step in range(3):
			await physics_frame
			var previous_tick := int(core.call("current_tick"))
			main.call("_physics_process", 1.0 / 60.0)
			if int(core.call("current_tick")) > previous_tick:
				if item_request_queued and _inventory_stack_count(core, consume_item_id) < item_count_before:
					mana_potion_used = true
				if probe_locked and not locked_skill_rejected:
					for rejection in core.call("combat_rejections"):
						if rejection is Dictionary and str(rejection.get("skill_id", "")) == "barrier" and str(rejection.get("reason", "")) == "skill_not_learned":
							locked_skill_rejected = true
				if not expected_skill_id.is_empty():
					for event in core.call("combat_events"):
						if event is Dictionary and str(event.get("skill_id", "")) == expected_skill_id and str(event.get("kind", "")) in ["cast_started", "cast_completed"]:
							learned_skill_used = true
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
	var player_id := int(ids.get("player", -1))
	var before_player := _entity_by_id(core, player_id)
	var before_party_alive: Dictionary = {}
	for role in REQUIRED_PARTY_ROLES:
		before_party_alive[role] = bool(_entity_by_id(core, int(ids.get(role, -1))).get("alive", false))
	for _tick in range(200):
		for _physics_step in range(3):
			await physics_frame
			var previous_tick := int(core.call("current_tick"))
			main.call("_physics_process", 1.0 / 60.0)
			if int(core.call("current_tick")) > previous_tick:
				main.call("_refresh_hud")
				main.call("_refresh_telegraphs")
				break
	var after_player := _entity_by_id(core, player_id)
	if after_player.is_empty() or not bool(after_player.get("alive", false)):
		_fail("player did not remain alive during ordinary Rest after encounter %d" % encounter_number)
		return false
	for role in REQUIRED_PARTY_ROLES:
		var member := _entity_by_id(core, int(ids.get(role, -1)))
		if member.is_empty() or bool(member.get("alive", false)) != bool(before_party_alive.get(role, false)):
			_fail("ordinary Rest changed %s KO/living state after encounter %d" % [role, encounter_number])
			return false
	if before_player.has("current_hp") and after_player.has("current_hp") and int(before_player.get("current_hp", 0)) < int(before_player.get("maximum_hp", 0)) and int(after_player.get("current_hp", 0)) <= int(before_player.get("current_hp", 0)):
		_fail("ordinary Rest did not raise the player's visible HP after encounter %d" % encounter_number)
		return false
	if before_player.has("current_mp") and after_player.has("current_mp") and int(before_player.get("current_mp", 0)) < int(before_player.get("maximum_mp", 0)) and int(after_player.get("current_mp", 0)) <= int(before_player.get("current_mp", 0)):
		_fail("ordinary Rest did not raise the player's visible MP after encounter %d" % encounter_number)
		return false
	if not await _wait_for_field_monsters_home(main, core, encounter_number):
		return false
	main.call("_refresh_hud")
	return true


func _wait_for_field_monsters_home(main: Node, core: Object, encounter_number: int) -> bool:
	var spawn_points: PackedVector3Array = core.call("field_spawn_points")
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	for _tick in range(600):
		var settled := true
		for entity in core.call("perception_view").get("entities", []):
			if not entity is Dictionary or str(entity.get("faction", "")) != "enemy" or not bool(entity.get("alive", false)) or str(entity.get("definition_id", "")) == "forest_guardian":
				continue
			var body := actor_nodes.get(int(entity.get("id", -1))) as CharacterBody3D
			if body == null:
				continue
			var nearest_spawn := INF
			for spawn_point in spawn_points:
				nearest_spawn = minf(nearest_spawn, body.global_position.distance_to(spawn_point))
			if nearest_spawn > 5.0:
				settled = false
				break
		if settled:
			return true
		for _physics_step in range(3):
			await physics_frame
			var previous_tick := int(core.call("current_tick"))
			main.call("_physics_process", 1.0 / 60.0)
			if int(core.call("current_tick")) > previous_tick:
				main.call("_refresh_hud")
				main.call("_refresh_telegraphs")
				break
	_fail("field monsters did not return within 5m of a spawn point during Rest after encounter %d" % encounter_number)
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
		if entity is Dictionary and str(entity.get("faction", "")) == "enemy" and bool(entity.get("alive", false)) and not str(entity.get("definition_id", "")).is_empty() and str(entity.get("definition_id", "")) != "forest_guardian":
			candidates.append(entity)
	candidates.sort_custom(func(left: Dictionary, right: Dictionary) -> bool:
		var challenge_order := {"slime": 0, "forest_wolf": 1, "poison_spider": 2, "forest_caster": 3}
		var left_order := int(challenge_order.get(str(left.get("definition_id", "")), 4))
		var right_order := int(challenge_order.get(str(right.get("definition_id", "")), 4))
		if left_order != right_order:
			return left_order < right_order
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
	var learned_skills: Dictionary = {}
	for presentation in core.call("skill_presentations"):
		if presentation is Dictionary:
			learned_skills[str(presentation.get("id", ""))] = bool(presentation.get("learned", false))
	var view: Dictionary = core.call("perception_view")
	var by_id: Dictionary = {}
	for entity in view.get("entities", []):
		if entity is Dictionary:
			by_id[int(entity.get("id", -1))] = entity
	var can_use := func(skill_id: String, cost: int) -> bool:
		return bool(learned_skills.get(skill_id, false)) and int(status.get("current_mp", 0)) >= cost and int(cooldowns.get(skill_id, 0)) == 0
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
	var player_entity: Dictionary = by_id.get(player_id, {})
	if bool(player_entity.get("alive", false)):
		var player_max_hp := maxi(1, int(player_entity.get("maximum_hp", 1)))
		var player_percent := int(player_entity.get("current_hp", 0)) * 100 / player_max_hp
		if player_percent <= 70:
			if can_use.call("quick_heal", 12):
				core.call("queue_skill", player_id, player_id, "quick_heal")
				return
			if can_use.call("al_heal", 13):
				core.call("queue_skill", player_id, player_id, "al_heal")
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
	if lowest_actor_id >= 0 and lowest_percent <= 85 and can_use.call("al_heal", 13):
		core.call("queue_skill", player_id, lowest_actor_id, "al_heal")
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
	return


func _can_use_mana_item(core: Object, player_id: int, item_id: String) -> bool:
	if _inventory_stack_count(core, item_id) <= 0:
		return false
	var status: Dictionary = core.call("combat_status", player_id)
	if status.is_empty() or not status.get("cast", {}).is_empty() or int(status.get("gcd_remaining_ticks", 0)) > 0 or int(status.get("recovery_remaining_ticks", 0)) > 0:
		return false
	var cooldowns: Dictionary = status.get("cooldowns", {})
	return int(status.get("current_mp", 0)) < int(status.get("maximum_mp", 0)) and int(cooldowns.get("item:" + item_id, 0)) == 0


func _inventory_stack_count(core: Object, item_id: String) -> int:
	for item in core.call("player_progression").get("items", []):
		if item is Dictionary and str(item.get("id", "")) == item_id:
			return int(item.get("count", 0))
	return 0


func _find_button_meta(root_node: Node, metadata_key: String, expected_value: Variant) -> Button:
	for candidate in root_node.find_children("*", "Button", true, false):
		var button := candidate as Button
		if button != null and button.has_meta(metadata_key) and str(button.get_meta(metadata_key)) == str(expected_value):
			return button
	return null


func _learn_node_through_hud(hud: CanvasLayer, main: Node, core: Object, node_id: String) -> bool:
	hud.call("_select_progression_tab", "skills")
	var rows := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/SkillsPage/SkillTreeRows/SkillTreeGraphScroll/SkillTreeGraph") as Control
	var button := _find_button_meta(rows, "skill_node_id", node_id)
	if button == null or not bool(button.get_meta("available", false)):
		return false
	button.emit_signal("pressed")
	main.call("_refresh_hud")
	var tree: Dictionary = core.call("player_skill_tree")
	for branch in tree.get("branches", []):
		if branch is Dictionary:
			for node in branch.get("nodes", []):
				if node is Dictionary and str(node.get("id", "")) == node_id:
					return bool(node.get("learned", false))
	return false


func _equipment_instance_for(core: Object, item_id: String) -> Dictionary:
	for instance in core.call("player_progression").get("equipment_instances", []):
		if instance is Dictionary and str(instance.get("id", "")) == item_id:
			return instance
	return {}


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
