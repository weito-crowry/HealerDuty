extends SceneTree

const VIEWPORT_SIZE := Vector2i(1280, 720)
const MAX_INITIALIZATION_FRAMES := 240
const MAX_CAST_TICKS := 26

var _finished := false
var _capture_dir := ""


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_run")


func _watchdog() -> void:
	for _frame in range(2400):
		if _finished:
			return
		await physics_frame
	if not _finished:
		_finish(2, "live combat-number verification exceeded 2400 physics frames")


func _run() -> void:
	print("PHASE8L_LIVE_NUMBERS_BEGIN")
	_capture_dir = OS.get_environment("HEALERDUTY_8L_LIVE_CAPTURE_DIR")
	var window := root as Window
	window.size = VIEWPORT_SIZE
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_finish(1, "normal main scene could not be loaded")
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	var runner := main.get_node_or_null("PauseCoordinator")
	if runner != null:
		runner.set_process(false)
		runner.set_physics_process(false)
	for _frame in range(MAX_INITIALIZATION_FRAMES):
		await physics_frame
		main.call("_physics_process", 1.0 / 60.0)
		main.call("_process", 1.0 / 60.0)
		var roles: Dictionary = main.get("actor_roles_by_id")
		if bool(main.get("field_mode")) and roles.values().count("enemy") >= 8:
			break
	var core: Object = main.get("core")
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var roles_by_id: Dictionary = main.get("actor_roles_by_id")
	var role_ids: Dictionary = main.get("entity_ids_by_role")
	var hud := main.get_node("HUD") as CanvasLayer
	var overlay := hud.get_node("Layout/WorldOverlayLayer") as Control
	var camera := main.get("camera") as Camera3D
	if core == null or not bool(main.get("field_mode")) or bool(main.get("training_fixture_mode")):
		_finish(1, "verification requires the ordinary initialized field and must not use the training fixture")
		return
	var hp_tier := str(core.call("perception_tiers").get("hp", ""))
	if hp_tier != "untrained":
		_finish(1, "fresh field should begin with untrained HP sense; got %s" % hp_tier)
		return
	var wolf_id := _find_wolf(actor_nodes, roles_by_id)
	var player_id := int(role_ids.get("player", -1))
	var tank_id := int(role_ids.get("tank", -1))
	var player_body := actor_nodes.get(player_id) as CharacterBody3D
	var tank_body := actor_nodes.get(tank_id) as CharacterBody3D
	var wolf_body := actor_nodes.get(wolf_id) as CharacterBody3D
	print("PHASE8L_LIVE_MAPPING roles=%s role_ids=%s actor_ids=%s wolf_id=%d player_id=%d tank_id=%d camera=%s" % [
		str(roles_by_id), str(role_ids), str(actor_nodes.keys()), wolf_id, player_id, tank_id, str(camera),
	])
	if player_body == null or tank_body == null or wolf_body == null or camera == null:
		_finish(1, "ordinary field player, tank, wolf, or camera mapping is missing")
		return
	if bool(core.call("is_practice_fixture_mode")):
		_finish(1, "ordinary-field reproduction unexpectedly entered practice mode")
		return

	var center := wolf_body.global_position
	player_body.global_position = center + Vector3(-3.0, 0.0, 0.8)
	tank_body.global_position = center + Vector3(-1.0, 0.0, 0.8)
	(main.get("party_nodes") as Dictionary)["melee_dps"].global_position = center + Vector3(-0.8, 0.0, 2.0)
	(main.get("party_nodes") as Dictionary)["magic_dps"].global_position = center + Vector3(-3.5, 0.0, -0.8)
	if not bool(main.call("_commit_demo_positions")):
		_finish(1, "ordinary field actor positions could not be synchronized")
		return
	main.call("_sync_camera_to_player")
	main.set("selected_entity_id", wolf_id)
	main.call("_refresh_hud")
	await _refresh_overlay(main, hud, actor_nodes, camera, 2)
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)):
		_finish(1, "ordinary selected field wolf did not start a combat session: %s" % str(core.call("last_error")))
		return

	var initial_log_count := (hud.call("combat_log_messages") as Array).size()
	if not bool(core.call("queue_skill", wolf_id, tank_id, "wolf_bite")):
		_finish(1, "ordinary field wolf could not queue its content attack: %s" % str(core.call("last_error")))
		return
	var damage_log_seen := false
	for _tick in range(3):
		var tick_result := int(main.call("_advance_core_combat_tick"))
		if tick_result < 0:
			_finish(1, "ordinary field tick failed: %s" % str(core.call("last_error")))
			return
		await _refresh_overlay(main, hud, actor_nodes, camera, 3)
		if _has_new_damage_log(hud, initial_log_count):
			damage_log_seen = true
			break
	if not damage_log_seen:
		_finish(1, "wolf attack produced no projected damage log; normal combat event did not arrive, queued=%s session=%s errors=%s" % [
			str(core.call("last_error")), str(core.call("combat_session_summary")), str(hud.call("combat_log_messages")),
		])
		return
	print("PHASE8L_LIVE_EVENT_OK kind=damage source=field_wolf target=tank hp_tier=untrained log=true practice=false")
	var tank_damage := _find_number(overlay, tank_id, "−")
	if tank_damage.is_empty():
		var occlusion: Dictionary = overlay.get("_occlusion")
		_finish(1, "real damage reached the normal combat log but produced no floating Label; hp_tier=%s actor_mapped=%s actor_valid=%s occlusion=%s viewport=%s overlay_visible=%s records=%s" % [
			hp_tier,
			str(actor_nodes.has(tank_id)),
			str(is_instance_valid(tank_body)),
			str(occlusion.get(tank_id, {})),
			str(window.size),
			str(overlay.is_visible_in_tree()),
			_number_pool_summary(overlay),
		])
		return
	if not _number_is_drawable(tank_damage, overlay):
		_finish(1, "real damage Label spawned but is not drawable: %s" % str(_number_diagnostics(tank_damage, overlay)))
		return
	print("PHASE8L_LIVE_DAMAGE_LABEL_OK text=%s position=%s size=%s visible_in_tree=%s z_index=%d occlusion=%s" % [
		str((tank_damage["label"] as Label).text),
		str((tank_damage["label"] as Label).position),
		str((tank_damage["label"] as Label).size),
		str((tank_damage["label"] as Label).is_visible_in_tree()),
		(tank_damage["label"] as Label).z_index,
		str((overlay.get("_occlusion") as Dictionary).get(tank_id, {})),
	])
	await _capture_frame("live-damage-untrained-1280x720.png")

	var pre_heal_log_count := (hud.call("combat_log_messages") as Array).size()
	main.call("_select_entity", tank_id)
	main.call("_submit_skill", "quick_heal")
	if int(main.call("_advance_core_combat_tick")) < 0:
		_finish(1, "quick-heal tick failed: %s" % str(core.call("last_error")))
		return
	await _refresh_overlay(main, hud, actor_nodes, camera, 2)
	if not _has_new_heal_log(hud, pre_heal_log_count):
		_finish(1, "quick heal did not produce projected recovery feedback through the ordinary selected-target path: %s" % str(hud.call("combat_log_messages")))
		return
	var tank_heal := _find_number(overlay, tank_id, "+")
	if tank_heal.is_empty():
		_finish(1, "real party heal did not produce a green floating Label; hp_tier=%s logs=%s pool=%s" % [hp_tier, str(hud.call("combat_log_messages")), _number_pool_summary(overlay)])
		return
	if not _number_is_drawable(tank_heal, overlay):
		_finish(1, "real heal Label spawned but is not drawable: %s" % str(_number_diagnostics(tank_heal, overlay)))
		return
	var simultaneous_count := 0
	for record in _active_numbers(overlay):
		var label := record.get("label") as Label
		if int(record.get("actor_id", -1)) == tank_id and label != null and label.is_visible_in_tree():
			simultaneous_count += 1
	if simultaneous_count < 2:
		_finish(1, "real red damage and green healing events were not independently visible together: pool=%s" % _number_pool_summary(overlay))
		return
	print("PHASE8L_LIVE_HEAL_LABEL_OK text=%s simultaneous_target_labels=%d" % [str((tank_heal["label"] as Label).text), simultaneous_count])
	await _capture_frame("live-damage-and-heal-untrained-1280x720.png")

	var player_id_for_attack := int(role_ids.get("player", -1))
	for _tick in range(MAX_CAST_TICKS):
		var player_status: Dictionary = core.call("combat_status", player_id_for_attack)
		if int(player_status.get("gcd_remaining_ticks", 0)) <= 0:
			break
		if int(main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "player GCD wait tick failed before the ordinary field attack: %s" % str(core.call("last_error")))
			return
		await _refresh_overlay(main, hud, actor_nodes, camera, 3)
	if int(core.call("combat_status", player_id_for_attack).get("gcd_remaining_ticks", 0)) > 0:
		_finish(1, "player global cooldown did not finish within %d ordinary core ticks" % MAX_CAST_TICKS)
		return
	if not bool(core.call("combat_session_summary").get("active", false)):
		_finish(1, "ordinary field session ended before the player attack could be tested")
		return

	main.call("_select_entity", wolf_id)
	main.call("_submit_skill", "magic_bolt")
	var enemy_attack_log_count := (hud.call("combat_log_messages") as Array).size()
	var player_cast_started := false
	var player_cast_completed := false
	var player_damage_seen := false
	var enemy_damage_seen := false
	for _tick in range(MAX_CAST_TICKS):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_finish(1, "player magic-bolt tick failed: %s" % str(core.call("last_error")))
			return
		await _refresh_overlay(main, hud, actor_nodes, camera, 3)
		player_cast_started = player_cast_started or _has_new_message_containing(hud, enemy_attack_log_count, "自分が魔法弾を詠唱")
		player_cast_completed = player_cast_completed or _has_new_message_containing(hud, enemy_attack_log_count, "自分が魔法弾を発動")
		player_damage_seen = player_damage_seen or _has_new_message_containing(hud, enemy_attack_log_count, "が自分から被弾")
		if player_cast_started and player_cast_completed and player_damage_seen:
			var wolf_damage := _find_number(overlay, wolf_id, "−")
			if not wolf_damage.is_empty():
				enemy_damage_seen = true
				if not _number_is_drawable(wolf_damage, overlay):
					_finish(1, "real enemy damage Label is not drawable: %s" % str(_number_diagnostics(wolf_damage, overlay)))
					return
				print("PHASE8L_LIVE_ENEMY_DAMAGE_OK text=%s player_magic_bolt_cast_started=true player_magic_bolt_completed=true player_damage_feedback=true target_selected=true hp_tier=%s" % [str((wolf_damage["label"] as Label).text), hp_tier])
				await _capture_frame("live-enemy-damage-untrained-1280x720.png")
				break
	if not enemy_damage_seen:
		_finish(1, "player magic-bolt event did not produce its own enemy damage number; cast_started=%s cast_completed=%s player_damage=%s logs=%s pool=%s" % [str(player_cast_started), str(player_cast_completed), str(player_damage_seen), str(hud.call("combat_log_messages")), _number_pool_summary(overlay)])
		return
	_finish(0, "normal field attack/heal rendered in the initial untrained state")


func _find_wolf(actor_nodes: Dictionary, roles_by_id: Dictionary) -> int:
	for actor_id in actor_nodes:
		if str(roles_by_id.get(actor_id, "")) != "enemy":
			continue
		var body := actor_nodes[actor_id] as Node3D
		if body != null and str(body.get_meta("appearance_key", "")) == "forest_wolf":
			return int(actor_id)
	return -1


func _refresh_overlay(main: Node, hud: CanvasLayer, actor_nodes: Dictionary, camera: Camera3D, frames: int) -> void:
	for _frame in range(frames):
		await physics_frame
		hud.call("refresh_world_overlay_occlusion", camera, actor_nodes, main.get_world_3d().direct_space_state)
		main.call("_process", 1.0 / 60.0)
		hud.call("update_world_overlay_positions", camera, actor_nodes)
		await process_frame


func _has_new_damage_log(hud: CanvasLayer, previous_count: int) -> bool:
	var messages: Array = hud.call("combat_log_messages")
	for index in range(previous_count, messages.size()):
		var message := str(messages[index])
		if message.contains("被弾") or message.contains("ダメージ"):
			return true
	return false


func _has_new_message_containing(hud: CanvasLayer, previous_count: int, fragment: String) -> bool:
	var messages: Array = hud.call("combat_log_messages")
	for index in range(previous_count, messages.size()):
		if str(messages[index]).contains(fragment):
			return true
	return false


func _has_new_heal_log(hud: CanvasLayer, previous_count: int) -> bool:
	var messages: Array = hud.call("combat_log_messages")
	for index in range(previous_count, messages.size()):
		if str(messages[index]).contains("回復"):
			return true
	return false


func _find_number(overlay: Control, entity_id: int, prefix: String) -> Dictionary:
	for record in _active_numbers(overlay):
		if int(record.get("actor_id", -1)) != entity_id:
			continue
		var label := record.get("label") as Label
		if label != null and label.text.begins_with(prefix):
			return record
	return {}


func _active_numbers(overlay: Control) -> Array[Dictionary]:
	var result: Array[Dictionary] = []
	var records: Array = overlay.get("_combat_number_pool")
	for record in records:
		if record is Dictionary and bool(record.get("active", false)):
			result.append(record)
	return result


func _number_is_drawable(record: Dictionary, overlay: Control) -> bool:
	var label := record.get("label") as Label
	if label == null or not label.visible or not label.is_visible_in_tree() or label.get_parent() != overlay:
		return false
	var rect := label.get_global_rect()
	return rect.size.x > 0.0 and rect.size.y > 0.0 and rect.position.is_finite() and rect.size.is_finite()


func _number_diagnostics(record: Dictionary, overlay: Control) -> Dictionary:
	var label := record.get("label") as Label
	return {
		"active": bool(record.get("active", false)),
		"actor_id": int(record.get("actor_id", -1)),
		"text": label.text if label != null else "<missing>",
		"visible": label.visible if label != null else false,
		"visible_in_tree": label.is_visible_in_tree() if label != null else false,
		"position": label.position if label != null else Vector2.ZERO,
		"size": label.size if label != null else Vector2.ZERO,
		"z_index": label.z_index if label != null else -1,
		"occlusion": (overlay.get("_occlusion") as Dictionary).get(int(record.get("actor_id", -1)), {}),
	}


func _number_pool_summary(overlay: Control) -> Array[Dictionary]:
	var summary: Array[Dictionary] = []
	for record in _active_numbers(overlay):
		summary.append(_number_diagnostics(record, overlay))
	return summary


func _capture_frame(file_name: String) -> void:
	if _capture_dir.is_empty() or DisplayServer.get_name() == "headless":
		return
	DirAccess.make_dir_recursive_absolute(_capture_dir)
	await process_frame
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	if image == null or image.get_size() != VIEWPORT_SIZE:
		_finish(1, "renderer screenshot size mismatch for %s" % file_name)
		return
	var path := _capture_dir.path_join(file_name)
	var error := image.save_png(path)
	if error != OK:
		_finish(1, "renderer screenshot could not be saved: %s error=%d" % [path, error])
		return
	print("PHASE8L_LIVE_RENDER_CAPTURE path=%s size=%s bytes=%d" % [path, str(image.get_size()), FileAccess.get_file_as_bytes(path).size()])


func _finish(exit_code: int, message: String) -> void:
	if _finished:
		return
	_finished = true
	if exit_code == 0:
		print("PHASE8L_LIVE_NUMBERS_PASS %s" % message)
	else:
		printerr("PHASE8L_LIVE_NUMBERS_FAIL %s" % message)
	quit(exit_code)
