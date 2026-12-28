extends SceneTree

const REQUIRED_NPC_ROLES := ["tank", "melee_dps", "magic_dps"]
const NORMAL_MONSTER_KEYS := ["slime", "forest_wolf", "poison_spider", "forest_caster"]
const MAX_FRAMES := 2400

var _finished := false
var _failures: Array[String] = []
var _main: Node


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(MAX_FRAMES):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "8N-D main-scene verification exceeded its finite frame limit")


func _run() -> void:
	print("PHASE8ND_VERIFY_BEGIN")
	(root as Window).size = Vector2i(1280, 720)
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "ordinary main scene could not be loaded")
		return
	_main = packed_scene.instantiate()
	root.add_child(_main)
	var core: Object = _main.get("core")
	if core == null or not bool(_main.get("field_mode")) or bool(_main.get("training_fixture_mode")):
		_finish(1, "verification requires the ordinary non-practice forest field")
		return
	if bool(core.call("is_practice_fixture_mode")):
		_finish(1, "ordinary field unexpectedly enabled practice fixtures")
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

	var active_root := OS.get_environment("HEALER_DUTY_ROUTINES_DIR")
	var campaign_id := str(core.call("campaign_id"))
	if active_root.is_empty() or not _is_campaign_id(campaign_id):
		_finish(1, "isolated routine root or fresh campaign identity is missing")
		return
	var initial_campaign_id := campaign_id
	var npc_ids := _npc_character_ids(core)
	if npc_ids.size() != REQUIRED_NPC_ROLES.size():
		_finish(1, "normal core party did not expose three persistent NPC CharacterIds")
		return
	var unique_character_ids := {}
	for role in REQUIRED_NPC_ROLES:
		var character_id := int(npc_ids.get(role, 0))
		if character_id <= 0 or unique_character_ids.has(character_id):
			_fail("normal NPC CharacterIds must be positive and distinct")
		unique_character_ids[character_id] = true

	var initial_spawn_count := 0
	for _frame in range(540):
		await physics_frame
		initial_spawn_count = _normal_monster_count(core, _main)
		if initial_spawn_count >= 8:
			break
	if initial_spawn_count < 8:
		_fail("normal field did not spawn its eight configured monsters")
	var first_combat: Dictionary = await _exercise_individual_npc_combat(core, _main)
	if not bool(first_combat.get("ok", false)):
		_finish(1, "ordinary field Lua NPC combat did not reach its expected actions: %s" % str(first_combat.get("error", "")))
		return
	var status: Dictionary = core.call("monster_routine_status")
	if int(first_combat.get("routed_peak", 0)) != REQUIRED_NPC_ROLES.size():
		_fail("the three ordinary party NPCs did not each receive an individual Lua route")
	if int(first_combat.get("calls", 0)) <= 0:
		_fail("ordinary main-scene core ticks did not invoke the routine provider")
	if int(status.get("routed_npc_instances", 0)) != 3:
		_fail("the three ordinary party NPCs did not each receive an individual Lua route")
	if int(status.get("calls", 0)) <= 0:
		_fail("ordinary main-scene core ticks did not invoke the routine provider")
	if not status.get("last_tick_failures", []).is_empty():
		_fail("default individual routines reported provider failures: %s" % str(status.get("last_tick_failures")))
	if not str(status.get("last_diagnostic_error", "")).is_empty():
		_fail("default individual routines recorded a manager diagnostic: %s" % str(status.get("last_diagnostic_error")))
	for role in REQUIRED_NPC_ROLES:
		var personal_path := active_root.path_join("npcs").path_join(campaign_id).path_join(str(npc_ids[role]))
		for filename in ["SOUL.md", "MEMORY.md", "profile.toml", "behavior.lua", "growth.lua"]:
			if not FileAccess.file_exists(personal_path.path_join(filename)):
				_fail("first route did not stage %s for %s" % [filename, role])
	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	if bool(core.call("combat_session_summary").get("active", false)):
		_main.call("_retreat_combat_session")
	var returned_to_idle := false
	for _frame in range(360):
		await physics_frame
		if not bool(core.call("combat_session_summary").get("active", false)) and bool(core.call("save_allowed")):
			returned_to_idle = true
			break
	if not returned_to_idle:
		_finish(1, "ordinary test combat did not reach the existing retreat/save boundary")
		return

	# Save/load and v1 migration use only this verifier's isolated user:// directory.
	var save_path := ProjectSettings.globalize_path("user://HealerDuty/phase8nd-verify.json")
	var invalid_path := ProjectSettings.globalize_path("user://HealerDuty/phase8nd-invalid.json")
	DirAccess.make_dir_recursive_absolute(save_path.get_base_dir())
	if not bool(core.call("save_to_path", save_path, "forest")):
		_finish(1, "ordinary field could not write its isolated current-schema snapshot: %s" % str(core.call("last_error")))
		return
	var saved_current_schema := FileAccess.get_file_as_string(save_path)
	var current_schema_root: Variant = JSON.parse_string(saved_current_schema)
	if not current_schema_root is Dictionary or int(current_schema_root.get("schema_version", 0)) != 6:
		_fail("explicit save did not write current schema v6")
	if str(current_schema_root.get("simulation", {}).get("campaign_id", "")) != initial_campaign_id:
		_fail("current-schema save did not preserve the active campaign identity")

	var invalid_json := "{\"schema_version\":999,\"content_version\":\"invalid\"}"
	var invalid_file := FileAccess.open(invalid_path, FileAccess.WRITE)
	if invalid_file == null:
		_finish(1, "could not create isolated invalid-load fixture")
		return
	invalid_file.store_string(invalid_json)
	invalid_file.close()
	var routed_before_failed_load := int(core.call("monster_routine_status").get("routed_npc_instances", 0))
	if bool(core.call("load_from_path", invalid_path, "forest", false)):
		_fail("invalid save was accepted")
	if str(core.call("campaign_id")) != initial_campaign_id:
		_fail("failed load changed the active campaign")
	if int(core.call("monster_routine_status").get("routed_npc_instances", 0)) != routed_before_failed_load:
		_fail("failed load discarded active NPC routine instances")
	if FileAccess.get_file_as_string(invalid_path) != invalid_json:
		_fail("failed load modified the invalid source file")

	var legacy_root: Dictionary = _normalize_legacy_json_numbers(current_schema_root.duplicate(true))
	legacy_root["schema_version"] = 1
	legacy_root["content_version"] = "demo-v1"
	var legacy_simulation: Dictionary = legacy_root["simulation"]
	legacy_simulation.erase("campaign_id")
	var legacy_progression: Dictionary = legacy_simulation["progression"]
	for actor_key in legacy_progression:
		var record: Dictionary = legacy_progression[actor_key]
		var baseline_mnd := 14 if str(record.get("class_id", "")) == "healer" else (12 if str(record.get("class_id", "")) == "mage" else 10)
		var legacy_base_stats: Dictionary = record["base_stats"]
		var legacy_baseline_stats: Dictionary = record["baseline_stats"]
		for stat in legacy_base_stats:
			legacy_base_stats[stat] = int(legacy_base_stats[stat]) + 9
			legacy_baseline_stats[stat] = int(legacy_baseline_stats[stat]) + 9
		record["unspent_stat_points"] = (int(record["base_level"]) - 1) * 3
		var legacy_equipment_bonuses: Dictionary = record["equipment_stat_bonuses"]
		legacy_base_stats["mind"] = baseline_mnd
		legacy_baseline_stats["mind"] = baseline_mnd
		legacy_equipment_bonuses["mind"] = 0
	var legacy_json := JSON.stringify(legacy_root)
	var legacy_records: Array = legacy_progression.values()
	if legacy_records.is_empty():
		_finish(1, "legacy v1 migration fixture has no progression record")
		return
	var first_legacy_record: Dictionary = legacy_records[0]
	if not (first_legacy_record.get("base_stats", {}) as Dictionary).has("mind") or not (first_legacy_record.get("baseline_stats", {}) as Dictionary).has("mind"):
		_finish(1, "legacy v1 migration fixture did not preserve old MND and baseline fields")
		return
	print("PHASE8ND_LEGACY_FIXTURE schema=%d content=%s records=%d mnd_fields=true" % [int(legacy_root.get("schema_version", 0)), str(legacy_root.get("content_version", "")), legacy_records.size()])
	var legacy_path := ProjectSettings.globalize_path("user://HealerDuty/phase8nd-legacy.json")
	var legacy_file := FileAccess.open(legacy_path, FileAccess.WRITE)
	if legacy_file == null:
		_finish(1, "could not create isolated v1 migration fixture")
		return
	legacy_file.store_string(legacy_json)
	legacy_file.close()
	if not bool(core.call("load_from_path", legacy_path, "forest", false)):
		_finish(1, "legacy v1 snapshot could not be loaded: %s" % str(core.call("last_error")))
		return
	var migrated_campaign_id := str(core.call("campaign_id"))
	if not _is_campaign_id(migrated_campaign_id) or migrated_campaign_id == initial_campaign_id:
		_fail("v1 migration did not create a stable identity distinct from this fresh campaign")
	if int(core.call("monster_routine_status").get("routed_npc_instances", 0)) != 0:
		_fail("successful load retained previous individual routine instances")
	if FileAccess.get_file_as_string(legacy_path) != legacy_json:
		_fail("loading v1 implicitly rewrote the original save")
	if not bool(core.call("load_from_path", legacy_path, "forest", false)) or str(core.call("campaign_id")) != migrated_campaign_id:
		_fail("repeated pre-migration v1 load changed its campaign identity")
	if FileAccess.get_file_as_string(legacy_path) != legacy_json:
		_fail("repeated v1 load modified the original save before explicit save")
	if not bool(core.call("save_to_path", legacy_path, "forest")):
		_fail("explicit save after migration failed: %s" % str(core.call("last_error")))
	var migrated_current_schema: Variant = JSON.parse_string(FileAccess.get_file_as_string(legacy_path))
	if not migrated_current_schema is Dictionary or int(migrated_current_schema.get("schema_version", 0)) != 6:
		_fail("explicit post-migration save did not upgrade the snapshot to current schema v6")
	if str(migrated_current_schema.get("simulation", {}).get("campaign_id", "")) != migrated_campaign_id:
		_fail("explicit v1 migration save changed the stable campaign identity")

	# A committed load with a failed Nav synchronization must discard the old manager state
	# and remain frozen until the normal new-game recovery path replaces it.
	_main.set("_save_slot_path", legacy_path)
	_main.set("_load_failure_injection", "sync_position")
	_main.call("_load_from_slot", false)
	core = _main.get("core")
	if core == null or not bool(_main.get("_load_sync_pending")):
		_finish(1, "normal save load did not enter its existing staged spatial synchronization")
		return
	var sync_failure_campaign_id := str(core.call("campaign_id"))
	var sync_failure_tick := int(core.call("current_tick"))
	var sync_failure_seen := false
	for _frame in range(8):
		await physics_frame
		if not str(_main.get("_load_sync_error")).is_empty():
			sync_failure_seen = true
			break
	if not sync_failure_seen or int(core.call("current_tick")) != sync_failure_tick:
		_fail("post-commit position sync failure did not preserve the frozen loaded tick")
	if int(core.call("monster_routine_status").get("routed_npc_instances", 0)) != 0:
		_fail("failed-sync loaded world inherited prior campaign routine instances")
	for _frame in range(3):
		await physics_frame
	if int(core.call("current_tick")) != sync_failure_tick:
		_fail("gameplay tick advanced while the staged field was stopped after sync failure")

	# The normal scene's existing staged-new-game recovery path must allocate a different campaign.
	_main.call("_start_new_game")
	core = _main.get("core")
	if core == null or str(core.call("campaign_id")) == sync_failure_campaign_id:
		_fail("normal staged new-game path reused the failed-sync campaign identity")
	if int(core.call("monster_routine_status").get("routed_npc_instances", 0)) != 0:
		_fail("new campaign inherited prior individual Lua instances")
	var new_game_ready := false
	for _frame in range(360):
		await physics_frame
		if not bool(_main.get("_load_sync_pending")) and _normal_monster_count(core, _main) >= 8:
			new_game_ready = true
			break
	if not new_game_ready:
		_fail("staged new campaign did not finish spatial sync and spawn its normal field")
	var current_status: Dictionary = core.call("monster_routine_status")
	if not current_status.get("last_tick_failures", []).is_empty() or not str(current_status.get("last_diagnostic_error", "")).is_empty():
		_fail("new-campaign individual routing reported an error")

	var new_game_combat: Dictionary = await _exercise_individual_npc_combat(core, _main)
	if not bool(new_game_combat.get("ok", false)):
		_fail("new campaign did not create working individual Lua routines: %s" % str(new_game_combat.get("error", "")))
	var final_status: Dictionary = core.call("monster_routine_status")
	if int(new_game_combat.get("routed_peak", 0)) != REQUIRED_NPC_ROLES.size():
		_fail("new campaign did not route all three NPCs independently")
	if not final_status.get("last_tick_failures", []).is_empty() or not str(final_status.get("last_diagnostic_error", "")).is_empty():
		_fail("normal Lua NPC combat recorded a provider failure or diagnostic")
	print("PHASE8ND_NORMAL_FIELD_OK campaign=%s migrated_campaign=%s routed_npc_instances=%d calls=%d npc_skills=%s monsters=%d renderer_fps=NOT_RUN gui=NOT_RUN os_input=NOT_RUN" % [
		str(core.call("campaign_id")),
		migrated_campaign_id,
		int(final_status.get("routed_npc_instances", 0)),
		int(final_status.get("calls", 0)),
		",".join(PackedStringArray(new_game_combat.get("skills", {}).keys())),
		_normal_monster_count(core, _main),
	])

	if not _failures.is_empty():
		_finish(1, "; ".join(_failures))
		return
	_finish(0, "")
	print("PHASE8ND_VERIFY_OK individual_identity=true v1_migration=true failed_load_atomic=true failed_sync_frozen=true staged_new_campaign=true ordinary_lua_npc_combat=true")


func _npc_character_ids(core: Object) -> Dictionary:
	var result := {}
	for member_value in core.call("party_entities"):
		if not member_value is Dictionary:
			continue
		var role := str(member_value.get("role", ""))
		if role in REQUIRED_NPC_ROLES:
			result[role] = int(member_value.get("character_id", 0))
	return result


func _npc_entity_ids(core: Object) -> Array[int]:
	var result: Array[int] = []
	for member_value in core.call("party_entities"):
		if not member_value is Dictionary:
			continue
		if str(member_value.get("role", "")) in REQUIRED_NPC_ROLES:
			result.append(int(member_value.get("id", -1)))
	return result


func _find_monster(core: Object, main: Node, wanted: String) -> Dictionary:
	for projection_value in core.call("field_actor_projections"):
		if not projection_value is Dictionary or str(projection_value.get("kind", "")) != "monster":
			continue
		if str(projection_value.get("appearance_key", "")) != wanted:
			continue
		var actor_id := int(projection_value.get("id", -1))
		if (main.get("actor_nodes_by_id") as Dictionary).has(actor_id):
			return projection_value
	return {}


func _place_party_near_target(main: Node, center: Vector3) -> void:
	var party_nodes: Dictionary = main.get("party_nodes")
	party_nodes["player"].global_position = center + Vector3(0.0, 0.0, 2.3)
	party_nodes["tank"].global_position = center + Vector3(0.0, 0.0, 1.1)
	party_nodes["melee_dps"].global_position = center + Vector3(-1.1, 0.0, 0.0)
	party_nodes["magic_dps"].global_position = center + Vector3(1.1, 0.0, 0.0)


func _exercise_individual_npc_combat(core: Object, main: Node) -> Dictionary:
	var target := _find_monster(core, main, "slime")
	if target.is_empty():
		return {"ok": false, "error": "normal field has no core-projected slime"}
	var target_id := int(target.get("id", -1))
	var bodies: Dictionary = main.get("actor_nodes_by_id")
	var target_body := bodies.get(target_id) as CharacterBody3D
	if target_body == null:
		return {"ok": false, "error": "projected slime has no normal field body"}
	_place_party_near_target(main, target_body.global_position)
	if not bool(main.call("_commit_demo_positions")):
		return {"ok": false, "error": "normal party positions did not commit"}
	main.call("_select_entity", target_id)
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		return {"ok": false, "error": "normal combat session did not start"}

	var npc_entity_ids := _npc_entity_ids(core)
	var observed_skills := {}
	var routed_peak := 0
	var calls_peak := 0
	for _frame in range(360):
		await physics_frame
		var status: Dictionary = core.call("monster_routine_status")
		routed_peak = maxi(routed_peak, int(status.get("routed_npc_instances", 0)))
		calls_peak = maxi(calls_peak, int(status.get("calls", 0)))
		for event_value in core.call("diagnostic_combat_events"):
			if not event_value is Dictionary:
				continue
			var source_id := int(event_value.get("actor", -1))
			if source_id in npc_entity_ids and str(event_value.get("kind", "")) in ["cast_started", "cast_completed"]:
				observed_skills[str(event_value.get("skill_id", "unknown"))] = true
		if routed_peak == REQUIRED_NPC_ROLES.size() and not observed_skills.is_empty():
			break
	var final_status: Dictionary = core.call("monster_routine_status")
	var success := routed_peak == REQUIRED_NPC_ROLES.size() and not observed_skills.is_empty()
	return {
		"ok": success,
		"error": "routed_peak=%d npc_skills=%s" % [routed_peak, ",".join(PackedStringArray(observed_skills.keys()))],
		"routed_peak": routed_peak,
		"calls": calls_peak,
		"skills": observed_skills,
		"failures": final_status.get("last_tick_failures", []),
		"diagnostic": final_status.get("last_diagnostic_error", ""),
	}


func _normal_monster_count(core: Object, main: Node) -> int:
	var known_ids := {}
	for projection_value in core.call("field_actor_projections"):
		if not projection_value is Dictionary or str(projection_value.get("kind", "")) != "monster":
			continue
		if str(projection_value.get("appearance_key", "")) in NORMAL_MONSTER_KEYS:
			known_ids[int(projection_value.get("id", -1))] = true
	var body_nodes: Dictionary = main.get("actor_nodes_by_id")
	var count := 0
	for actor_id in known_ids:
		if body_nodes.has(actor_id) and is_instance_valid(body_nodes[actor_id]):
			count += 1
	return count


func _is_campaign_id(value: String) -> bool:
	return value.length() == 32 and value.is_valid_hex_number(false) and value == value.to_lower()


func _normalize_legacy_json_numbers(value: Variant) -> Variant:
	if value is Dictionary:
		var normalized: Dictionary = {}
		for key in value:
			normalized[key] = _normalize_legacy_json_numbers(value[key])
		return normalized
	if value is Array:
		var normalized: Array = []
		for item in value:
			normalized.append(_normalize_legacy_json_numbers(item))
		return normalized
	if typeof(value) == TYPE_FLOAT:
		var rounded: float = round(float(value))
		if absf(value - rounded) < 0.000001 and absf(rounded) < 9007199254740992.0:
			return int(rounded)
	return value


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("PHASE8ND_FAIL: " + message)


func _finish(exit_code: int, message: String) -> void:
	if _finished:
		return
	_finished = true
	if not message.is_empty():
		push_error("PHASE8ND_ERROR: " + message)
	if _main != null and is_instance_valid(_main):
		_main.queue_free()
		_main = null
		await process_frame
	quit(exit_code)
