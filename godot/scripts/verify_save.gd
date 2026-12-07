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
	main.get_node("PauseCoordinator").set_physics_process(false)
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
	var rescue_button := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton") as Button
	var rescue_reason := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueReason") as Label
	hud.close_open_dock()
	var pause_menu := hud.get_node("Layout/PauseMenu") as Control
	var save_actions := pause_menu.get_node("Panel/Pages/Main/Actions") as GridContainer
	var save_button := save_actions.get_node("SaveButton") as Button
	var load_button := save_actions.get_node("LoadButton") as Button
	var backup_button := save_actions.get_node("BackupButton") as Button
	var new_game_button := save_actions.get_node("NewGameButton") as Button
	var save_path_label := pause_menu.get_node("Panel/Pages/Main/SavePath") as Label
	if save_button == null or load_button == null or backup_button == null:
		_fail("pause menu save controls are missing")
		_finish(1)
		return
	var application_save_path := ProjectSettings.globalize_path("user://HealerDuty/save.json")
	if not save_path_label.text.contains(application_save_path) or save_path_label.is_visible_in_tree():
		_fail("save path should be stored in the manager menu and hidden during field play")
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
	main.set("performance_diagnostics_enabled", true)
	var idle_callback_usec: Array[int] = []
	for _frame in range(90):
		var callback_started_usec := Time.get_ticks_usec()
		main.call("_physics_process", 1.0 / 60.0)
		idle_callback_usec.append(Time.get_ticks_usec() - callback_started_usec)
	if bool(core.call("combat_session_summary").get("active", false)):
		_fail("field idle timing unexpectedly started a combat session")
		_finish(1)
		return
	print("SAVE_VERIFY_PERF scope=headless_manual_main_physics_process mode=field_idle samples=%d p50_us=%d p95_us=%d max_us=%d over_16_7ms=%d" % [idle_callback_usec.size(), _percentile_usec(idle_callback_usec, 0.50), _percentile_usec(idle_callback_usec, 0.95), _max_usec(idle_callback_usec), _count_over_budget(idle_callback_usec, 16700)])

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
	main.call("_pause_game")
	if not paused or not pause_menu.visible:
		_fail("the manager menu should pause the world before exposing save operations")
		_finish(1)
		return
	var save_started_usec := Time.get_ticks_usec()
	save_button.pressed.emit()
	var save_elapsed_usec := Time.get_ticks_usec() - save_started_usec
	print("SAVE_VERIFY_PERF scope=test_slot_sync_io operation=save elapsed_us=%d bytes=%d" % [save_elapsed_usec, FileAccess.get_file_as_bytes(test_save_path).size()])
	if not FileAccess.file_exists(test_save_path) or not bool(core.call("save_file_exists", test_save_path)):
		_fail("HUD Save action did not create the test slot: %s" % str(core.call("last_error")))
		_finish(1)
		return
	var confirmation := hud.get_node("SaveActionConfirmation") as ConfirmationDialog
	var primary_before_load_confirmation := FileAccess.get_file_as_string(test_save_path)
	var positions_before_load_confirmation: PackedVector3Array = core.call("party_positions")
	load_button.pressed.emit()
	if not confirmation.visible or not confirmation.dialog_text.contains("未保存進捗") or core.call("party_positions") != positions_before_load_confirmation or FileAccess.get_file_as_string(test_save_path) != primary_before_load_confirmation:
		_fail("Load should explain unsaved progress and wait for confirmation without changing the current world/slot")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if confirmation.visible or not paused:
		_fail("Escape should dismiss the save confirmation before it can resume the field")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if paused or pause_menu.visible:
		_fail("Escape at the pause menu should resume the field")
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

	# A late Godot scene rebuild failure must not replace the current core or its visible actor map.
	player_body.global_position = Vector3(8.0, 0.0, 8.0)
	player_body.velocity = Vector3.ZERO
	if not bool(main.call("_commit_demo_positions")):
		_fail("test could not create unsaved world state before injected rebuild failure")
		_finish(1)
		return
	var dirty_positions: PackedVector3Array = core.call("party_positions")
	var dirty_tick := int(core.call("current_tick"))
	var dirty_core_id := core.get_instance_id()
	var dirty_actor_nodes: Dictionary = (main.get("actor_nodes_by_id") as Dictionary).duplicate()
	var dirty_actor_roles: Dictionary = (main.get("actor_roles_by_id") as Dictionary).duplicate()
	var dirty_selection := int(main.get("selected_entity_id"))
	var live_nav_cache: Dictionary = main.get("_nav_closest_point_cache")
	live_nav_cache[Vector3(777.0, 0.0, 777.0)] = Vector3(777.0, 0.0, 777.0)
	var dirty_nav_cache := live_nav_cache.duplicate(true)
	var primary_before_rebuild_failure := FileAccess.get_file_as_string(test_save_path)
	var backup_before_rebuild_failure := FileAccess.get_file_as_string(test_save_path + ".bak")
	main.set("_load_failure_injection", "scene_precommit")
	main.call("_load_from_slot", false)
	var after_injected_failure: Object = main.get("core")
	if after_injected_failure == null or after_injected_failure.get_instance_id() != dirty_core_id or int(after_injected_failure.call("current_tick")) != dirty_tick or after_injected_failure.call("party_positions") != dirty_positions or (main.get("actor_nodes_by_id") as Dictionary) != dirty_actor_nodes or (main.get("actor_roles_by_id") as Dictionary) != dirty_actor_roles or int(main.get("selected_entity_id")) != dirty_selection or bool(main.get("_load_sync_pending")) or live_nav_cache != dirty_nav_cache:
		_fail("injected scene rebuild failure changed the live core, bodies, selection, or tick state")
		_finish(1)
		return
	if FileAccess.get_file_as_string(test_save_path) != primary_before_rebuild_failure or FileAccess.get_file_as_string(test_save_path + ".bak") != backup_before_rebuild_failure:
		_fail("injected scene rebuild failure changed the save files")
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
	hud.set_feedback("failed-load-retains-fixture")
	hud.load_requested.emit()
	var after_failed_load: PackedVector3Array = core.call("party_positions")
	if int(core.call("current_tick")) != failed_load_tick or after_failed_load != failed_load_positions or not _message_history_contains(hud, "failed-load-retains-fixture"):
		_fail("corrupt primary load changed the current core simulation")
		_finish(1)
		return
	var corrupt_primary_before_restore := FileAccess.get_file_as_string(test_save_path)
	var before_failed_restore: PackedVector3Array = core.call("party_positions")
	main.set("_load_failure_injection", "scene_precommit")
	main.call("_load_from_slot", true)
	if core.call("party_positions") != before_failed_restore or FileAccess.get_file_as_string(test_save_path) != corrupt_primary_before_restore or not bool(core.call("save_backup_exists", test_save_path)):
		_fail("failed backup restore changed the live world or primary before scene commit")
		_finish(1)
		return

	# Explicit backup restore invalidates cached Nav results before its fresh adapter sync.
	live_nav_cache[Vector3(778.0, 0.0, 778.0)] = Vector3(778.0, 0.0, 778.0)
	main.call("_pause_game")
	backup_button.pressed.emit()
	if not confirmation.visible or not confirmation.dialog_text.contains("未保存進捗") or not confirmation.dialog_text.contains("primaryもbackup内容へ復元"):
		_fail("Backup Restore should explain the primary replacement and require confirmation")
		_finish(1)
		return
	var staged_backup_snapshot := FileAccess.get_file_as_bytes(test_save_path + ".bak")
	var number_target_id := int((main.get("entity_ids_by_role") as Dictionary).get("player", -1))
	if not bool(hud.call("spawn_world_combat_number", number_target_id, "−3", Color(1.0, 0.32, 0.22, 1.0), 801)) or int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 1:
		_fail("load boundary fixture should create one active floating number before the staged world commits")
		_finish(1)
		return
	hud.set_feedback("restore-clear-fixture")
	hud.call("show_combat_feedback_preview", "restore-preview-clear-fixture")
	main.set("_load_failure_injection", "remove_backup_after_stage")
	confirmation.get_ok_button().pressed.emit()
	if not bool(main.get("_load_sync_pending")) or not live_nav_cache.is_empty():
		_fail("backup restore did not invalidate Nav cache and enter the field adapter synchronization step")
		_finish(1)
		return
	if int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 0:
		_fail("committing a loaded world should clear floating numbers from its previous EntityIds")
		_finish(1)
		return
	if not _actor_models_are_valid(main.get("_pending_loaded_bodies") as Array):
		_fail("staged backup actors should have generated models and anchors before spatial commit")
		_finish(1)
		return
	if (hud.get_node("Layout/CommandPanel/Content/CombatFeedbackPreview") as Label).visible:
		_fail("committing a loaded world should clear its temporary combat preview")
		_finish(1)
		return
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or not rescue_reason.text.contains("空間同期中"):
		_fail("rescue should remain visible and report that field synchronization is in progress")
		_finish(1)
		return
	if FileAccess.get_file_as_bytes(test_save_path) != staged_backup_snapshot:
		_fail("backup restore did not promote the exact snapshot staged before its source changed")
		_finish(1)
		return
	var backup_fixture := FileAccess.open(test_save_path + ".bak", FileAccess.WRITE)
	if backup_fixture == null:
		_fail("could not restore the verifier backup after its single-read fixture")
		_finish(1)
		return
	backup_fixture.store_buffer(staged_backup_snapshot)
	backup_fixture.close()
	if FileAccess.get_file_as_bytes(test_save_path + ".bak") != staged_backup_snapshot:
		_fail("backup restore changed the existing backup bytes")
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
	if not _camera_is_snapped(main):
		_fail("backup restore should snap the camera to the restored player after spatial synchronization")
		_finish(1)
		return
	core = main.get("core") as Object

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
	if not _actor_models_are_valid((main.get("actor_nodes_by_id") as Dictionary).values()):
		_fail("restored save actors should retain their visual hierarchy and equipment anchors")
		_finish(1)
		return
	if int(core.call("current_tick")) != saved_tick:
		_fail("load advanced time before the first post-load combat tick")
		_finish(1)
		return
	if _message_history_contains(hud, "restore-clear-fixture"):
		_fail("successful backup restore should clear old-world notifications")
		_finish(1)
		return

	var old_player := main.get("player") as CharacterBody3D
	var restored_actor_nodes: Dictionary = (main.get("actor_nodes_by_id") as Dictionary).duplicate()
	var primary_before_new_game := FileAccess.get_file_as_string(test_save_path)
	var backup_before_new_game := FileAccess.get_file_as_string(test_save_path + ".bak")
	(save_actions.get_node("NewGameButton") as Button).pressed.emit()
	if not confirmation.visible or not confirmation.dialog_text.contains("save slotとbackupは変更しません"):
		_fail("New Game should explain that the slot is preserved and require confirmation")
		_finish(1)
		return
	hud.call("update_world_overlay_positions", main.get("camera"), main.get("actor_nodes_by_id"))
	if not bool(hud.call("spawn_world_combat_number", number_target_id, "−4", Color(1.0, 0.32, 0.22, 1.0), 802)):
		_fail("new game boundary fixture should create a floating number before confirming the staged field")
		_finish(1)
		return
	live_nav_cache[Vector3(779.0, 0.0, 779.0)] = Vector3(779.0, 0.0, 779.0)
	hud.set_feedback("newgame-clear-fixture")
	confirmation.get_ok_button().pressed.emit()
	if int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 0:
		_fail("New Game should clear floating numbers from the previous world before synchronization")
		_finish(1)
		return
	var fresh_core: Object = main.get("core")
	var fresh_player := main.get("player") as CharacterBody3D
	if fresh_core == null or fresh_core.get_instance_id() == core.get_instance_id() or fresh_player == null or fresh_player == old_player or int(main.get("selected_entity_id")) != int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1)) or int(main.get("combat_frame_accumulator")) != 0 or not (main.get("last_follow_targets") as Dictionary).is_empty() or not (main.get("last_movement_signatures") as Dictionary).is_empty() or not (main.get("force_next_target_update") as Dictionary).is_empty() or not live_nav_cache.is_empty():
		_fail("New Game did not atomically replace the live actors, reset camera/selection caches, and select the tank")
		_finish(1)
		return
	if old_player.collision_layer != 0:
		_fail("a body queued for removal retained its collision in the New Game frame")
		_finish(1)
		return
	var fresh_camera := main.get("camera") as Camera3D
	if fresh_camera == null or FileAccess.get_file_as_string(test_save_path) != primary_before_new_game or FileAccess.get_file_as_string(test_save_path + ".bak") != backup_before_new_game:
		_fail("New Game removed the camera or changed the existing save slot/backup")
		_finish(1)
		return
	for _frame in range(8):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		if not bool(main.get("_load_sync_pending")):
			break
	if bool(main.get("_load_sync_pending")) or int(fresh_core.call("current_tick")) != 0 or not _camera_is_snapped(main):
		_fail("New Game did not finish its fresh Navigation/spawn sync and snap the camera at tick zero")
		_finish(1)
		return
	if _message_history_contains(hud, "newgame-clear-fixture"):
		_fail("successful New Game should clear previous-world notifications")
		_finish(1)
		return
	live_nav_cache[Vector3(780.0, 0.0, 780.0)] = Vector3(780.0, 0.0, 780.0)
	var load_stage_started_usec := Time.get_ticks_usec()
	load_button.pressed.emit()
	if not confirmation.visible:
		_fail("paused Load after recovery should require its normal confirmation")
		_finish(1)
		return
	confirmation.get_ok_button().pressed.emit()
	var load_stage_elapsed_usec := Time.get_ticks_usec() - load_stage_started_usec
	if not live_nav_cache.is_empty():
		_fail("primary load did not invalidate cached Nav closest points")
		_finish(1)
		return
	var load_sync_started_usec := Time.get_ticks_usec()
	var load_sync_frames := 0
	for _frame in range(8):
		await physics_frame
		load_sync_frames += 1
		main.call("_physics_process", 1.0 / 60.0)
		if not bool(main.get("_load_sync_pending")):
			break
	var load_sync_elapsed_usec := Time.get_ticks_usec() - load_sync_started_usec
	if bool(main.get("_load_sync_pending")):
		_fail("saved field did not reload after the New Game transition")
		_finish(1)
		return
	if not _camera_is_snapped(main):
		_fail("primary load should snap the camera to the loaded player after spatial synchronization")
		_finish(1)
		return
	print("SAVE_VERIFY_PERF scope=normal_main_scene_load stage_ms=%.3f adapter_sync_ms=%.3f adapter_sync_frames=%d" % [float(load_stage_elapsed_usec) / 1000.0, float(load_sync_elapsed_usec) / 1000.0, load_sync_frames])
	core = main.get("core") as Object
	if core == null or core.call("party_positions") != saved_positions or (main.get("actor_nodes_by_id") as Dictionary).size() != restored_actor_nodes.size():
		_fail("primary reload after New Game did not reconstruct the saved actors and positions")
		_finish(1)
		return
	if not _actor_models_are_valid((main.get("actor_nodes_by_id") as Dictionary).values()):
		_fail("primary reload after New Game should recreate every saved actor visual")
		_finish(1)
		return
	var primary_before_sync_failure := FileAccess.get_file_as_string(test_save_path)
	var backup_before_sync_failure := FileAccess.get_file_as_string(test_save_path + ".bak")
	main.set("_load_failure_injection", "sync_position")
	main.call("_load_from_slot", false)
	var staged_failure_core: Object = main.get("core")
	var staged_failure_tick := int(staged_failure_core.call("current_tick"))
	await physics_frame
	main.call("_physics_process", 1.0 / 60.0)
	if not bool(main.get("_load_sync_pending")) or str(main.get("_load_sync_error")).is_empty() or int(staged_failure_core.call("current_tick")) != staged_failure_tick:
		_fail("post-commit sync failure should pause the staged world at its saved tick")
		_finish(1)
		return
	for _frame in range(3):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
	if int(staged_failure_core.call("current_tick")) != staged_failure_tick or not save_button.disabled or load_button.disabled or (save_actions.get_node("NewGameButton") as Button).disabled:
		_fail("post-commit sync failure should stay paused while exposing load/new-game recovery")
		_finish(1)
		return
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or not rescue_reason.text.contains("position同期"):
		_fail("rescue should remain disabled and show the spatial-sync failure reason until recovery")
		_finish(1)
		return
	if FileAccess.get_file_as_string(test_save_path) != primary_before_sync_failure or FileAccess.get_file_as_string(test_save_path + ".bak") != backup_before_sync_failure:
		_fail("post-commit sync failure should not rewrite the current save or backup")
		_finish(1)
		return
	(save_actions.get_node("NewGameButton") as Button).pressed.emit()
	if not confirmation.visible or not confirmation.dialog_text.contains("現在の未保存進捗は失われます"):
		_fail("sync-failure recovery New Game should show its normal confirmation")
		_finish(1)
		return
	confirmation.get_ok_button().pressed.emit()
	var recovered_core: Object = main.get("core")
	for _frame in range(8):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		if not bool(main.get("_load_sync_pending")):
			break
	if recovered_core == null or bool(main.get("_load_sync_pending")) or not str(main.get("_load_sync_error")).is_empty() or int(recovered_core.call("current_tick")) != 0 or not _camera_is_snapped(main) or FileAccess.get_file_as_string(test_save_path) != primary_before_sync_failure or FileAccess.get_file_as_string(test_save_path + ".bak") != backup_before_sync_failure:
		_fail("New Game recovery should restore a running tick-zero field and preserve both saved files")
		_finish(1)
		return
	main.call("_load_from_slot", false)
	for _frame in range(8):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		if not bool(main.get("_load_sync_pending")):
			break
	if bool(main.get("_load_sync_pending")):
		_fail("saved field did not reload after sync-failure recovery")
		_finish(1)
		return
	if not _camera_is_snapped(main):
		_fail("post-failure primary reload should snap the camera after synchronization")
		_finish(1)
		return
	core = main.get("core") as Object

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
	main.call("_pause_game")
	var save_reason := pause_menu.get_node("Panel/Pages/Main/SaveBoundaryReason") as Label
	if not paused or not pause_menu.visible or not save_button.disabled or not load_button.disabled or save_reason.text != str(core.call("save_blocking_reason")) or not save_reason.text.contains("戦闘終了後"):
		_fail("pause menu should show the core's save boundary reason and disable save/load during combat")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if paused:
		_fail("Escape should resume before ordinary combat boundary regressions continue")
		_finish(1)
		return
	if not save_button.disabled or not load_button.disabled:
		_fail("save and load controls did not disable while combat was active")
		_finish(1)
		return
	var active_core_id := core.get_instance_id()
	var active_combat_tick := int(core.call("current_tick"))
	var active_combat_positions: PackedVector3Array = core.call("party_positions")
	var active_primary_before := FileAccess.get_file_as_bytes(test_save_path)
	var active_backup_before := FileAccess.get_file_as_bytes(test_save_path + ".bak")
	main.call("_load_from_slot", false)
	if (main.get("core") as Object).get_instance_id() != active_core_id or not bool(core.call("combat_session_summary").get("active", false)) or int(core.call("current_tick")) != active_combat_tick or core.call("party_positions") != active_combat_positions or FileAccess.get_file_as_bytes(test_save_path) != active_primary_before or FileAccess.get_file_as_bytes(test_save_path + ".bak") != active_backup_before:
		_fail("direct primary-load API replaced or advanced the active combat world")
		_finish(1)
		return
	hud.load_requested.emit()
	if (main.get("core") as Object).get_instance_id() != active_core_id or not bool(core.call("combat_session_summary").get("active", false)) or FileAccess.get_file_as_bytes(test_save_path) != active_primary_before or FileAccess.get_file_as_bytes(test_save_path + ".bak") != active_backup_before:
		_fail("direct Load signal bypassed the active-combat save boundary")
		_finish(1)
		return
	main.call("_start_new_game")
	if (main.get("core") as Object).get_instance_id() != active_core_id or not bool(core.call("combat_session_summary").get("active", false)) or FileAccess.get_file_as_bytes(test_save_path) != active_primary_before or FileAccess.get_file_as_bytes(test_save_path + ".bak") != active_backup_before:
		_fail("direct New Game API bypassed the active-combat save boundary")
		_finish(1)
		return
	var active_corrupt_primary := FileAccess.open(test_save_path, FileAccess.WRITE)
	if active_corrupt_primary == null:
		_fail("could not create active-combat backup-restore regression fixture")
		_finish(1)
		return
	active_corrupt_primary.store_string("{active-combat-corrupt-primary")
	active_corrupt_primary.close()
	hud.backup_restore_requested.emit()
	main.call("_load_from_slot", true)
	if (main.get("core") as Object).get_instance_id() != active_core_id or not bool(core.call("combat_session_summary").get("active", false)) or int(core.call("current_tick")) != active_combat_tick or core.call("party_positions") != active_combat_positions or FileAccess.get_file_as_bytes(test_save_path) != "{active-combat-corrupt-primary".to_utf8_buffer() or FileAccess.get_file_as_bytes(test_save_path + ".bak") != active_backup_before:
		_fail("backup signal/API changed the active combat world or save files")
		_finish(1)
		return
	var field_combat_callback_usec: Array[int] = []
	for _frame in range(90):
		await physics_frame
		var callback_started_usec := Time.get_ticks_usec()
		main.call("_physics_process", 1.0 / 60.0)
		field_combat_callback_usec.append(Time.get_ticks_usec() - callback_started_usec)
		if not core.call("combat_report").is_empty():
			break
	print("SAVE_VERIFY_PERF scope=headless_manual_main_physics_process mode=ordinary_field_combat outcome=%s callbacks=%d p50_us=%d p95_us=%d max_us=%d over_16_7ms=%d" % [str(core.call("combat_report").get("outcome", "active")), field_combat_callback_usec.size(), _percentile_usec(field_combat_callback_usec, 0.50), _percentile_usec(field_combat_callback_usec, 0.95), _max_usec(field_combat_callback_usec), _count_over_budget(field_combat_callback_usec, 16700)])

	main.call("_pause_game")
	var menu_panel := pause_menu.get_node("Panel") as Control
	for viewport_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = viewport_size
		await process_frame
		var rect := menu_panel.get_global_rect()
		if rect.position.x < 0.0 or rect.position.y < 0.0 or rect.end.x > viewport_size.x or rect.end.y > viewport_size.y:
			_fail("save controls exceed viewport bounds at %s" % str(viewport_size))
			_finish(1)
			return

	print("SAVE_VERIFY_PASS tick=%d party=%d field_actors=%d backup_restore=true backup_snapshot_single_read=true active_load_guard=true failed_load_kept_world=true next_battle=true viewports=3" % [saved_tick, restored_party.size(), restored_actors.size()])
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


func _key_event(keycode: Key) -> InputEventKey:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = keycode
	return event


func _camera_is_snapped(main: Node) -> bool:
	var player := main.get("player") as Node3D
	var camera := main.get("camera") as Camera3D
	if player == null or camera == null:
		return false
	var target := player.global_position + Vector3.UP * 0.75
	var offset := Vector3(0.0, 24.0, 24.0)
	var expected_forward := -offset.normalized()
	var actual_forward := -camera.global_basis.z
	return camera.global_position.distance_to(target + offset) <= 0.001 and actual_forward.angle_to(expected_forward) <= 0.001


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


func _actor_models_are_valid(actor_values: Array) -> bool:
	for actor_value in actor_values:
		var body := actor_value as CharacterBody3D
		if body == null:
			return false
		var visual := body.get_node_or_null("ProfessionBody") as Node3D
		if visual == null or visual.get_class() != "Node3D" or visual.get_node_or_null("ModelPose/HeadAnchor") == null or visual.get_node_or_null("ModelPose/WeaponAnchor") == null or visual.get_node_or_null("ModelPose/OffhandAnchor") == null or visual.find_children("*", "MeshInstance3D", true, false).size() < 5:
			return false
	return true


func _message_history_contains(hud: CanvasLayer, fragment: String) -> bool:
	for record in hud.call("messages"):
		if record is Dictionary and str(record.get("message", "")).contains(fragment):
			return true
	return false


func _remove_test_save_files() -> void:
	if test_save_path.is_empty():
		return
	for path in [test_save_path, test_save_path + ".bak"]:
		if FileAccess.file_exists(path):
			DirAccess.remove_absolute(path)


func _percentile_usec(samples: Array[int], percentile: float) -> int:
	if samples.is_empty():
		return 0
	var ordered := samples.duplicate()
	ordered.sort()
	var index := clampi(int(ceil(float(ordered.size()) * percentile)) - 1, 0, ordered.size() - 1)
	return ordered[index]


func _max_usec(samples: Array[int]) -> int:
	var result := 0
	for sample in samples:
		result = maxi(result, sample)
	return result


func _count_over_budget(samples: Array[int], budget_usec: int) -> int:
	var count := 0
	for sample in samples:
		if sample > budget_usec:
			count += 1
	return count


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
