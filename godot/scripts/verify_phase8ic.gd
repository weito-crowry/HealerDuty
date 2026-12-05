extends SceneTree

const ActorVisualAdapter = preload("res://scripts/actor_visual_adapter.gd")
const GameSettings = preload("res://scripts/game_settings.gd")
const MAX_FRAMES := 900

var verification_finished := false

class SettingsStoreProbe:
	extends RefCounted

	var saved_settings: Dictionary = {}

	func save_settings(_path: String, settings: Dictionary) -> bool:
		saved_settings = settings.duplicate(true)
		return true


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8I-C verification exceeded %d physics frames" % MAX_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("PHASE8IC_VERIFY_BEGIN")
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
	for _frame in range(10):
		await physics_frame
	var actors: Dictionary = main.get("actor_nodes_by_id")
	var party: Dictionary = main.get("party_nodes")
	var hud := main.get_node("HUD") as CanvasLayer
	var presentation: Node = main.get("combat_presentation")
	if actors.size() < 9 or party.size() != 4 or presentation == null:
		_fail("main field should construct all actors and one reusable combat presentation layer")
		_finish(1)
		return
	if not _verify_motion_for_all_actors(actors):
		_finish(1)
		return
	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	var tank := actors.get(tank_id) as CharacterBody3D
	if tank == null or not _verify_motion_priority_and_ko(main, tank_id, tank):
		_finish(1)
		return
	if not _verify_projected_presentation(main, presentation, hud, actors, tank_id):
		_finish(1)
		return
	if not _verify_audio_pause_and_clear(main, presentation, actors, tank_id):
		_finish(1)
		return
	if not _verify_settings(main, hud):
		_finish(1)
		return
	if not _verify_training_fixture_motion(main):
		_finish(1)
		return
	print("PHASE8IC_VERIFY_PASS actors=%d motion=true ko_transition=true projected_fx=true bounded_pool=true sfx_settings=true clear_and_pause=true" % actors.size())
	_finish(0)


func _verify_motion_for_all_actors(actors: Dictionary) -> bool:
	var seen: Dictionary = {}
	for actor_id_value in actors:
		var actor := actors[actor_id_value] as CharacterBody3D
		if actor == null:
			return _fail("every field actor should remain a CharacterBody3D")
		var visual := actor.get_node_or_null("ProfessionBody") as Node3D
		var pose := visual.get_node_or_null("ModelPose") as Node3D if visual != null else null
		if pose == null:
			return _fail("every party/monster appearance should retain its reusable ModelPose")
		var key := str(visual.get_meta("visual_archetype", ""))
		seen[key] = true
		var animated_parts := _animated_parts(pose)
		var before := _parts_transform_snapshot(animated_parts, pose)
		var root_position := actor.global_position
		var collision := actor.get_node_or_null("CollisionShape3D") as CollisionShape3D
		var collision_position := collision.position if collision != null else Vector3.ZERO
		var collision_layer := actor.collision_layer
		var collision_mask := actor.collision_mask
		actor.velocity = Vector3(1.5, 0.0, 0.0)
		ActorVisualAdapter.advance(actor, 0.17)
		var after := _parts_transform_snapshot(animated_parts, pose)
		if before == after:
			return _fail("moving appearance %s should animate existing visual parts" % key)
		if actor.global_position != root_position:
			return _fail("visual animation should not move the physics actor root")
		var anchor := visual.find_child("HeadAnchor", true, false) as Node3D
		var label := actor.get_node_or_null("RoleLabel") as Label3D
		var expected_label_position := visual.transform * (pose.transform * anchor.position) + Vector3.UP * 0.22 if anchor != null else Vector3.ZERO
		if label == null or anchor == null or not label.position.is_equal_approx(expected_label_position):
			return _fail("head anchor and role label should follow %s pose updates" % key)
		var moving_pose := _parts_transform_snapshot(animated_parts, pose)
		actor.velocity = Vector3.ZERO
		ActorVisualAdapter.advance(actor, 0.21)
		if actor.global_position != root_position:
			return _fail("idle motion should not alter the physics actor root")
		if moving_pose == _parts_transform_snapshot(animated_parts, pose):
			return _fail("appearance %s should have a small idle motion after stopping" % key)
		ActorVisualAdapter.set_knocked_out(actor, true)
		var knockout_pose := pose.transform
		ActorVisualAdapter.advance(actor, 0.25)
		if pose.transform != knockout_pose or not str(label.text).ends_with("[KO]"):
			return _fail("appearance %s should hold KO pose and label while animation time advances" % key)
		if actor.global_position != root_position or (collision != null and collision.position != collision_position) or actor.collision_layer != collision_layer or actor.collision_mask != collision_mask:
			return _fail("appearance %s KO/animation must not change physics root or collision settings" % key)
		var weapon := visual.find_child("WeaponAnchor", true, false) as Node3D
		var offhand := visual.find_child("OffhandAnchor", true, false) as Node3D
		if weapon == null or offhand == null or not weapon.visible or not offhand.visible:
			return _fail("appearance %s should keep its explicit equipment anchors visible during KO" % key)
		ActorVisualAdapter.set_knocked_out(actor, false)
		if pose.position != pose.get_meta("base_position", Vector3.ZERO) or pose.rotation != pose.get_meta("base_rotation", Vector3.ZERO) or pose.scale != pose.get_meta("base_scale", Vector3.ONE) or str(label.text).ends_with("[KO]"):
			return _fail("appearance %s recovery should restore its saved base pose" % key)
	for archetype in ["healer", "tank", "melee_dps", "mage", "slime", "forest_wolf", "poison_spider", "forest_caster", "forest_guardian"]:
		if not seen.has(archetype):
			return _fail("the main scene should exercise motion for appearance %s" % archetype)
	return true


func _verify_training_fixture_motion(main: Node) -> bool:
	if not bool(main.call("_enable_training_fixture_for_verification")):
		return _fail("the existing explicit training fixture should remain available only to verification")
	var training := (main.get("party_nodes") as Dictionary).get("training_enemy") as CharacterBody3D
	if training == null:
		return _fail("the explicit training fixture should retain its actor visual")
	var pose := training.get_node("ProfessionBody/ModelPose") as Node3D
	var parts := _animated_parts(pose)
	var before := _parts_transform_snapshot(parts, pose)
	var position_before := training.global_position
	training.velocity = Vector3(1.0, 0.0, 0.0)
	ActorVisualAdapter.advance(training, 0.17)
	if before == _parts_transform_snapshot(parts, pose) or training.global_position != position_before:
		return _fail("training fixture should animate visually without moving its physics root")
	training.velocity = Vector3.ZERO
	return true


func _animated_parts(pose: Node3D) -> Array[Node3D]:
	var result: Array[Node3D] = []
	for child in pose.get_children():
		if child is Node3D and (str(child.name).begins_with("SpiderLeg") or str(child.name) in ["LeftArm", "RightArm", "LeftLeg", "RightLeg", "Torso", "WeaponAnchor", "OffhandAnchor"]):
			result.append(child as Node3D)
	return result


func _parts_transform_snapshot(parts: Array[Node3D], pose: Node3D) -> Array:
	var snapshot: Array = [pose.scale]
	for part in parts:
		snapshot.append([part.position, part.rotation, part.scale])
	return snapshot


func _verify_motion_priority_and_ko(main: Node, tank_id: int, tank: CharacterBody3D) -> bool:
	var pose := tank.get_node("ProfessionBody/ModelPose") as Node3D
	var base_rotation: Vector3 = pose.get_meta("base_rotation", pose.rotation)
	var limb := pose.get_node("LeftLeg") as Node3D
	var before_alive_reapply := limb.rotation
	ActorVisualAdapter.set_knocked_out(tank, false)
	if limb.rotation != before_alive_reapply:
		return _fail("reapplying alive roster state must not reset an active locomotion pose")
	main.call("_route_combat_feedback_event", {"kind": "cast_started", "source_id": tank_id, "target_id": int(main.get("selected_entity_id"))})
	if str(tank.get_meta("visual_motion_kind", "")) != "cast":
		return _fail("a projected cast-start event should start only a short presentation motion")
	var weapon := tank.get_node("ProfessionBody/ModelPose/WeaponAnchor") as Node3D
	var weapon_before := weapon.rotation
	ActorVisualAdapter.advance(tank, 0.1)
	if weapon.rotation == weapon_before or not (tank.get_node("ProfessionBody/ModelPose/OffhandAnchor") as Node3D).visible:
		return _fail("cast motion should animate the existing weapon anchor and retain offhand equipment")
	main.call("_route_combat_feedback_event", {"kind": "cast_cancelled", "source_id": tank_id})
	if str(tank.get_meta("visual_motion_kind", "")) != "":
		return _fail("a projected cast-cancel event should immediately end the temporary motion")
	main.call("_route_combat_feedback_event", {"kind": "cast_started", "source_id": tank_id})
	ActorVisualAdapter.set_knocked_out(tank, true)
	if not bool(tank.get_meta("visual_knocked_out", false)) or str(tank.get_meta("visual_motion_kind", "")) != "":
		return _fail("KO should take priority and clear the temporary cast motion")
	var ko_pose := pose.transform
	ActorVisualAdapter.advance(tank, 0.4)
	if pose.transform != ko_pose or pose.rotation == base_rotation:
		return _fail("KO pose should remain fixed while animation time advances")
	ActorVisualAdapter.set_knocked_out(tank, false)
	if bool(tank.get_meta("visual_knocked_out", true)) or pose.rotation != base_rotation:
		return _fail("recovery should restore the recorded base pose exactly")
	return true


func _verify_projected_presentation(main: Node, presentation: Node, hud: CanvasLayer, actors: Dictionary, tank_id: int) -> bool:
	presentation.call("clear_all")
	var event := {"kind": "heal", "target_id": tank_id, "amount": 8}
	var log_count := (hud.call("combat_log_messages") as Array).size()
	var message_count := (hud.call("messages") as Array).size()
	main.call("_route_combat_feedback_event", event)
	if int(presentation.call("active_effect_count")) != 1 or str(presentation.call("effect_style_for_last_event")) != "heal":
		return _fail("a projected heal should request one reusable green healing effect")
	if int(presentation.call("sound_request_count")) < 1 or str(presentation.call("last_sound_kind")) != "heal":
		return _fail("the projected healing event should request one bounded synthesized sound")
	if (hud.call("combat_log_messages") as Array).size() != log_count + 1 or (hud.call("messages") as Array).size() != message_count:
		return _fail("combat feedback should remain single-consumed without duplicating the message history")
	var first_status := {"kind": "status_applied", "target_id": tank_id, "status_name": "許可外fixture", "classification": "harmful", "remaining_ticks": 800, "stacks": 9, "custom_private": "must_not_be_retained"}
	presentation.call("route_projected_event", first_status, actors)
	var status_style := str(presentation.call("effect_style_for_last_event"))
	var status_sound_requests := int(presentation.call("sound_request_count"))
	first_status["classification"] = "beneficial"
	first_status["remaining_ticks"] = 1
	presentation.call("route_projected_event", first_status, actors)
	if status_style != "generic_status" or str(presentation.call("effect_style_for_last_event")) != status_style:
		return _fail("status effects must stay generic and must not infer classification, duration, or stacks")
	if int(presentation.call("sound_request_count")) != status_sound_requests:
		return _fail("status classification/duration should not create a new sound")
	if not bool(presentation.call("retained_projection_is_minimal")):
		return _fail("presentation slots should retain no raw projected event, status, duration, or hidden custom fields")
	var damage_sound_requests := int(presentation.call("sound_request_count"))
	for index in range(24):
		presentation.call("route_projected_event", {"kind": "damage", "target_id": tank_id, "amount": index}, actors)
	if int(presentation.call("effect_slot_count")) > 10 or int(presentation.call("active_effect_count")) > 10:
		return _fail("combat effect nodes and simultaneous effects should have a fixed upper bound")
	if int(presentation.call("sound_playing_count")) > 3:
		return _fail("simultaneous effect sounds should stay within the fixed voice pool")
	if int(presentation.call("sound_request_count")) != damage_sound_requests + 1:
		return _fail("rapid repeated damage feedback should request only one sound during its kind throttle window")
	var slots_before := int(presentation.call("effect_slot_count"))
	presentation.call("advance", 1.0, actors)
	if int(presentation.call("active_effect_count")) != 0 or int(presentation.call("effect_slot_count")) != slots_before:
		return _fail("effects should expire in gameplay time and reuse their original nodes")
	return true


func _verify_audio_pause_and_clear(main: Node, presentation: Node, actors: Dictionary, tank_id: int) -> bool:
	var audio_voice := presentation.get_node_or_null("SfxVoice0") as AudioStreamPlayer
	var tone_library: Dictionary = audio_voice.get_meta("tone_library", {}) if audio_voice != null else {}
	if tone_library.size() != 5:
		return _fail("headless audio should build the bounded synthesized tone set")
	for tone_value in tone_library.values():
		var tone := tone_value as AudioStreamWAV
		if tone == null or tone.data.is_empty() or tone.mix_rate != 22050 or tone.stereo:
			return _fail("generated tones should be short mono PCM audio streams")
	if not _verify_kind_mappings(presentation, actors, tank_id):
		return false
	presentation.call("clear_all")
	presentation.call("route_projected_event", {"kind": "damage", "target_id": tank_id}, actors)
	presentation.call("clear_actor", tank_id)
	if int(presentation.call("active_effect_count")) != 0 or int(presentation.call("sound_playing_count")) != 0:
		return _fail("despawning an actor should clear only its effect and any sound bound to it")
	presentation.call("route_projected_event", {"kind": "shield_absorbed", "target_id": tank_id, "amount": 3}, actors)
	var effect_count := int(presentation.call("active_effect_count"))
	var requests := int(presentation.call("sound_request_count"))
	var remaining := float(presentation.call("effect_remaining_for_test"))
	ActorVisualAdapter.start_feedback_motion(actors.get(tank_id) as CharacterBody3D, "damage")
	var tank := actors.get(tank_id) as CharacterBody3D
	var motion_remaining := float(tank.get_meta("visual_motion_remaining", 0.0))
	main.call("_pause_game")
	presentation.call("advance", 0.5, actors)
	ActorVisualAdapter.advance(tank, 0.5)
	if int(presentation.call("active_effect_count")) != effect_count or not is_equal_approx(float(presentation.call("effect_remaining_for_test")), remaining):
		return _fail("combat effect lifetime should freeze while paused")
	if not is_equal_approx(float(tank.get_meta("visual_motion_remaining", 0.0)), motion_remaining):
		return _fail("actor motion time should freeze while paused")
	if int(presentation.call("sound_request_count")) != requests or not bool(presentation.call("is_paused")):
		return _fail("pause should stop active sounds without replaying them on resume")
	main.call("_resume_game")
	main.call("_clear_combat_presentations")
	if int(presentation.call("active_effect_count")) != 0 or int(presentation.call("sound_playing_count")) != 0 or str(tank.get_meta("visual_motion_kind", "")) != "" or float(tank.get_meta("visual_flash_remaining", 0.0)) != 0.0:
		return _fail("reset/load clear should remove effects, stop sounds, and clear actor motion")
	main.set("_load_sync_pending", true)
	main.call("_route_combat_feedback_event", {"kind": "heal", "target_id": tank_id, "amount": 4})
	main.set("_load_sync_pending", false)
	if int(presentation.call("active_effect_count")) != 0:
		return _fail("pending spatial synchronization should reject presentation updates")
	return true


func _verify_kind_mappings(presentation: Node, actors: Dictionary, tank_id: int) -> bool:
	var cases: Array[Dictionary] = [
		{"event": {"kind": "shield_absorbed", "target_id": tank_id, "amount": 3}, "style": "barrier", "sound": "barrier"},
		{"event": {"kind": "cleansed", "target_id": tank_id}, "style": "rescue", "sound": "revive"},
		{"event": {"kind": "revived", "target_id": tank_id}, "style": "rescue", "sound": "revive"},
		{"event": {"kind": "cast_completed", "source_id": tank_id}, "style": "cast", "sound": "cast"},
		{"event": {"kind": "knocked_out", "target_id": tank_id}, "style": "impact", "sound": "impact"},
	]
	for test_case in cases:
		presentation.call("clear_all")
		var request_count := int(presentation.call("sound_request_count"))
		var event: Dictionary = test_case["event"]
		if not bool(presentation.call("route_projected_event", event, actors)):
			return _fail("projected kind %s should map to one visual event" % str(event.get("kind", "")))
		if str(presentation.call("effect_style_for_last_event")) != str(test_case["style"]):
			return _fail("projected kind %s should use its documented visual family" % str(event.get("kind", "")))
		if str(presentation.call("last_sound_kind")) != str(test_case["sound"]) or int(presentation.call("sound_request_count")) != request_count + 1:
			return _fail("projected kind %s should request only its mapped short sound" % str(event.get("kind", "")))
	presentation.call("clear_all")
	var status_requests := int(presentation.call("sound_request_count"))
	var status_event := {"kind": "status_applied", "target_id": tank_id, "classification": "harmful", "remaining_ticks": 800, "stacks": 9}
	if not bool(presentation.call("route_projected_event", status_event, actors)) or str(presentation.call("effect_style_for_last_event")) != "generic_status":
		return _fail("status feedback should use only its generic visual family")
	if int(presentation.call("sound_request_count")) != status_requests:
		return _fail("status feedback should not add sound cues from classification, duration, or stacks")
	return true


func _verify_settings(main: Node, hud: CanvasLayer) -> bool:
	var store := GameSettings.new()
	var defaults: Dictionary = store.call("default_settings")
	if defaults.get("sfx_volume") != 50 or defaults.get("sfx_muted") != false:
		return _fail("SFX settings should default to 50 percent and unmuted")
	var legacy := ConfigFile.new()
	legacy.set_value("display", "fps_limit", 60)
	var legacy_path := "user://HealerDuty/phase8ic-legacy-settings.cfg"
	if legacy.save(legacy_path) != OK:
		return _fail("legacy settings fixture should be writable")
	var loaded: Dictionary = store.call("load_settings", legacy_path)
	if loaded.get("sfx_volume") != 50 or loaded.get("sfx_muted") != false:
		return _fail("old settings files should gain SFX defaults on load")
	var invalid_audio := ConfigFile.new()
	invalid_audio.set_value("audio", "sfx_volume", 140)
	invalid_audio.set_value("audio", "sfx_muted", "yes")
	if invalid_audio.save(legacy_path) != OK or store.call("load_settings", legacy_path) != defaults:
		return _fail("invalid SFX settings should fall back to documented defaults")
	var changed := defaults.duplicate(true)
	changed["sfx_volume"] = 73
	changed["sfx_muted"] = true
	var settings_path := "user://HealerDuty/phase8ic-settings.cfg"
	if not bool(store.call("save_settings", settings_path, changed)) or store.call("load_settings", settings_path) != changed:
		return _fail("SFX settings should persist separately from save v1")
	var settings_probe := SettingsStoreProbe.new()
	var original_store: Object = main.get("_settings_store")
	main.set("_settings_store", settings_probe)
	main.call("_save_and_apply_settings", changed)
	var presentation: Node = main.get("combat_presentation")
	if settings_probe.saved_settings != changed or not bool(presentation.call("audio_muted")) or int(presentation.call("audio_volume_percent")) != 73:
		return _fail("pause settings changes should persist and immediately reach audio presentation")
	var request_count := int(presentation.call("sound_request_count"))
	var actors: Dictionary = main.get("actor_nodes_by_id")
	var tank_id := int((main.get("entity_ids_by_role") as Dictionary).get("tank", -1))
	presentation.call("route_projected_event", {"kind": "heal", "target_id": tank_id}, actors)
	if int(presentation.call("sound_request_count")) != request_count:
		return _fail("muting should prevent new sound playback requests")
	presentation.call("clear_all")
	var pause_menu := hud.get_node("Layout/PauseMenu") as Control
	var volume := pause_menu.find_child("SfxVolume", true, false) as HSlider
	var mute := pause_menu.find_child("SfxMuted", true, false) as CheckButton
	if volume == null or mute == null or not is_equal_approx(volume.value, 73.0) or not mute.button_pressed:
		return _fail("pause settings should expose the saved SFX volume and mute controls (volume=%s mute=%s)" % [str(volume.value if volume != null else "missing"), str(mute.button_pressed if mute != null else "missing")])
	main.set("_settings_store", original_store)
	main.call("_apply_game_settings", defaults)
	hud.call("set_settings", defaults)
	DirAccess.remove_absolute(ProjectSettings.globalize_path(legacy_path))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(settings_path))
	return true


func _fail(message: String) -> bool:
	push_error("PHASE8IC_VERIFY_FAIL " + message)
	return false


func _finish(code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	quit(code)
