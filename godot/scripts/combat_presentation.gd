extends Node3D
class_name CombatPresentation

const ActorVisualAdapter = preload("res://scripts/actor_visual_adapter.gd")
const EFFECT_SLOT_COUNT := 10
const SOUND_VOICE_COUNT := 3
const SOUND_THROTTLE_SECONDS := 0.12
const EFFECT_DURATION := 0.48
const AUDIO_RATE := 22050

var _effect_slots: Array[Dictionary] = []
var _sound_players: Array[AudioStreamPlayer] = []
var _sound_cooldowns: Dictionary = {}
var _audio_volume_percent := 50
var _audio_muted := false
var _gameplay_paused := false
var _sound_request_count := 0
var _last_sound_kind := ""
var _last_effect_style := ""


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	set_process(false)
	set_physics_process(false)
	_build_effect_pool()
	_build_sound_pool()


func _build_effect_pool() -> void:
	var ring_mesh := TorusMesh.new()
	ring_mesh.inner_radius = 0.43
	ring_mesh.outer_radius = 0.55
	ring_mesh.ring_segments = 16
	ring_mesh.rings = 5
	for index in range(EFFECT_SLOT_COUNT):
		var effect := Node3D.new()
		effect.name = "EffectSlot%d" % index
		effect.visible = false
		var ring := MeshInstance3D.new()
		ring.name = "Ring"
		ring.mesh = ring_mesh
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var material := _new_effect_material(Color.WHITE)
		ring.material_override = material
		effect.add_child(ring)
		var motes: Array[MeshInstance3D] = []
		var mote_mesh := SphereMesh.new()
		mote_mesh.radius = 0.055
		mote_mesh.height = 0.11
		mote_mesh.radial_segments = 6
		mote_mesh.rings = 3
		for mote_index in range(3):
			var mote := MeshInstance3D.new()
			mote.name = "Mote%d" % mote_index
			mote.mesh = mote_mesh
			mote.position = Vector3(cos(float(mote_index) * TAU / 3.0) * 0.3, 0.12, sin(float(mote_index) * TAU / 3.0) * 0.3)
			mote.material_override = _new_effect_material(Color.WHITE)
			mote.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			effect.add_child(mote)
			motes.append(mote)
		add_child(effect)
		_effect_slots.append({"node": effect, "ring": ring, "material": material, "motes": motes, "actor_id": -1, "style": "", "color": Color.WHITE, "elapsed": 0.0, "duration": EFFECT_DURATION, "active": false})


func _new_effect_material(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	material.albedo_color = color
	return material


func _build_sound_pool() -> void:
	var tones := {
		"heal": _make_tone(660.0, 0.14),
		"barrier": _make_tone(520.0, 0.12),
		"impact": _make_tone(185.0, 0.10),
		"cast": _make_tone(880.0, 0.12),
		"revive": _make_tone(740.0, 0.18),
	}
	for index in range(SOUND_VOICE_COUNT):
		var player := AudioStreamPlayer.new()
		player.name = "SfxVoice%d" % index
		player.process_mode = Node.PROCESS_MODE_ALWAYS
		player.max_polyphony = 1
		player.volume_linear = 0.5
		add_child(player)
		_sound_players.append(player)
		player.set_meta("tone_library", tones)


func _make_tone(frequency: float, duration: float) -> AudioStreamWAV:
	var frame_count := int(float(AUDIO_RATE) * duration)
	var pcm := PackedByteArray()
	pcm.resize(frame_count * 2)
	for frame in range(frame_count):
		var phase := TAU * frequency * float(frame) / float(AUDIO_RATE)
		var attack := minf(1.0, float(frame) / maxf(1.0, float(AUDIO_RATE) * 0.012))
		var release := minf(1.0, float(frame_count - frame) / maxf(1.0, float(AUDIO_RATE) * 0.032))
		var envelope := minf(attack, release)
		var sample := int(sin(phase) * envelope * 0.16 * 32767.0)
		pcm[frame * 2] = sample & 0xff
		pcm[frame * 2 + 1] = (sample >> 8) & 0xff
	var stream := AudioStreamWAV.new()
	stream.format = AudioStreamWAV.FORMAT_16_BITS
	stream.mix_rate = AUDIO_RATE
	stream.stereo = false
	stream.data = pcm
	return stream


func set_audio_settings(volume_percent: int, muted: bool) -> void:
	_audio_volume_percent = clampi(volume_percent, 0, 100)
	_audio_muted = muted
	for player in _sound_players:
		player.volume_linear = float(_audio_volume_percent) / 100.0
	if _audio_muted or _audio_volume_percent == 0:
		_stop_sounds()


func set_gameplay_paused(paused_value: bool) -> void:
	_gameplay_paused = paused_value
	if _gameplay_paused:
		_stop_sounds()


func route_projected_event(event: Dictionary, actor_nodes: Dictionary) -> bool:
	if _gameplay_paused or get_tree() == null or get_tree().paused:
		return false
	var kind := str(event.get("kind", ""))
	if kind == "cast_cancelled":
		var caster_id := int(event.get("source_id", -1))
		var caster := actor_nodes.get(caster_id) as CharacterBody3D
		if caster != null and is_instance_valid(caster):
			ActorVisualAdapter.start_feedback_motion(caster, kind)
		return false
	var style := _style_for_kind(kind)
	if style.is_empty():
		return false
	var actor_id := int(event.get("target_id", -1))
	if kind in ["cast_started", "cast_completed", "cast_cancelled", "request_rejected"]:
		actor_id = int(event.get("source_id", actor_id))
	var actor := actor_nodes.get(actor_id) as CharacterBody3D
	if actor == null or not is_instance_valid(actor) or actor.is_queued_for_deletion():
		return false
	if kind in ["cast_started", "cast_completed", "cast_cancelled", "damage"]:
		ActorVisualAdapter.start_feedback_motion(actor, kind)
	_last_effect_style = style
	_activate_effect(actor_id, actor.global_position + Vector3.UP * 0.22, style)
	var sound_kind := _sound_for_kind(kind)
	if not sound_kind.is_empty():
		_request_sound(sound_kind, actor_id)
	return true


func _style_for_kind(kind: String) -> String:
	match kind:
		"heal": return "heal"
		"shield_absorbed": return "barrier"
		"revived", "cleansed": return "rescue"
		"damage", "knocked_out": return "impact"
		"cast_started", "cast_completed": return "cast"
		"status_applied", "status_removed": return "generic_status"
		_: return ""


func _sound_for_kind(kind: String) -> String:
	match kind:
		"heal": return "heal"
		"shield_absorbed": return "barrier"
		"damage", "knocked_out": return "impact"
		"cast_completed": return "cast"
		"revived", "cleansed": return "revive"
		_: return ""


func _style_color(style: String) -> Color:
	match style:
		"heal": return Color("#56e58c")
		"barrier": return Color("#54cfff")
		"rescue": return Color("#e6f4c5")
		"impact": return Color("#ff965c")
		"cast": return Color("#92ddff")
		"generic_status": return Color("#d6dfd4")
		_: return Color.WHITE


func _activate_effect(actor_id: int, world_position: Vector3, style: String) -> void:
	var available := -1
	var oldest_elapsed := -INF
	for index in range(_effect_slots.size()):
		var slot: Dictionary = _effect_slots[index]
		if not bool(slot["active"]):
			available = index
			break
		if float(slot["elapsed"]) > oldest_elapsed:
			oldest_elapsed = float(slot["elapsed"])
			available = index
	if available < 0:
		return
	var slot: Dictionary = _effect_slots[available]
	var color := _style_color(style)
	var node := slot["node"] as Node3D
	var ring := slot["ring"] as MeshInstance3D
	var motes: Array = slot["motes"]
	node.global_position = world_position
	node.scale = Vector3.ONE * 0.72
	node.visible = true
	(slot["material"] as StandardMaterial3D).albedo_color = color
	var show_motes := style in ["heal", "rescue"]
	for mote in motes:
		(mote as MeshInstance3D).visible = show_motes
		var mote_material := (mote as MeshInstance3D).material_override as StandardMaterial3D
		mote_material.albedo_color = color
	ring.visible = true
	slot["actor_id"] = actor_id
	slot["style"] = style
	slot["color"] = color
	slot["elapsed"] = 0.0
	slot["duration"] = EFFECT_DURATION
	slot["active"] = true
	_effect_slots[available] = slot


func advance(delta: float, _actor_nodes: Dictionary = {}) -> void:
	if _gameplay_paused or (get_tree() != null and get_tree().paused):
		return
	var step := maxf(0.0, delta)
	for key in _sound_cooldowns.keys():
		_sound_cooldowns[key] = maxf(0.0, float(_sound_cooldowns[key]) - step)
	for index in range(_effect_slots.size()):
		var slot: Dictionary = _effect_slots[index]
		if not bool(slot["active"]):
			continue
		slot["elapsed"] = float(slot["elapsed"]) + step
		var progress := clampf(float(slot["elapsed"]) / float(slot["duration"]), 0.0, 1.0)
		var node := slot["node"] as Node3D
		node.scale = Vector3.ONE * (0.72 + progress * 0.55)
		var base_color: Color = slot["color"]
		var alpha := 1.0 - progress
		(slot["material"] as StandardMaterial3D).albedo_color = Color(base_color.r, base_color.g, base_color.b, alpha)
		for mote in slot["motes"]:
			var mote_node := mote as MeshInstance3D
			var mote_material := mote_node.material_override as StandardMaterial3D
			mote_material.albedo_color = Color(base_color.r, base_color.g, base_color.b, alpha)
		if progress >= 1.0:
			_deactivate_slot(slot)
		_effect_slots[index] = slot


func _request_sound(kind: String, actor_id: int) -> void:
	if _gameplay_paused or _audio_muted or _audio_volume_percent <= 0:
		return
	if float(_sound_cooldowns.get(kind, 0.0)) > 0.0:
		return
	var available: AudioStreamPlayer
	for player in _sound_players:
		if not player.playing:
			available = player
			break
	if available == null:
		return
	var tone_library: Dictionary = _sound_players[0].get_meta("tone_library", {})
	var stream := tone_library.get(kind) as AudioStreamWAV
	if stream == null:
		return
	available.stream = stream
	available.volume_linear = float(_audio_volume_percent) / 100.0
	available.set_meta("sfx_actor_id", actor_id)
	available.play()
	_sound_request_count += 1
	_last_sound_kind = kind
	_sound_cooldowns[kind] = SOUND_THROTTLE_SECONDS


func _stop_sounds() -> void:
	for player in _sound_players:
		player.stop()
		player.set_meta("sfx_actor_id", -1)


func clear_all() -> void:
	for index in range(_effect_slots.size()):
		var slot: Dictionary = _effect_slots[index]
		_deactivate_slot(slot)
		_effect_slots[index] = slot
	_stop_sounds()
	_sound_cooldowns.clear()
	_last_effect_style = ""


func clear_actor(actor_id: int) -> void:
	for index in range(_effect_slots.size()):
		var slot: Dictionary = _effect_slots[index]
		if bool(slot["active"]) and int(slot["actor_id"]) == actor_id:
			_deactivate_slot(slot)
			_effect_slots[index] = slot
	for player in _sound_players:
		if int(player.get_meta("sfx_actor_id", -1)) == actor_id:
			player.stop()
			player.set_meta("sfx_actor_id", -1)


func _deactivate_slot(slot: Dictionary) -> void:
	var node := slot["node"] as Node3D
	node.visible = false
	slot["actor_id"] = -1
	slot["style"] = ""
	slot["color"] = Color.WHITE
	slot["elapsed"] = 0.0
	slot["duration"] = EFFECT_DURATION
	slot["active"] = false


func active_effect_count() -> int:
	var active := 0
	for slot in _effect_slots:
		if bool(slot["active"]):
			active += 1
	return active


func effect_slot_count() -> int:
	return _effect_slots.size()


func effect_style_for_last_event() -> String:
	return _last_effect_style


func effect_remaining_for_test() -> float:
	for slot in _effect_slots:
		if bool(slot["active"]):
			return maxf(0.0, float(slot["duration"]) - float(slot["elapsed"]))
	return 0.0


func sound_request_count() -> int:
	return _sound_request_count


func last_sound_kind() -> String:
	return _last_sound_kind


func sound_playing_count() -> int:
	var count := 0
	for player in _sound_players:
		if player.playing:
			count += 1
	return count


func is_paused() -> bool:
	return _gameplay_paused


func audio_muted() -> bool:
	return _audio_muted


func audio_volume_percent() -> int:
	return _audio_volume_percent


func retained_projection_is_minimal() -> bool:
	for slot in _effect_slots:
		for key in ["event", "status_name", "classification", "remaining_ticks", "stacks", "amount", "custom_private"]:
			if slot.has(key):
				return false
	return true
