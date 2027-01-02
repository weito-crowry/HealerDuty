extends SceneTree

const SkillTreeGraph = preload("res://scripts/ui/skill_tree_graph.gd")
const SkillIconRegistry = preload("res://scripts/ui/skill_icon_registry.gd")


func _init() -> void:
	print("GODOT_EXTENSION_VERIFY_BEGIN")
	const extension_resource := "res://healer_duty.gdextension"
	var extension_path := ProjectSettings.globalize_path(extension_resource)
	var loaded_extensions := GDExtensionManager.get_loaded_extensions()
	var status := GDExtensionManager.LOAD_STATUS_ALREADY_LOADED
	if not loaded_extensions.has(extension_resource) and not loaded_extensions.has(extension_path):
		status = GDExtensionManager.load_extension(extension_path)
	print("GODOT_EXTENSION_LOAD_STATUS=%s" % status)
	if status != GDExtensionManager.LOAD_STATUS_OK and status != GDExtensionManager.LOAD_STATUS_ALREADY_LOADED:
		_fail("load_extension returned %s" % status)
		return
	var routine_manager: Object = ClassDB.instantiate(&"HealerRoutineManager")
	if routine_manager == null:
		_fail("Lua routine manager GDExtension class could not be instantiated")
		return
	var routine_root := ProjectSettings.globalize_path("user://8nb-routine-verify-%s-%s" % [OS.get_process_id(), Time.get_ticks_usec()])
	if DirAccess.make_dir_recursive_absolute(routine_root) != OK:
		_fail("isolated Lua routine fixture directory could not be created")
		return
	if not _write_routine_file(routine_root.path_join("manifest.toml"), "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"verify.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\n"):
		_fail("isolated Lua routine manifest could not be written")
		return
	if not _write_routine_file(routine_root.path_join("behavior.lua"), "return { decide = function(ctx) return { decision = { reason = 'verify' } } end }"):
		_fail("isolated Lua routine source could not be written")
		return
	if not routine_manager.call("configure_root", routine_root):
		_fail("Lua routine manager could not accept an explicit source root")
		return
	if not routine_manager.call("validate_sources") or not routine_manager.call("activate_sources"):
		_fail("Lua routine manager could not validate and activate the isolated Lua source")
		return
	var routine_status: Dictionary = routine_manager.call("get_status")
	if routine_status.get("routine_count") != 1 or routine_status.get("source_revision", "").is_empty() or routine_status.get("active_revision") != routine_status.get("source_revision"):
		_fail("Lua routine manager status must expose the activated source revision")
		return
	if not routine_manager.call("reload_sources"):
		_fail("Lua routine manager could not reload an unchanged valid revision")
		return
	DirAccess.remove_absolute(routine_root.path_join("behavior.lua"))
	DirAccess.remove_absolute(routine_root.path_join("manifest.toml"))
	DirAccess.remove_absolute(routine_root)

	var core: Object = ClassDB.instantiate(&"HealerCore")
	if core == null or not core.call("initialize_demo"):
		_fail("demo core and typed content could not be initialized")
		return
	if core.has_method("current_hp") or core.has_method("maximum_hp") or core.has_method("raw_snapshot") or core.has_method("threat_table_internal") or core.has_method("internal_effects"):
		_fail("raw HP/world snapshot API is exposed to Godot")
		return
	for method in ["party_entities", "demo_entities", "commit_demo_positions", "demo_positions", "queue_skill", "queue_skill_at_rank", "enable_practice_fixture_access", "queue_normal_attack", "queue_stop_normal_attack", "queue_practice_poison", "advance_combat_tick", "combat_status", "combat_events", "combat_rejections", "diagnostic_combat_events", "diagnostic_combat_rejections", "skill_presentations", "select_skill_rank", "start_combat_session", "combat_session_summary", "combat_report", "request_combat_retreat", "npc_actions", "perception_tiers", "set_perception_axis", "advance_perception_axis", "reset_perception_axis", "reset_perception", "consume_combat_feedback", "perceived_telegraphs", "set_terrain_attributes_result"]:
		if not core.has_method(method):
			_fail("required bridge method is missing: %s" % method)
			return

	var party: Array = core.call("party_entities")
	var roster: Array = core.call("demo_entities")
	if party.size() != 4 or roster.size() != 5:
		_fail("demo bridge should expose four party members and one training enemy")
		return
	var ids_by_role := {}
	var unique_ids := {}
	for member in roster:
		if not member is Dictionary or not member.has("role") or not member.has("id"):
			_fail("demo roster entries must carry role and entity ID")
			return
		ids_by_role[member["role"]] = member["id"]
		unique_ids[member["id"]] = true
	if ids_by_role.size() != 5 or unique_ids.size() != 5:
		_fail("demo role mapping must be complete with unique IDs")
		return
	for role in ["player", "tank", "melee_dps", "magic_dps", "training_enemy"]:
		if not ids_by_role.has(role):
			_fail("demo role mapping is missing %s" % role)
			return
	var presentations: Array = core.call("skill_presentations")
	var presentations_by_id := {}
	for presentation in presentations:
		if presentation is Dictionary:
			presentations_by_id[presentation.get("id", "")] = presentation
	var al_heal: Dictionary = presentations_by_id.get("al_heal", {})
	if presentations_by_id.size() < 14 or al_heal.get("display_name", "").is_empty() or al_heal.get("description", "").is_empty() or al_heal.get("target_rule") != "friendly_or_undead_hostile" or al_heal.get("mana_cost") != 13 or al_heal.get("cast_ticks") != 0 or al_heal.get("cooldown_ticks") != 0 or al_heal.get("gcd_ticks") != 0 or al_heal.get("recovery_ticks") != 20 or al_heal.get("range_m") != 9:
		_fail("skill presentation bridge should expose player-known Japanese names and content-defined combat values")
		return
	var holy_light: Dictionary = presentations_by_id.get("al_holylight", {})
	var holy_light_ranks: Variant = holy_light.get("rank_parameters", null)
	var ruwach: Dictionary = presentations_by_id.get("al_ruwach", {})
	var ruwach_ranks: Variant = ruwach.get("rank_parameters", null)
	var quest_projection_core: Object = ClassDB.instantiate(&"HealerCore")
	if quest_projection_core == null or not quest_projection_core.call("initialize_field"):
		_fail("the normal-field projection fixture should initialize")
		return
	var quest_presentations: Array = quest_projection_core.call("skill_presentations")
	var quest_holy_light: Dictionary = {}
	for presentation in quest_presentations:
		if presentation is Dictionary and presentation.get("id") == "al_holylight":
			quest_holy_light = presentation
	if holy_light.get("execution_state") != "implemented" or holy_light.get("learned_rank") != 0 or holy_light.get("damage_element") != "holy" or not bool(holy_light.get("dex_cast_reduction", false)) or not bool(holy_light.get("requires_line_of_sight", false)) or holy_light.get("mana_cost") != 15 or holy_light.get("cast_ticks") != 40 or holy_light.get("cooldown_ticks") != 0 or holy_light.get("gcd_ticks") != 0 or holy_light.get("recovery_ticks") != 0 or not holy_light_ranks is Array or holy_light_ranks.size() != 1 or holy_light_ranks[0].get("effect_power_basis_points") != 12500 or not bool(quest_holy_light.get("locked", false)) or bool(quest_holy_light.get("learned", true)):
		_fail("Holy Light should project its normal-field quest lock and rank-1 cast and power values")
		return
	if ruwach.get("execution_state") != "implemented" or ruwach.get("damage_element") != "holy" or ruwach.get("mana_cost") != 10 or ruwach.get("cast_ticks") != 0 or ruwach.get("cooldown_ticks") != 0 or ruwach.get("gcd_ticks") != 0 or ruwach.get("recovery_ticks") != 0 or not ruwach_ranks is Array or ruwach_ranks.size() != 1 or ruwach_ranks[0].get("effect_power_basis_points") != 14500 or ruwach_ranks[0].get("effect_duration_ticks") != 200:
		_fail("Ruwach should project its instant, no-ACD rank-1 aura values")
		return
	var heal_ranks: Variant = al_heal.get("rank_parameters", null)
	if al_heal.get("max_rank") != 10 or al_heal.get("learned_rank") != 1 or al_heal.get("selected_rank") != 1 or not heal_ranks is Array or heal_ranks.size() != 10 or heal_ranks[0].get("rank") != 1 or heal_ranks[0].get("execution_state") != "implemented" or heal_ranks[0].get("mana_cost") != 13 or heal_ranks[0].get("cast_ticks") != 0 or heal_ranks[0].get("cooldown_ticks") != 0 or heal_ranks[9].get("rank") != 10 or heal_ranks[9].get("execution_state") != "implemented" or heal_ranks[9].get("mana_cost") != 40 or heal_ranks[9].get("recovery_ticks") != 20:
		_fail("AL_HEAL should project all implemented ranks and their content-defined timing")
		return
	for catalogued_id in ["nv_basic", "nv_firstaid", "we_callbaby", "al_blessing", "custom_damage_blessing"]:
		if not presentations_by_id.has(catalogued_id):
			_fail("player skill catalog is missing %s" % catalogued_id)
			return
	var priest_max_ranks := {
		"mg_srecovery": 10, "mg_safetywall": 10, "all_resurrection": 4,
		"pr_macemastery": 10, "pr_impositio": 5, "pr_suffragium": 3,
		"pr_aspersio": 5, "pr_benedictio": 5, "pr_sanctuary": 10,
		"pr_slowpoison": 4, "pr_strecovery": 1, "pr_kyrie": 10,
		"pr_magnificat": 5, "pr_gloria": 5, "pr_lexdivina": 10,
		"pr_turnundead": 10, "pr_lexaeterna": 1, "pr_magnus": 10,
		"pr_redemptio": 1,
	}
	var priest_implemented := ["mg_srecovery", "pr_macemastery", "pr_impositio", "pr_magnificat", "pr_gloria"]
	var priest_expectations := {
		"mg_srecovery": {"mana": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "cast": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "acd": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "duration": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "range": 0, "activation": "passive", "scope": "single_target"},
		"pr_macemastery": {"mana": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "cast": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "acd": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "duration": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "range": 0, "activation": "passive", "scope": "single_target"},
		"pr_impositio": {"mana": [13, 16, 19, 22, 25], "cast": [0, 0, 0, 0, 0], "acd": [60, 60, 60, 60, 60], "duration": [1200, 1200, 1200, 1200, 1200], "range": 9, "activation": "active", "scope": "single_target"},
		"pr_magnificat": {"mana": [40, 40, 40, 40, 40], "cast": [80, 80, 80, 80, 80], "acd": [40, 40, 40, 40, 40], "duration": [600, 900, 1200, 1500, 1800], "range": 0, "activation": "active", "scope": "party_area"},
		"pr_gloria": {"mana": [20, 20, 20, 20, 20], "cast": [0, 0, 0, 0, 0], "acd": [40, 40, 40, 40, 40], "duration": [200, 300, 400, 500, 600], "range": 0, "activation": "active", "scope": "party_area"},
	}
	var priest_rank_total := 0
	for skill_id in priest_max_ranks:
		var priest_skill: Dictionary = presentations_by_id.get(skill_id, {})
		var priest_ranks: Variant = priest_skill.get("rank_parameters", null)
		var implemented: bool = skill_id in priest_implemented
		var expected_state := "implemented" if implemented else "not_implemented"
		if priest_skill.get("execution_state") != expected_state or int(priest_skill.get("max_rank", 0)) != int(priest_max_ranks[skill_id]) or not priest_ranks is Array or priest_ranks.size() != int(priest_max_ranks[skill_id]) or str(priest_skill.get("catalog_effect", "")).is_empty():
			_fail("Priest catalog bridge state or rank metadata is wrong for %s" % skill_id)
			return
		if implemented:
			var expected: Dictionary = priest_expectations[skill_id]
			if priest_skill.get("activation_kind") != expected["activation"] or priest_skill.get("effect_scope") != expected["scope"] or int(priest_skill.get("range_m", -1)) != int(expected["range"]):
				_fail("Priest skill activation, scope, or passive range is wrong for %s" % skill_id)
				return
			var effect_description := str(priest_skill.get("description", ""))
			var effect_terms: Array = {
				"mg_srecovery": ["自然SP回復", "最大MP/500"],
				"pr_macemastery": ["メイス", "3×rank"],
				"pr_impositio": ["weapon ATK", "magic ATK", "5×rank"],
				"pr_magnificat": ["自然SP回復量を2倍", "30〜90秒"],
				"pr_gloria": ["LUKを30", "10〜30秒"],
			}[skill_id]
			for term in effect_terms:
				if not effect_description.contains(str(term)):
					_fail("Priest effect description is missing %s for %s" % [str(term), skill_id])
					return
		priest_rank_total += priest_ranks.size()
		for rank_index in priest_ranks.size():
			var priest_rank: Dictionary = priest_ranks[rank_index]
			if int(priest_rank.get("rank", 0)) != rank_index + 1 or priest_rank.get("execution_state") != expected_state:
				_fail("Priest rank execution state or ordering is wrong for %s rank %d" % [skill_id, rank_index + 1])
				return
			if implemented:
				var expected: Dictionary = priest_expectations[skill_id]
				if int(priest_rank.get("mana_cost", -1)) != int(expected["mana"][rank_index]) or int(priest_rank.get("cast_ticks", -1)) != int(expected["cast"][rank_index]) or int(priest_rank.get("recovery_ticks", -1)) != int(expected["acd"][rank_index]) or int(priest_rank.get("effect_duration_ticks", -1)) != int(expected["duration"][rank_index]) or int(priest_rank.get("range_m", -1)) != int(expected["range"]):
					_fail("Priest implemented rank values are wrong for %s rank %d" % [skill_id, rank_index + 1])
					return
			else:
				for hidden_value in ["mana_cost", "hp_cost", "cast_ticks", "cooldown_ticks", "gcd_ticks", "recovery_ticks", "range_m", "effect_duration_ticks"]:
					if priest_rank.has(hidden_value):
						_fail("unimplemented Priest rank leaked usable %s metadata for %s" % [hidden_value, skill_id])
						return
				for hidden_value in ["mana_cost", "hp_cost", "cast_ticks", "cooldown_ticks", "gcd_ticks", "recovery_ticks", "range_m"]:
					if priest_skill.has(hidden_value):
						_fail("unimplemented Priest skill leaked usable %s metadata for %s" % [hidden_value, skill_id])
						return
	if priest_rank_total != 119:
		_fail("Priest normal rank budget plus Redemptio should contain 119 catalog rows")
		return
	var redemptio: Dictionary = presentations_by_id.get("pr_redemptio", {})
	if int(redemptio.get("catalog_area_radius_m", 0)) != 14:
		_fail("Redemptio catalog splash radius should be retained separately from cast range")
		return
	for catalyst_case in [["mg_safetywall", "blue_gemstone"], ["all_resurrection", "blue_gemstone"], ["pr_aspersio", "holy_water"], ["pr_sanctuary", "blue_gemstone"], ["pr_magnus", "blue_gemstone"]]:
		var catalyst_skill: Dictionary = presentations_by_id.get(catalyst_case[0], {})
		var catalog_costs: Variant = catalyst_skill.get("catalog_item_costs", null)
		if not catalog_costs is Array or catalog_costs.size() != 1 or catalog_costs[0].get("item_id") != catalyst_case[1] or int(catalog_costs[0].get("amount", 0)) != 1:
			_fail("catalog-only catalyst metadata is missing for %s" % catalyst_case[0])
			return
	var blessing: Dictionary = presentations_by_id.get("al_blessing", {})
	var blessing_ranks: Variant = blessing.get("rank_parameters", null)
	if blessing.get("target_rule") != "friendly_or_demon_or_undead_hostile" or blessing.get("range_m") != 9 or not bool(blessing.get("requires_line_of_sight", false)) or not blessing_ranks is Array or blessing_ranks.size() != 10:
		_fail("AL_BLESSING bridge should expose friendly and Demon/Undead hostile targeting, 9m LOS, and ten ranks")
		return
	for rank in range(1, 11):
		var parameters: Dictionary = blessing_ranks[rank - 1]
		if int(parameters.get("rank", 0)) != rank or parameters.get("execution_state") != "implemented" or int(parameters.get("mana_cost", -1)) != 24 + 4 * rank or int(parameters.get("cast_ticks", -1)) != 0 or int(parameters.get("cooldown_ticks", -1)) != 0 or int(parameters.get("gcd_ticks", -1)) != 0 or int(parameters.get("recovery_ticks", -1)) != 0 or int(parameters.get("effect_duration_ticks", 0)) != (40 + 20 * rank) * 20:
			_fail("AL_BLESSING rank %d bridge values do not match the content formula" % rank)
			return
	var graph := SkillTreeGraph.new()
	root.add_child(graph)
	var node_id := "al_blessing_rank_3_verify"
	var learned_blessing_node := {
		"id": node_id, "display_name": "ブレッシング Lv.3", "description": "",
		"grant_kind": "skill", "grant_id": "al_blessing", "grant_rank": 3,
		"cost": 1, "required_job_level": 1, "prerequisites": [],
		"learned": true, "available": false, "execution_state": "implemented",
	}
	var available_blessing_node: Dictionary = learned_blessing_node.duplicate(true)
	available_blessing_node["learned"] = false
	available_blessing_node["available"] = true
	graph.configure({"practice_fixture": false, "branches": [{"id": "enhancement", "display_name": "強化", "nodes": [available_blessing_node]}]}, {"al_blessing": blessing})
	var stale_button := graph.node_buttons_by_id.get(node_id) as Button
	graph.configure({"practice_fixture": false, "branches": [{"id": "enhancement", "display_name": "強化", "nodes": [learned_blessing_node]}]}, {"al_blessing": blessing})
	var learned_button := graph.node_buttons_by_id.get(node_id) as Button
	var learned_rank_use: Array = []
	graph.node_use_requested.connect(func(skill_id: String, rank: int): learned_rank_use.append([skill_id, rank]))
	graph.node_pressed.connect(func(_pressed_id: String): _fail("learned blessing card requested another purchase"))
	if not graph.can_use(node_id) or graph.can_learn(node_id) or stale_button == learned_button:
		_fail("a learned skill card should use its rank without becoming learnable again")
		graph.queue_free()
		return
	stale_button.emit_signal("pressed")
	if not learned_rank_use.is_empty():
		_fail("a stale pre-learning button event must not use the newly learned skill")
		graph.queue_free()
		return
	learned_button.emit_signal("pressed")
	if learned_rank_use != [["al_blessing", 3]]:
		_fail("clicking the learned Blessing Lv.3 node should send that exact skill rank")
		graph.queue_free()
		return
	graph.queue_free()
	var unimplemented_graph := SkillTreeGraph.new()
	root.add_child(unimplemented_graph)
	var unimplemented_node: Dictionary = learned_blessing_node.duplicate(true)
	unimplemented_node["id"] = "priest_unimplemented_rank_1_verify"
	unimplemented_node["execution_state"] = "not_implemented"
	var unavailable_use: Array = []
	unimplemented_graph.node_use_requested.connect(func(skill_id: String, rank: int): unavailable_use.append([skill_id, rank]))
	unimplemented_graph.configure({"practice_fixture": false, "branches": [{"id": "priest_enhancement", "display_name": "強化", "nodes": [unimplemented_node]}]}, {})
	var unavailable_button := unimplemented_graph.node_buttons_by_id.get(str(unimplemented_node["id"])) as Button
	if unimplemented_graph.can_use(str(unimplemented_node["id"])):
		_fail("HUD skill tree must not offer a CombatRequest for a NotImplemented rank")
		unimplemented_graph.queue_free()
		return
	unavailable_button.emit_signal("pressed")
	if not unavailable_use.is_empty():
		_fail("NotImplemented rank click must not emit a skill-use request")
		unimplemented_graph.queue_free()
		return
	unimplemented_graph.queue_free()
	if SkillIconRegistry.status_icon_key("al_blessing", "beneficial") != "skill:al_blessing" or not SkillIconRegistry.status_tooltip({"id": "al_blessing", "display_name": "ブレッシング", "classification": "beneficial", "remaining_ticks": 600}, "precise").contains("30.00秒"):
		_fail("Blessing status should use its skill icon and expose the projected remaining time")
		return
	if SkillIconRegistry.skill_icon_path("al_holylight") != "res://assets/ui/skills/holy_light.svg" or SkillIconRegistry.skill_icon_path("al_ruwach") != "res://assets/ui/skills/ruwach.svg" or SkillIconRegistry.status_icon_key("al_ruwach", "beneficial") != "skill:al_ruwach":
		_fail("Holy Light and Ruwach should have dedicated skill/status icons")
		return
	if core.call("select_skill_rank", "al_heal", 2):
		_fail("the Godot bridge must reject a selected rank that is not learned")
		return
	var unchanged_heal: Dictionary = {}
	for presentation in core.call("skill_presentations"):
		if presentation is Dictionary and presentation.get("id") == "al_heal":
			unchanged_heal = presentation
	if unchanged_heal.get("selected_rank") != 1:
		_fail("a rejected rank selection must leave the core-selected rank unchanged")
		return
	for hidden_skill_id in ["enemy_strike", "enemy_sweep", "tank_guard", "practice_heal", "practice_damage"]:
		if presentations_by_id.has(hidden_skill_id):
			_fail("player presentation API should omit NPC and practice-only skill definitions")
			return
	var other_combat_status: Dictionary = core.call("combat_status", int(ids_by_role["tank"]))
	if not other_combat_status.is_empty():
		_fail("combat status API must not expose another entity's MP or cast details")
		return

	var party_positions := PackedVector3Array([
		Vector3(-2.0, 0.0, 1.0), Vector3(1.0, 0.0, 0.0),
		Vector3(2.0, 0.0, 1.0), Vector3(3.0, 0.0, 2.0),
	])
	var all_positions := PackedVector3Array([
		party_positions[0], party_positions[1], party_positions[2], party_positions[3], Vector3(4.0, 0.0, 2.0),
	])
	if not core.call("commit_party_positions", party_positions) or not core.call("commit_demo_positions", all_positions):
		_fail("finite demo positions should commit")
		return
	if core.call("party_positions") != party_positions or core.call("demo_positions") != all_positions:
		_fail("position readback must use core committed positions")
		return
	var invalid_positions := all_positions.duplicate()
	invalid_positions[0] = Vector3(INF, 0.0, 0.0)
	if core.call("commit_demo_positions", invalid_positions) or core.call("demo_positions") != all_positions:
		_fail("invalid position batch must be rejected atomically")
		return

	var source_id: int = ids_by_role["player"]
	var target_id: int = ids_by_role["tank"]
	var visible_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 4.0, true)
	if not visible_query.get("within_range", false) or not visible_query.get("line_of_sight_clear", false):
		_fail("clear in-range adapter query should be targetable")
		return
	var blocked_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 4.0, false)
	if not blocked_query.get("within_range", false) or blocked_query.get("can_target", true):
		_fail("blocked adapter query should not be targetable")
		return
	var outside_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 0.5, true)
	if outside_query.get("within_range", true) or outside_query.get("line_of_sight", "") != "not_queried":
		_fail("out-of-range query should skip LOS evaluation")
		return

	if core.call("current_tick") != 0:
		_fail("new simulation should start at logical tick zero")
		return
	var los := _clear_los(roster)
	var initial_view: Dictionary = core.call("perception_view")
	var player_view := _entity(initial_view, "player")
	var tank_view := _entity(initial_view, "tank")
	var enemy_view := _entity(initial_view, "training_enemy")
	if initial_view.get("sense_level") != "untrained" or tank_view.get("health_mode") != "qualitative":
		_fail("untrained ally view should remain qualitative")
		return
	if _has_numeric_hp(tank_view) or player_view.get("current_mp") != 100 or tank_view.has("current_mp"):
		_fail("self MP should be exact while other MP and untrained HP remain hidden")
		return
	if not enemy_view.get("alive", false) or enemy_view.get("faction") != "enemy":
		_fail("training enemy should be a live hostile entity")
		return
	var initial_tiers: Dictionary = core.call("perception_tiers")
	if initial_tiers != {"hp": "untrained", "mana": "none", "statuses": "none", "threat": "none", "telegraph": "none"}:
		_fail("independent perception tiers should start at their separate defaults")
		return
	if not core.call("set_perception_axis", "mana", "basic"):
		_fail("the bridge should set an individual mana observation tier")
		return
	var basic_mana_view: Dictionary = core.call("perception_view")
	var basic_tank_view := _entity(basic_mana_view, "tank")
	if basic_tank_view.get("mana_percentage") != 100 or basic_tank_view.has("current_mp") or basic_tank_view.has("maximum_mp") or basic_tank_view.get("health_mode") != "qualitative":
		_fail("basic mana should expose only its rounded bar without changing HP permission")
		return
	if not core.call("set_perception_axis", "mana", "precise"):
		_fail("the bridge should set precise mana independently")
		return
	var precise_mana_view := _entity(core.call("perception_view"), "tank")
	if precise_mana_view.get("current_mp") != 100 or precise_mana_view.get("maximum_mp") != 100 or precise_mana_view.has("mana_percentage") or precise_mana_view.get("health_mode") != "qualitative":
		_fail("precise mana must expose current/max MP without elevating HP")
		return
	if not core.call("set_perception_axis", "statuses", "basic") or not core.call("reset_perception_axis", "mana"):
		_fail("the bridge should reset one independent axis")
		return
	var after_mana_reset: Dictionary = core.call("perception_tiers")
	if after_mana_reset.get("mana") != "none" or after_mana_reset.get("statuses") != "basic":
		_fail("resetting one axis must preserve the other axis")
		return
	if not core.call("reset_perception") or core.call("perception_tiers") != initial_tiers:
		_fail("training reset should restore each axis independently to its default")
		return
	var history_core: Object = ClassDB.instantiate(&"HealerCore")
	if history_core == null or not history_core.call("initialize_demo") or not history_core.call("set_perception_axis", "hp", "precise"):
		_fail("a separate training core should prepare the history-revocation check")
		return
	var history_roster: Array = history_core.call("demo_entities")
	var history_los := _clear_los(history_roster)
	if not history_core.call("queue_practice_damage") or history_core.call("advance_combat_tick", history_los) < 0:
		_fail("precise training feedback should be produced for the history-revocation check")
		return
	var precise_feedback: Array = history_core.call("consume_combat_feedback")
	var exact_damage_found := false
	for event in precise_feedback:
		if event is Dictionary and event.get("kind") == "damage" and event.get("amount") == 15 and event.get("effective_hp_amount") == 15:
			exact_damage_found = true
	if not exact_damage_found:
		_fail("precise HP feedback should expose the applied training damage")
		return
	if not history_core.call("queue_practice_damage") or history_core.call("advance_combat_tick", history_los) < 0:
		_fail("second training tick should queue feedback before lowering permission")
		return
	if not history_core.call("set_perception_axis", "hp", "untrained") or not history_core.call("consume_combat_feedback").is_empty() or not history_core.call("observed_events").is_empty():
		_fail("lowering a tier should clear pending projected history from both normal APIs")
		return

	var practice_damage_queued := true
	for _hit in range(4):
		practice_damage_queued = practice_damage_queued and core.call("queue_practice_damage")
	if not practice_damage_queued or core.call("advance_combat_tick", los) != 1:
		_fail("explicit practice damage should be applied on the combat tick")
		return
	var feedback_events: Array = core.call("consume_combat_feedback")
	if feedback_events.size() != 4 or not core.call("consume_combat_feedback").is_empty():
		_fail("combat feedback should be available once at the bridge consumption boundary")
		return
	for index in range(feedback_events.size()):
		var event: Dictionary = feedback_events[index]
		if event.get("kind") != "damage" or event.has("amount") or event.get("effective_hp_amount") != 15 or event.has("requested") or event.has("effective") or event.has("tick") or event.get("sequence") != index:
			_fail("basic feedback must omit hidden HP/tick values and keep tick-local sequence order")
			return
	tank_view = _entity(core.call("perception_view"), "tank")
	var enemy_target_view := _entity(core.call("perception_view"), "training_enemy")
	if tank_view.get("condition") != "wounded" or _has_numeric_hp(tank_view) or enemy_target_view.get("threat_target_role") != "tank":
		_fail("training damage should use the common threat path and respect observer HP projection")
		return
	var hidden_damage_events: Array = core.call("observed_events")
	if hidden_damage_events.size() != 4 or hidden_damage_events.any(func(event): return event.has("effective")):
		_fail("untrained projected damage event exposed its amount")
		return
	if not core.call("queue_skill", source_id, target_id, "al_heal") or core.call("advance_combat_tick", los) != 2:
		_fail("basic heal should queue through the common combat request path")
		return
	var cast_status: Dictionary = core.call("combat_status", source_id)
	if not cast_status.get("cast", {}).is_empty() or cast_status.get("current_mp") != 87 or cast_status.get("recovery_remaining_ticks") != 20:
		_fail("AL_HEAL should resolve immediately, spend rank 1 MP, and start actor recovery")
		return
	var after_heal_view: Dictionary = core.call("perception_view")
	tank_view = _entity(after_heal_view, "tank")
	if _has_numeric_hp(tank_view) or str(tank_view.get("condition", "")).is_empty():
		_fail("untrained healing projection must keep qualitative HP without exact HP")
		return
	var untrained_heal_events: Array = core.call("observed_events")
	if untrained_heal_events.size() != 1 or untrained_heal_events[0].has("requested"):
		_fail("untrained heal projection exposed requested or applied amounts")
		return
	for _tick in range(20):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed during AL_HEAL recovery")
			return
	var recovered_status: Dictionary = core.call("combat_status", source_id)
	if core.call("current_tick") != 22 or not recovered_status.get("cast", {}).is_empty() or recovered_status.get("recovery_remaining_ticks") != 0:
		_fail("AL_HEAL actor recovery should clear after 20 combat ticks")
		return

	var blocked_los := los.duplicate()
	for index in range(0, blocked_los.size(), 3):
		if blocked_los[index] == source_id and blocked_los[index + 1] == int(ids_by_role["training_enemy"]):
			blocked_los[index + 2] = 1
	if not core.call("queue_skill", source_id, int(ids_by_role["training_enemy"]), "magic_bolt"):
		_fail("hostile skill should enter the shared request queue")
		return
	if core.call("advance_combat_tick", blocked_los) != 23:
		_fail("blocked-LOS combat tick should advance")
		return
	var blocked_rejections: Array = core.call("diagnostic_combat_rejections")
	if blocked_rejections.size() != 1 or blocked_rejections[0].get("reason") != "line_of_sight_blocked":
		_fail("combat bridge should pass an explicit blocked LOS to core rules")
		return

	all_positions[4] = Vector3(20.0, 0.0, 0.0)
	if not core.call("commit_demo_positions", all_positions):
		_fail("far training target position should commit")
		return
	if not core.call("queue_skill", source_id, int(ids_by_role["training_enemy"]), "magic_bolt"):
		_fail("out-of-range hostile skill should enter the shared request queue")
		return
	if core.call("advance_combat_tick", los) != 24:
		_fail("out-of-range combat tick should advance")
		return
	var range_rejections: Array = core.call("diagnostic_combat_rejections")
	if range_rejections.size() != 1 or range_rejections[0].get("reason") != "out_of_range":
		_fail("combat bridge should pass synced positions to core range rules")
		return

	if core.call("advance_sense_stage") != "life_sense":
		_fail("sense unlock should advance to LifeSense")
		return
	var life_view: Dictionary = core.call("perception_view")
	tank_view = _entity(life_view, "tank")
	if tank_view.get("health_mode") != "percentage" or _has_numeric_hp(tank_view):
		_fail("LifeSense should show only a percentage")
		return
	if core.call("advance_sense_stage") != "precise":
		_fail("second sense unlock should enter Precise")
		return
	var precise_view: Dictionary = core.call("perception_view")
	tank_view = _entity(precise_view, "tank")
	if tank_view.get("health_mode") != "exact" or not tank_view.has("current_hp") or tank_view.get("maximum_hp") != 180 or int(tank_view.get("current_hp", 0)) <= 0 or int(tank_view.get("current_hp", 0)) > 180:
		_fail("Precise should restore exact HP observation")
		return

	all_positions[4] = Vector3(4.0, 0.0, 2.0)
	if not core.call("commit_demo_positions", all_positions):
		_fail("training positions should be restored before status/threat checks")
		return
	core.call("reset_training")
	if not core.call("set_perception_axis", "hp", "precise"):
		_fail("HP precision used by the following training checks should be set explicitly after reset")
		return
	if not core.call("queue_skill", source_id, source_id, "barrier") or not core.call("queue_skill", target_id, target_id, "barrier") or core.call("advance_combat_tick", los) != 25:
		_fail("barrier should use the normal skill path for self and target")
		return
	var self_statuses: Array = core.call("perception_view").get("self_statuses", [])
	if self_statuses.size() != 1 or self_statuses[0].get("id") != "barrier" or self_statuses[0].get("remaining_shield") != 60:
		_fail("self status projection should include the barrier and its remaining shield")
		return
	for _hit in range(4):
		if not core.call("queue_practice_damage"):
			_fail("training damage should be accepted for the shield check")
			return
	if not core.call("queue_practice_poison") or core.call("advance_combat_tick", los) != 26:
		_fail("debug damage and poison should enter the explicit training command path")
		return
	var status_view: Dictionary = core.call("perception_view")
	tank_view = _entity(status_view, "tank")
	var shield_events: Array = core.call("observed_events")
	if shield_events.size() != 4 or tank_view.get("current_hp") != 180:
		_fail("the training damage should be absorbed by the barrier before reaching HP")
		return
	for event in shield_events:
		if event.get("kind") != "damage" or event.get("effective") != 0:
			_fail("fully absorbed damage should report zero HP damage")
			return
	if not tank_view.get("status_present", false) or tank_view.has("status_id") or tank_view.has("remaining_ticks") or tank_view.has("remaining_shield") or tank_view.has("stacks"):
		_fail("other entity status projection must expose presence only")
		return
	if tank_view.has("statuses"):
		_fail("untrained status perception must omit status metadata fields entirely")
		return
	if not core.call("set_perception_axis", "statuses", "basic"):
		_fail("status perception should be independently unlockable")
		return
	status_view = core.call("perception_view")
	tank_view = _entity(status_view, "tank")
	var basic_statuses: Array = tank_view.get("statuses", [])
	if basic_statuses.size() != 1 or basic_statuses[0].get("id") != "poison" or basic_statuses[0].get("display_name") != "毒" or basic_statuses[0].get("classification") != "harmful" or basic_statuses[0].has("description") or basic_statuses[0].has("remaining_ticks") or basic_statuses[0].has("stacks") or basic_statuses[0].has("remaining_shield"):
		_fail("basic status rows should contain only ID, short name, and classification")
		return
	if not core.call("set_perception_axis", "statuses", "precise"):
		_fail("status perception should advance independently to precise")
		return
	var precise_statuses: Array = _entity(core.call("perception_view"), "tank").get("statuses", [])
	if precise_statuses.size() != 1 or not precise_statuses[0].has("remaining_ticks") or precise_statuses[0].get("stacks") != 1:
		_fail("precise status rows should expose current duration and stack details")
		return
	core.call("reset_perception_axis", "statuses")
	if not core.call("set_perception_axis", "threat", "basic"):
		_fail("threat perception should be independently unlockable")
		return
	var basic_ranks: Array = _entity(core.call("perception_view"), "training_enemy").get("threat_ranks", [])
	if basic_ranks.is_empty() or basic_ranks[0].has("threat"):
		_fail("basic threat perception should expose ranks without numeric values")
		return
	if not core.call("set_perception_axis", "threat", "precise"):
		_fail("threat perception should advance independently to precise")
		return
	var precise_ranks: Array = _entity(core.call("perception_view"), "training_enemy").get("threat_ranks", [])
	if precise_ranks.is_empty() or not precise_ranks[0].has("threat"):
		_fail("precise threat perception should expose the authorized values")
		return
	core.call("reset_perception_axis", "threat")
	if _entity(status_view, "training_enemy").get("threat_target_role") != "tank":
		_fail("enemy target result should follow the threat engagement")
		return
	for _tick in range(18):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before the cleanse acceptance check")
			return
	if not core.call("queue_skill", source_id, target_id, "cleanse") or core.call("advance_combat_tick", los) != 45:
		_fail("cleanse should use the regular skill request path")
		return
	status_view = core.call("perception_view")
	if _entity(status_view, "tank").get("status_present", true):
		_fail("cleanse should remove the training poison")
		return
	self_statuses = status_view.get("self_statuses", [])
	if self_statuses.size() != 1 or self_statuses[0].get("remaining_shield") != 60:
		_fail("other entity cleanse must not hide the player's own barrier details")
		return
	for _tick in range(19):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before the healing threat check")
			return
	if not core.call("queue_practice_damage") or not core.call("queue_skill", source_id, target_id, "quick_heal") or core.call("advance_combat_tick", los) != 65:
		_fail("healing during an enemy engagement should use common damage and threat paths")
		return
	if _entity(core.call("perception_view"), "training_enemy").get("threat_target_role") != "player":
		_fail("effective healing should add the healer to this enemy's target choices")
		return
	if not core.call("queue_skill", int(ids_by_role["tank"]), int(ids_by_role["training_enemy"]), "taunt") or core.call("advance_combat_tick", los) != 66:
		_fail("tank taunt should run through its regular skill request")
		return
	if _entity(core.call("perception_view"), "training_enemy").get("threat_target_role") != "tank":
		_fail("taunt should reclaim the threat-selected target")
		return
	for _tick in range(18):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before MP restoration")
			return
	if not core.call("queue_skill", source_id, source_id, "meditation") or core.call("advance_combat_tick", los) != 85:
		_fail("meditation should use the regular MP restoration skill")
		return
	var restored_mp_view := _entity(core.call("perception_view"), "player")
	var restored_mp_status: Dictionary = core.call("combat_status", source_id)
	if restored_mp_view.get("current_mp") != restored_mp_status.get("current_mp") or restored_mp_view.get("maximum_mp") != restored_mp_status.get("maximum_mp"):
		_fail("MP restoration should read back through the owner's observation")
		return
	for _tick in range(19):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before the HoT acceptance check")
			return
	if not core.call("queue_skill", source_id, target_id, "regen") or core.call("advance_combat_tick", los) != 105:
		_fail("HoT should apply through the normal skill path")
		return
	for _tick in range(18):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before the HoT pulse")
			return
	if not core.call("queue_practice_damage") or core.call("advance_combat_tick", los) != 124:
		_fail("training damage should leave the HoT target wounded before its pulse")
		return
	if not core.call("queue_skill", source_id, int(ids_by_role["training_enemy"]), "poison") or core.call("advance_combat_tick", los) != 125:
		_fail("HoT period should pulse at its configured tick")
		return
	var hot_events: Array = core.call("observed_events")
	if hot_events.size() != 1 or hot_events[0].get("kind") != "heal" or hot_events[0].get("effective") != 5:
		_fail("HoT should resolve through the common healing projection")
		return
	for _tick in range(9):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed while poison was casting")
			return
	if core.call("advance_combat_tick", los) != 135:
		_fail("poison cast should complete on its configured tick")
		return
	var poison_view: Dictionary = core.call("perception_view")
	enemy_view = _entity(poison_view, "training_enemy")
	if not enemy_view.get("status_present", false) or enemy_view.has("status_id") or poison_view.get("self_statuses", []).is_empty():
		_fail("DoT presence and self-only detail projection should remain separate")
		return
	for _tick in range(19):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed before the DoT pulse")
			return
	if core.call("advance_combat_tick", los) != 155:
		_fail("DoT period should pulse at its configured tick")
		return
	var dot_events: Array = core.call("observed_events")
	if dot_events.size() != 1 or dot_events[0].get("kind") != "damage" or dot_events[0].get("effective") != 4:
		_fail("DoT should use the common observer-safe damage projection")
		return

	core.call("reset_training")
	if not core.call("start_combat_session"):
		_fail("demo roster should start an explicit combat session")
		return
	if not core.call("combat_report").is_empty():
		_fail("active combat must not expose a detailed report")
		return
	for _hit in range(12):
		if not core.call("queue_practice_damage"):
			_fail("training damage should queue for the KO acceptance check")
			return
	if core.call("advance_combat_tick", los) != 156:
		_fail("practice damage should KO the tank through the common combat path")
		return
	var ko_view: Dictionary = core.call("perception_view")
	var tank_ko: bool = not _entity(ko_view, "tank").get("alive", true)
	var active_after_ko: Dictionary = core.call("combat_session_summary")
	var report_after_ko: Dictionary = core.call("combat_report")
	if not tank_ko or not active_after_ko.get("active", false) or not report_after_ko.is_empty():
		_fail("KO should remain targetable while the session exposes only its active summary (alive=%s summary=%s report=%s)" % [str(not tank_ko), str(active_after_ko), str(report_after_ko)])
		return
	var ko_events: Array = core.call("diagnostic_combat_events")
	var ko_transition_count := 0
	var tank_ko_transition_found := false
	for event in ko_events:
		if event is Dictionary and event.get("kind") == "knocked_out":
			ko_transition_count += 1
			tank_ko_transition_found = int(event.get("actor", -1)) == target_id
	if ko_transition_count != 1 or not tank_ko_transition_found:
		_fail("a single KO transition should be visible in the combat event stream (events=%s)" % str(ko_events))
		return
	if not core.call("queue_skill", source_id, target_id, "resurrection") or core.call("advance_combat_tick", los) != 157:
		_fail("Resurrection should start through the normal cast request path")
		return
	for _tick in range(60):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed during the Resurrection cast")
			return
	if not _entity(core.call("perception_view"), "tank").get("alive", false):
		_fail("Resurrection should restore the tank through the core effect path")
		return
	if not core.call("combat_report").is_empty():
		_fail("the detailed report must stay hidden until combat ends")
		return
	var revive_events: Array = core.call("diagnostic_combat_events")
	var saw_revive := false
	for event in revive_events:
		if event.get("kind") == "revived" and event.get("source") == source_id and event.get("target") == target_id:
			saw_revive = true
	if not saw_revive:
		_fail("successful Resurrection should emit one core revive event")
		return
	if not core.call("request_combat_retreat") or core.call("advance_combat_tick", los) != 218:
		_fail("explicit retreat should complete the training encounter on the next tick")
		return
	var combat_report: Dictionary = core.call("combat_report")
	if combat_report.get("outcome") != "retreat" or combat_report.get("duration_ticks") != 63:
		_fail("completed report should expose the retreat result and exact 20Hz duration")
		return
	var healer_report := _actor_report(combat_report, source_id)
	var tank_report := _actor_report(combat_report, target_id)
	var enemy_report := _actor_report(combat_report, int(ids_by_role["training_enemy"]))
	if healer_report.get("faction") != "ally" or healer_report.get("display_name") != "自分" or not healer_report.get("is_player", false):
		_fail("ended report should retain the player's ID-based identity and faction")
		return
	if tank_report.get("faction") != "ally" or tank_report.get("display_name") != "Tank" or tank_report.get("is_player", false):
		_fail("ended report should retain ally identity independently of current selection")
		return
	if enemy_report.get("faction") != "enemy" or enemy_report.get("display_name") != "訓練敵" or enemy_report.get("is_player", true):
		_fail("ended report should retain enemy identity independently of current world projection")
		return
	for actor_report in combat_report.get("actors", []):
		if actor_report.has("current_hp") or actor_report.has("current_mp") or actor_report.has("threat"):
			_fail("completed statistics must not expose current hidden combat state")
			return
	if healer_report.get("mana_spent") != 30 or healer_report.get("revives") != 1:
		_fail("report should attribute successful revive cost and count to its caster")
		return
	if tank_report.get("knockouts") != 1 or tank_report.get("mana_restored") != 0:
		_fail("report should count one KO and avoid calling a reduction from full MP a restoration")
		return
	core.call("reset_training")
	if not core.call("combat_report").is_empty() or not core.call("combat_session_summary").is_empty():
		_fail("practice reset should clear the completed report and session")
		return
	var tank_id: int = int(ids_by_role["tank"])
	var enemy_id: int = int(ids_by_role["training_enemy"])
	if not core.call("queue_skill", tank_id, enemy_id, "magic_bolt") or core.call("advance_combat_tick", los) < 0:
		_fail("NPC cast projection fixture should start through the normal request path")
		return
	var diagnostic_cast_found := false
	for event in core.call("diagnostic_combat_events"):
		if event is Dictionary and event.get("kind") == "cast_started" and int(event.get("actor", -1)) == tank_id and event.has("completes_at_tick"):
			diagnostic_cast_found = true
	var public_cast_found := false
	for event in core.call("combat_events"):
		if event is Dictionary and event.get("kind") == "cast_started" and int(event.get("actor", -1)) == tank_id:
			public_cast_found = true
			if event.has("completes_at_tick") or event.has("reason") or event.has("skill_id") or event.has("target"):
				_fail("normal NPC cast event should expose only a minimal public start signal")
				return
	if not diagnostic_cast_found or not public_cast_found:
		_fail("NPC cast must be inspectable in explicit diagnostics and minimally visible in game feedback")
		return
	if not core.call("queue_skill", tank_id, enemy_id, "magic_bolt") or core.call("advance_combat_tick", los) < 0:
		_fail("NPC rejection projection fixture should advance while its cast is active")
		return
	var npc_rejection_found := false
	for rejected in core.call("diagnostic_combat_rejections"):
		if rejected is Dictionary and int(rejected.get("actor", -1)) == tank_id and rejected.get("reason") == "already_casting":
			npc_rejection_found = true
	if not npc_rejection_found or not core.call("combat_rejections").is_empty():
		_fail("NPC rejection reason should remain diagnostic and be absent from player feedback")
		return
	core.call("reset_training")
	if not core.call("queue_skill", enemy_id, source_id, "enemy_sweep") or core.call("advance_combat_tick", los) < 0:
		_fail("the training enemy area cast should start through the normal request path")
		return
	var shape_telegraphs: Array = core.call("perceived_telegraphs")
	if shape_telegraphs.size() != 1 or shape_telegraphs[0].get("shape") != "cone" or shape_telegraphs[0].has("remaining_ticks") or shape_telegraphs[0].has("impact_tick") or shape_telegraphs[0].has("skill_name") or shape_telegraphs[0].has("base_damage"):
		_fail("untrained telegraph projection should include only the active shape")
		return
	var opaque_telegraph_id: int = shape_telegraphs[0].get("id", -1)
	if opaque_telegraph_id < 0 or core.call("perceived_telegraphs")[0].get("id") != opaque_telegraph_id:
		_fail("active telegraph IDs should remain stable across reads without exposing core ticks")
		return
	if not core.call("set_perception_axis", "telegraph", "basic"):
		_fail("telegraph timing should be independently unlockable")
		return
	var timed_telegraphs: Array = core.call("perceived_telegraphs")
	if timed_telegraphs.size() != 1 or timed_telegraphs[0].get("id") != opaque_telegraph_id or not timed_telegraphs[0].has("remaining_ticks") or not timed_telegraphs[0].has("impact_tick") or timed_telegraphs[0].has("skill_name") or timed_telegraphs[0].has("base_damage"):
		_fail("basic telegraph projection should add timing without attack details")
		return
	if not core.call("set_perception_axis", "telegraph", "precise"):
		_fail("telegraph perception should advance independently to precise")
		return
	var precise_telegraphs: Array = core.call("perceived_telegraphs")
	if precise_telegraphs.size() != 1 or precise_telegraphs[0].get("id") != opaque_telegraph_id or precise_telegraphs[0].get("base_damage") != 24 or str(precise_telegraphs[0].get("skill_name", "")).is_empty():
		_fail("precise telegraph projection should add the content-defined base attack details")
		return
	if not core.call("queue_cancel_cast", enemy_id) or core.call("advance_combat_tick", los) < 0 or not core.call("perceived_telegraphs").is_empty():
		_fail("cancelled area casts should remove their active telegraph projection")
		return
	var target_core: Object = ClassDB.instantiate(&"HealerCore")
	if target_core == null or not target_core.call("initialize_demo"):
		_fail("a separate core should initialize the F5 fallback target check")
		return
	var target_roster: Array = target_core.call("demo_entities")
	var fallback_enemy_id := -1
	for entity in target_roster:
		if entity is Dictionary and entity.get("role") == "training_enemy":
			fallback_enemy_id = int(entity.get("id", -1))
	if fallback_enemy_id < 0 or not target_core.call("attack_selected_or_training", -1) or int(target_core.call("party_state").get("target_id", -1)) != fallback_enemy_id:
		_fail("an absent selection should keep the existing training-enemy fallback")
		return
	target_core.call("reset_training")
	if target_core.call("attack_selected_or_training", 999999) or not target_core.call("combat_session_summary").is_empty():
		_fail("an explicitly invalid target must be rejected without attacking the training enemy")
		return
	var normal_attack_core: Object = ClassDB.instantiate(&"HealerCore")
	if normal_attack_core == null or not normal_attack_core.call("initialize_demo"):
		_fail("the normal attack projection fixture should initialize")
		return
	var normal_attack_roster: Array = normal_attack_core.call("demo_entities")
	var normal_attack_player_id := -1
	var normal_attack_enemy_id := -1
	for entity in normal_attack_roster:
		if entity is Dictionary:
			if entity.get("role") == "player":
				normal_attack_player_id = int(entity.get("id", -1))
			elif entity.get("role") == "training_enemy":
				normal_attack_enemy_id = int(entity.get("id", -1))
	if normal_attack_player_id < 0 or normal_attack_enemy_id < 0 or not normal_attack_core.call("start_combat_session"):
		_fail("the normal attack projection fixture should start a regular combat session")
		return
	if not normal_attack_core.call("queue_normal_attack", normal_attack_player_id, normal_attack_enemy_id) or normal_attack_core.call("advance_combat_tick", _clear_los(normal_attack_roster)) < 0:
		_fail("an explicit player normal attack should run through the Godot bridge")
		return
	var normal_attack_feedback: Array = normal_attack_core.call("consume_combat_feedback")
	var found_normal_attack_feedback := false
	for event in normal_attack_feedback:
		if event is Dictionary and event.get("kind") == "normal_attack" and not str(event.get("attack_kind", "")).is_empty():
			found_normal_attack_feedback = true
	if not found_normal_attack_feedback:
		_fail("normal attack kind should reach the ordinary combat feedback projection")
		return
	var ruwach_core: Object = ClassDB.instantiate(&"HealerCore")
	if ruwach_core == null or not ruwach_core.call("initialize_demo") or not ruwach_core.call("enable_practice_fixture_access"):
		_fail("Ruwach practice fixture should initialize through the existing bridge")
		return
	var ruwach_roster: Array = ruwach_core.call("demo_entities")
	var ruwach_player_id := -1
	for entity in ruwach_roster:
		if entity is Dictionary and entity.get("role") == "player":
			ruwach_player_id = int(entity.get("id", -1))
	if ruwach_player_id < 0 or not ruwach_core.call("queue_skill_at_rank", ruwach_player_id, ruwach_player_id, "al_ruwach", 1) or ruwach_core.call("advance_combat_tick", PackedInt64Array()) != 1:
		_fail("Ruwach should apply from the Godot bridge without cast or LOS input")
		return
	var ruwach_view: Dictionary = ruwach_core.call("perception_view")
	var found_ruwach_status := false
	for projected_status in ruwach_view.get("self_statuses", []):
		if projected_status is Dictionary and projected_status.get("id") == "al_ruwach" and projected_status.get("remaining_ticks") == 200 and projected_status.get("stacks") == 1:
			found_ruwach_status = true
	if not found_ruwach_status or ruwach_core.call("combat_status", ruwach_player_id).get("current_mp") != 90:
		_fail("Ruwach aura duration, single stack, and 10 SP should reach the ordinary Godot projection")
		return

	print("GODOT_EXTENSION_OK demo_entities=5 player_presentations=14 holy_light+ruwach_rank_projection=true ruwach=instant+status+SP=true skill_rank_projection+rejection=true presentation=true projection=independent-tiers+events+telegraphs normal_attack=player-request+kind-feedback diagnostics=explicit cast+rejection=true status=HoT+DoT+shield+cleanse ko+revive+session_report=true mp=true threat=heal+taunt")
	quit(0)


func _clear_los(roster: Array) -> PackedInt64Array:
	var results := PackedInt64Array()
	for source in roster:
		for target in roster:
			if source["id"] == target["id"]:
				continue
			results.append(int(source["id"]))
			results.append(int(target["id"]))
			results.append(0)
	return results


func _entity(view: Dictionary, role: String) -> Dictionary:
	for entity in view.get("entities", []):
		if entity is Dictionary and entity.get("role") == role:
			return entity
	return {}


func _has_numeric_hp(entity: Dictionary) -> bool:
	return entity.has("current_hp") or entity.has("maximum_hp")


func _actor_report(report: Dictionary, actor_id: int) -> Dictionary:
	for actor in report.get("actors", []):
		if actor is Dictionary and actor.get("actor_id") == actor_id:
			return actor
	return {}


func _write_routine_file(path: String, contents: String) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(contents)
	file.close()
	return true


func _fail(message: String) -> void:
	push_error("GODOT_EXTENSION_FAILED: " + message)
	quit(1)
