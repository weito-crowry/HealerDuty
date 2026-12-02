extends SceneTree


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

	var core: Object = ClassDB.instantiate(&"HealerCore")
	if core == null or not core.call("initialize_demo"):
		_fail("demo core and typed content could not be initialized")
		return
	if core.has_method("current_hp") or core.has_method("maximum_hp") or core.has_method("raw_snapshot"):
		_fail("raw HP/world snapshot API is exposed to Godot")
		return
	for method in ["party_entities", "demo_entities", "commit_demo_positions", "demo_positions", "queue_skill", "advance_combat_tick", "combat_status"]:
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

	if not core.call("queue_practice_damage") or core.call("advance_combat_tick", los) != 1:
		_fail("explicit practice damage should be applied on the combat tick")
		return
	tank_view = _entity(core.call("perception_view"), "tank")
	if tank_view.get("condition") != "wounded" or _has_numeric_hp(tank_view):
		_fail("diagnostic damage should respect observer HP projection")
		return
	var hidden_damage_events: Array = core.call("observed_events")
	if hidden_damage_events.size() != 1 or hidden_damage_events[0].has("effective"):
		_fail("untrained projected damage event exposed its amount")
		return

	if not core.call("queue_skill", source_id, target_id, "basic_heal") or core.call("advance_combat_tick", los) != 2:
		_fail("basic heal should queue through the common combat request path")
		return
	var cast_status: Dictionary = core.call("combat_status", source_id)
	if cast_status.get("cast", {}).get("completes_at_tick") != 22 or cast_status.get("current_mp") != 100:
		_fail("cast start should expose progress but defer MP consumption")
		return
	for _tick in range(19):
		if core.call("advance_combat_tick", los) < 0:
			_fail("combat tick failed during cast")
			return
	var status_at_tick_21: Dictionary = core.call("combat_status", source_id)
	if core.call("current_tick") != 21 or status_at_tick_21.get("cast", {}).is_empty():
		_fail("cast should remain active until its completion tick")
		return
	if core.call("advance_combat_tick", los) != 22:
		_fail("cast completion tick did not advance")
		return
	var after_heal_view: Dictionary = core.call("perception_view")
	tank_view = _entity(after_heal_view, "tank")
	if _has_numeric_hp(tank_view) or tank_view.get("condition") != "healthy":
		_fail("untrained healing must work without exposing exact HP")
		return
	if _entity(after_heal_view, "player").get("current_mp") != 92:
		_fail("successful cast should consume configured MP")
		return
	var untrained_heal_events: Array = core.call("observed_events")
	if untrained_heal_events.size() != 1 or untrained_heal_events[0].has("requested"):
		_fail("untrained heal projection exposed requested or applied amounts")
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
	var blocked_rejections: Array = core.call("combat_rejections")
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
	var range_rejections: Array = core.call("combat_rejections")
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
	if tank_view.get("health_mode") != "exact" or tank_view.get("current_hp") != 80 or tank_view.get("maximum_hp") != 100:
		_fail("Precise should restore exact HP observation")
		return

	print("GODOT_EXTENSION_OK demo_entities=5 logical_tick=20Hz cast+MP=true self_mp=true other_mp_hidden=true projection=true")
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


func _fail(message: String) -> void:
	push_error("GODOT_EXTENSION_FAILED: " + message)
	quit(1)
