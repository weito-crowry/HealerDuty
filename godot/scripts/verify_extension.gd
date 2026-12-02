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
		_fail("demo core and shared content could not be initialized")
		return
	if core.has_method("current_hp") or core.has_method("maximum_hp") or core.has_method("status_text"):
		_fail("legacy exact-HP/status API is still exposed")
		return
	if not core.has_method("party_entities") or not core.has_method("commit_party_positions") or not core.has_method("party_positions") or not core.has_method("evaluate_target_space"):
		_fail("Phase 2 roster/position/space bridge is missing")
		return

	var roster: Array = core.call("party_entities")
	if roster.size() != 4:
		_fail("demo roster should contain four roles")
		return
	var ids_by_role := {}
	var unique_ids := {}
	for member in roster:
		if not member is Dictionary or not member.has("role") or not member.has("id"):
			_fail("roster entries must carry role and entity ID")
			return
		ids_by_role[member["role"]] = member["id"]
		unique_ids[member["id"]] = true
	if ids_by_role.size() != 4 or unique_ids.size() != 4:
		_fail("party role mapping must be complete with unique IDs")
		return
	for role in ["player", "tank", "melee_dps", "magic_dps"]:
		if not ids_by_role.has(role):
			_fail("party role mapping is missing %s" % role)
			return

	var synced_positions := PackedVector3Array([
		Vector3(-2.0, 0.0, 1.0),
		Vector3(1.0, 0.0, 0.0),
		Vector3(2.0, 0.0, 1.0),
		Vector3(3.0, 0.0, 2.0),
	])
	if not core.call("commit_party_positions", synced_positions):
		_fail("finite party positions should commit")
		return
	if core.call("party_positions") != synced_positions:
		_fail("party position readback must use core's committed positions")
		return
	var invalid_positions := synced_positions.duplicate()
	invalid_positions[0] = Vector3(INF, 0.0, 0.0)
	if core.call("commit_party_positions", invalid_positions):
		_fail("non-finite Godot position should be rejected")
		return
	if core.call("party_positions") != synced_positions:
		_fail("rejected position batch must not partially change core positions")
		return

	var source_id: int = ids_by_role["player"]
	var target_id: int = ids_by_role["tank"]
	var visible_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 4.0, true)
	if not visible_query.get("within_range", false) or not visible_query.get("line_of_sight_clear", false):
		_fail("clear in-range Godot adapter query should be targetable")
		return
	var blocked_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 4.0, false)
	if not blocked_query.get("within_range", false) or blocked_query.get("can_target", true):
		_fail("blocked Godot adapter query should not be targetable")
		return
	var outside_query: Dictionary = core.call("evaluate_target_space", source_id, target_id, 0.5, true)
	if outside_query.get("within_range", true) or outside_query.get("line_of_sight", "") != "not_queried":
		_fail("out-of-range target should skip line-of-sight evaluation")
		return

	if core.call("current_tick") != 0:
		_fail("new simulation should start at tick zero")
		return

	var initial_view: Dictionary = core.call("perception_view")
	var ally := _ally(initial_view)
	if initial_view.get("sense_level") != "untrained" or ally.get("health_mode") != "qualitative":
		_fail("initial ally view should be qualitative and untrained")
		return
	if _has_numeric_hp(ally):
		_fail("untrained ally view contains numeric HP")
		return

	if not core.call("queue_damage") or core.call("current_tick") != 0:
		_fail("verification damage should queue before unlocking without advancing state")
		return
	if core.call("advance_fixed_tick") != 1:
		_fail("queued damage did not advance one fixed tick")
		return
	ally = _ally(core.call("perception_view"))
	if ally.get("condition") != "wounded" or _has_numeric_hp(ally):
		_fail("untrained damage result should remain qualitative")
		return
	var hidden_damage_events: Array = core.call("observed_events")
	if hidden_damage_events.size() != 1 or hidden_damage_events[0].has("amount"):
		_fail("untrained projected damage event exposed its applied amount")
		return

	if not core.call("queue_heal") or core.call("current_tick") != 1:
		_fail("healing should queue while untrained and wait for the next tick")
		return
	if core.call("advance_fixed_tick") != 2:
		_fail("queued untrained healing did not advance one fixed tick")
		return
	var untrained_heal_events: Array = core.call("observed_events")
	if untrained_heal_events.size() != 1 or untrained_heal_events[0].has("amount"):
		_fail("untrained projected healing event exposed its applied amount")
		return

	if core.call("advance_sense_stage") != "life_sense":
		_fail("first sense unlock should enter LifeSense")
		return
	var life_view: Dictionary = core.call("perception_view")
	ally = _ally(life_view)
	if life_view.get("sense_level") != "life_sense" or ally.get("health_mode") != "percentage":
		_fail("LifeSense should return a percentage view")
		return
	if ally.get("rounded_percent") != 80 or _has_numeric_hp(ally):
		_fail("LifeSense should expose rounded percent and omit current/max")
		return

	if not core.call("queue_heal") or not core.call("queue_heal"):
		_fail("content-defined heal commands could not be queued")
		return
	if core.call("advance_fixed_tick") != 3:
		_fail("LifeSense healing did not advance one fixed tick")
		return
	ally = _ally(core.call("perception_view"))
	if ally.get("rounded_percent") != 100:
		_fail("healing did not clamp the target to maximum HP")
		return
	var life_heal_events: Array = core.call("observed_events")
	if life_heal_events.size() != 1 or life_heal_events[0].has("amount"):
		_fail("LifeSense projected healing event exposed its applied amount")
		return

	if core.call("advance_sense_stage") != "precise":
		_fail("second sense unlock should enter Precise")
		return
	var precise_view: Dictionary = core.call("perception_view")
	ally = _ally(precise_view)
	if ally.get("health_mode") != "exact" or ally.get("current_hp") != 100 or ally.get("maximum_hp") != 100:
		_fail("Precise should expose exact current and maximum HP")
		return

	for _index in range(7):
		if not core.call("queue_damage"):
			_fail("content-defined verification damage could not be queued")
			return
	if core.call("current_tick") != 3:
		_fail("queued damage changed state before its tick")
		return
	if core.call("advance_fixed_tick") != 4:
		_fail("precise damage commands did not advance one fixed tick")
		return
	precise_view = core.call("perception_view")
	ally = _ally(precise_view)
	if ally.get("current_hp") != 0 or ally.get("maximum_hp") != 100:
		_fail("damage did not clamp to zero HP")
		return
	var precise_damage_events: Array = core.call("observed_events")
	if precise_damage_events.size() != 7 or precise_damage_events[-1].get("amount") != 10:
		_fail("precise projected damage events did not include their applied amounts")
		return

	print("GODOT_EXTENSION_OK perception=3-levels queue_tick_clamp=true projected_events=true")
	quit(0)


func _ally(view: Dictionary) -> Dictionary:
	var entities: Array = view.get("entities", [])
	for entity in entities:
		if entity is Dictionary and (entity.get("role") == "tank" or entity.get("role") == "ally"):
			return entity
	return {}


func _has_numeric_hp(entity: Dictionary) -> bool:
	return entity.has("current_hp") or entity.has("maximum_hp")


func _fail(message: String) -> void:
	push_error("GODOT_EXTENSION_FAILED: " + message)
	quit(1)
