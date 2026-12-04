extends SceneTree

const MAX_VERIFICATION_FRAMES := 4800
const REQUIRED_PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]

var verification_finished := false
var failures: Array[String] = []
var test_save_path := ""


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_save")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("save verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_save() -> void:
	print("SAVE_VERIFY_BEGIN")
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
		_fail("normal forest main scene did not initialize")
		_finish(1)
		return
	if not await _wait_for_navigation(main):
		_fail("forest NavigationServer map did not become ready")
		_finish(1)
		return
	var hud := main.get_node("HUD") as CanvasLayer
	var save_controls := hud.get_node("Layout/SaveControls") as Control
	var save_button := save_controls.get_child(0).get_child(0).get_child(0) as Button
	var load_button := save_controls.get_child(0).get_child(0).get_child(1) as Button
	var backup_button := save_controls.get_child(0).get_child(0).get_child(2) as Button
	var save_path_label := save_controls.get_child(0).get_child(1) as Label
	if save_button == null or load_button == null or backup_button == null:
		_fail("main scene save controls are missing")
		_finish(1)
		return
	var application_save_path := ProjectSettings.globalize_path("user://HealerDuty/save.json")
	if not save_path_label.text.contains(application_save_path):
		_fail("normal HUD does not display the application save slot")
		_finish(1)
		return
	if save_button.focus_mode != Control.FOCUS_NONE or load_button.focus_mode != Control.FOCUS_NONE:
		_fail("save controls must not capture normal keyboard focus")
		_finish(1)
		return

	test_save_path = ProjectSettings.globalize_path(
		"user://HealerDuty/phase7ef-verify-%d.json" % OS.get_process_id()
	)
	_remove_test_save_files()
	main.set("_save_slot_path", test_save_path)
	main.call("_apply_party_order", "rest")
	var initial_spawned := false
	for _tick in range(400):
		if await _advance_one_tick(main):
			main.call("_refresh_hud")
			if _live_monster_ids(core).size() >= 8:
				initial_spawned = true
				break
	if not initial_spawned:
		_fail("normal field did not restore its initial eight monsters")
		_finish(1)
		return
	if not bool(core.call("save_allowed")) or not bool(core.call("set_party_order", "rest", -1)):
		_fail("noncombat Rest field did not reach a saveable boundary")
		_finish(1)
		return

	var saved_tick := int(core.call("current_tick"))
	var saved_party: Array = core.call("party_entities")
	var saved_positions: PackedVector3Array = core.call("party_positions")
	var saved_progression: Dictionary = core.call("player_progression")
	var saved_skills: Array = core.call("skill_presentations")
	var saved_tiers: Dictionary = core.call("perception_tiers")
	var saved_actors := _actor_projection_map(core.call("field_actor_projections"))
	if saved_party.size() != REQUIRED_PARTY_ROLES.size() or saved_positions.size() != REQUIRED_PARTY_ROLES.size():
		_fail("initial party did not expose four stable core actors and positions")
		_finish(1)
		return
	for index in REQUIRED_PARTY_ROLES.size():
		if int(saved_party[index].get("character_id", -1)) != index + 1:
			_fail("fixed starter party did not receive stable CharacterId %d" % (index + 1))
			_finish(1)
			return
	# Drive the same signals as the visible HUD buttons. The verifier uses a separate slot.
	hud.save_requested.emit()
	if not FileAccess.file_exists(test_save_path) or not bool(core.call("save_file_exists", test_save_path)):
		_fail("HUD Save action did not create the test slot: %s" % str(core.call("last_error")))
		_finish(1)
		return
	if int(core.call("current_tick")) != saved_tick:
		_fail("saving advanced world time")
		_finish(1)
		return

	# A second save must keep the previous verified snapshot as the explicit backup.
	var player_body := ((main.get("party_nodes") as Dictionary)["player"]) as CharacterBody3D
	player_body.global_position = Vector3.ZERO
	player_body.velocity = Vector3.ZERO
	if not bool(main.call("_commit_demo_positions")):
		_fail("test could not change the adapter position before the second save")
		_finish(1)
		return
	var second_positions: PackedVector3Array = core.call("party_positions")
	hud.save_requested.emit()
	if not bool(core.call("save_backup_exists", test_save_path)) or second_positions[0].distance_to(saved_positions[0]) < 0.5:
		_fail("second HUD Save did not keep the first snapshot as backup")
		_finish(1)
		return

	# Corrupt primary explicitly; a failed ordinary load must leave the current simulation intact.
	var corrupt_file := FileAccess.open(test_save_path, FileAccess.WRITE)
	if corrupt_file == null:
		_fail("could not create the verifier's corrupt primary fixture")
		_finish(1)
		return
	corrupt_file.store_string("{broken-json")
	corrupt_file.close()
	var failed_load_tick := int(core.call("current_tick"))
	var failed_load_positions: PackedVector3Array = core.call("party_positions")
	hud.load_requested.emit()
	var after_failed_load: PackedVector3Array = core.call("party_positions")
	if int(core.call("current_tick")) != failed_load_tick or after_failed_load != failed_load_positions:
		_fail("corrupt primary load changed the current core simulation")
		_finish(1)
		return

	# Explicit backup restore returns the earlier snapshot without advancing time.
	hud.backup_restore_requested.emit()
	if not bool(main.get("_load_sync_pending")):
		_fail("backup restore did not enter the field adapter synchronization step")
		_finish(1)
		return
	for _frame in range(8):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		if not bool(main.get("_load_sync_pending")):
			break
	if bool(main.get("_load_sync_pending")):
		_fail("restored party and NavigationAgent positions did not synchronize")
		_finish(1)
		return

	var restored_positions: PackedVector3Array = core.call("party_positions")
	var restored_party: Array = core.call("party_entities")
	var restored_actors := _actor_projection_map(core.call("field_actor_projections"))
	if int(core.call("current_tick")) != saved_tick or restored_positions != saved_positions:
		_fail("backup load changed tick or failed to restore the saved party positions")
		_finish(1)
		return
	if restored_party.size() != saved_party.size() or core.call("player_progression") != saved_progression:
		_fail("backup load changed party membership or progression/inventory")
		_finish(1)
		return
	for index in restored_party.size():
		if restored_party[index].get("role") != saved_party[index].get("role") or restored_party[index].get("id") != saved_party[index].get("id") or restored_party[index].get("character_id") != saved_party[index].get("character_id"):
			_fail("backup load changed runtime/CharacterId mapping for party member %d" % index)
			_finish(1)
			return
	if core.call("skill_presentations") != saved_skills or core.call("perception_tiers") != saved_tiers or restored_actors != saved_actors:
		_fail("backup load changed skills, perception, monster roster, or actor positions")
		_finish(1)
		return
	if int(main.get("selected_entity_id")) != int(restored_party[0].get("id", -1)):
		_fail("load did not rebuild the player selection and HUD mapping")
		_finish(1)
		return
	if (main.get("actor_nodes_by_id") as Dictionary).size() != restored_actors.size():
		_fail("load did not rebuild a Godot body for each persisted field actor")
		_finish(1)
		return
	if int(core.call("current_tick")) != saved_tick:
		_fail("load advanced time before the first post-load combat tick")
		_finish(1)
		return

	# The restored visible enemy can immediately enter the ordinary selected-target flow.
	var target_id := _first_live_monster(core)
	if target_id < 0:
		_fail("no restored living monster was available for the next battle")
		_finish(1)
		return
	main.set("selected_entity_id", target_id)
	hud.combat_start_requested.emit()
	if not bool(core.call("combat_session_summary").get("active", false)) or bool(core.call("save_allowed")):
		_fail("restored field could not start ordinary combat or remained saveable during combat")
		_finish(1)
		return
	if not save_button.disabled or not load_button.disabled:
		_fail("save and load controls did not disable while combat was active")
		_finish(1)
		return

	for viewport_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = viewport_size
		await process_frame
		var rect := save_controls.get_global_rect()
		if rect.position.x < 0.0 or rect.position.y < 0.0 or rect.end.x > viewport_size.x or rect.end.y > viewport_size.y:
			_fail("save controls exceed viewport bounds at %s" % str(viewport_size))
			_finish(1)
			return

	print("SAVE_VERIFY_PASS tick=%d party=%d field_actors=%d backup_restore=true failed_load_kept_world=true next_battle=true viewports=3" % [saved_tick, restored_party.size(), restored_actors.size()])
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


func _advance_one_tick(main: Node) -> bool:
	var core: Object = main.get("core")
	var previous_tick := int(core.call("current_tick"))
	for _frame in range(4):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		if int(core.call("current_tick")) > previous_tick:
			return true
	return false


func _live_monster_ids(core: Object) -> Array[int]:
	var result: Array[int] = []
	for actor in core.call("field_actor_projections"):
		if actor is Dictionary and str(actor.get("kind", "")) == "monster":
			var entity_id := int(actor.get("id", -1))
			if bool(_entity_by_id(core, entity_id).get("alive", false)):
				result.append(entity_id)
	result.sort()
	return result


func _first_live_monster(core: Object) -> int:
	var ids := _live_monster_ids(core)
	return ids[0] if not ids.is_empty() else -1


func _entity_by_id(core: Object, entity_id: int) -> Dictionary:
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			return entity
	return {}


func _actor_projection_map(actors: Array) -> Dictionary:
	var result := {}
	for actor in actors:
		if actor is Dictionary:
			result[int(actor.get("id", -1))] = actor
	return result


func _remove_test_save_files() -> void:
	if test_save_path.is_empty():
		return
	for path in [test_save_path, test_save_path + ".bak"]:
		if FileAccess.file_exists(path):
			DirAccess.remove_absolute(path)


func _fail(message: String) -> void:
	failures.append(message)
	printerr("SAVE_VERIFY_FAIL %s" % message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	_remove_test_save_files()
	if exit_code == 0:
		print("SAVE_VERIFY_END PASS")
	else:
		printerr("SAVE_VERIFY_END FAIL")
	quit(exit_code)
