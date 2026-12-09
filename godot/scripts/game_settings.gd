extends RefCounted

const SETTINGS_PATH := "user://HealerDuty/settings.cfg"
const FPS_LIMITS := [0, 30, 60, 120]
const FOLLOW_RATE_MIN := 1.0
const FOLLOW_RATE_MAX := 10.0
const ZOOM_SENSITIVITY_MIN := 0.5
const ZOOM_SENSITIVITY_MAX := 5.0
const HP_WARNING_MIN := 5
const HP_WARNING_MAX := 30


func default_settings() -> Dictionary:
	return {
		"fullscreen": false,
		"fps_limit": 60,
		"camera_follow_rate": 10.0,
		"zoom_sensitivity": 2.0,
		"hp_warning_threshold": 10,
		"sfx_volume": 50,
		"sfx_muted": false,
		"player_behavior_slot_id": "",
		"player_growth_slot_id": "",
	}


func load_settings(path: String = SETTINGS_PATH) -> Dictionary:
	var settings := default_settings()
	var config := ConfigFile.new()
	var error := config.load(path)
	if error != OK:
		return settings
	var fullscreen: Variant = config.get_value("display", "fullscreen", settings["fullscreen"])
	if typeof(fullscreen) == TYPE_BOOL:
		settings["fullscreen"] = fullscreen
	var fps_limit: Variant = config.get_value("display", "fps_limit", settings["fps_limit"])
	if typeof(fps_limit) == TYPE_INT and fps_limit in FPS_LIMITS:
		settings["fps_limit"] = fps_limit
	var follow_rate: Variant = config.get_value("camera", "follow_rate", settings["camera_follow_rate"])
	if _is_number(follow_rate) and is_finite(float(follow_rate)) and float(follow_rate) >= FOLLOW_RATE_MIN and float(follow_rate) <= FOLLOW_RATE_MAX:
		settings["camera_follow_rate"] = float(follow_rate)
	var zoom_sensitivity: Variant = config.get_value("camera", "zoom_sensitivity", settings["zoom_sensitivity"])
	if _is_number(zoom_sensitivity) and is_finite(float(zoom_sensitivity)) and float(zoom_sensitivity) >= ZOOM_SENSITIVITY_MIN and float(zoom_sensitivity) <= ZOOM_SENSITIVITY_MAX:
		settings["zoom_sensitivity"] = float(zoom_sensitivity)
	var hp_warning_threshold: Variant = config.get_value("hud", "hp_warning_threshold", settings["hp_warning_threshold"])
	if typeof(hp_warning_threshold) == TYPE_INT and hp_warning_threshold >= HP_WARNING_MIN and hp_warning_threshold <= HP_WARNING_MAX:
		settings["hp_warning_threshold"] = hp_warning_threshold
	var sfx_volume: Variant = config.get_value("audio", "sfx_volume", settings["sfx_volume"])
	if typeof(sfx_volume) == TYPE_INT and sfx_volume >= 0 and sfx_volume <= 100:
		settings["sfx_volume"] = sfx_volume
	var sfx_muted: Variant = config.get_value("audio", "sfx_muted", settings["sfx_muted"])
	if typeof(sfx_muted) == TYPE_BOOL:
		settings["sfx_muted"] = sfx_muted
	var behavior_slot: Variant = config.get_value("routines", "player_behavior_slot_id", settings["player_behavior_slot_id"])
	if behavior_slot is String and _is_slot_id_valid(behavior_slot):
		settings["player_behavior_slot_id"] = behavior_slot
	var growth_slot: Variant = config.get_value("routines", "player_growth_slot_id", settings["player_growth_slot_id"])
	if growth_slot is String and _is_slot_id_valid(growth_slot):
		settings["player_growth_slot_id"] = growth_slot
	return settings


func save_settings(path: String, settings: Dictionary) -> bool:
	if not _settings_are_valid(settings):
		return false
	var directory := ProjectSettings.globalize_path(path.get_base_dir())
	if not DirAccess.dir_exists_absolute(directory) and DirAccess.make_dir_recursive_absolute(directory) != OK:
		return false
	var config := ConfigFile.new()
	config.set_value("display", "fullscreen", settings["fullscreen"])
	config.set_value("display", "fps_limit", settings["fps_limit"])
	config.set_value("camera", "follow_rate", settings["camera_follow_rate"])
	config.set_value("camera", "zoom_sensitivity", settings["zoom_sensitivity"])
	config.set_value("hud", "hp_warning_threshold", settings["hp_warning_threshold"])
	config.set_value("audio", "sfx_volume", settings["sfx_volume"])
	config.set_value("audio", "sfx_muted", settings["sfx_muted"])
	config.set_value("routines", "player_behavior_slot_id", str(settings.get("player_behavior_slot_id", "")))
	config.set_value("routines", "player_growth_slot_id", str(settings.get("player_growth_slot_id", "")))
	return config.save(path) == OK


func _settings_are_valid(settings: Dictionary) -> bool:
	if not settings.has_all(["fullscreen", "fps_limit", "camera_follow_rate", "zoom_sensitivity", "hp_warning_threshold", "sfx_volume", "sfx_muted"]):
		return false
	return typeof(settings["fullscreen"]) == TYPE_BOOL \
		and typeof(settings["fps_limit"]) == TYPE_INT \
		and settings["fps_limit"] in FPS_LIMITS \
		and _is_number(settings["camera_follow_rate"]) \
		and is_finite(float(settings["camera_follow_rate"])) \
		and float(settings["camera_follow_rate"]) >= FOLLOW_RATE_MIN \
		and float(settings["camera_follow_rate"]) <= FOLLOW_RATE_MAX \
		and _is_number(settings["zoom_sensitivity"]) \
		and is_finite(float(settings["zoom_sensitivity"])) \
		and float(settings["zoom_sensitivity"]) >= ZOOM_SENSITIVITY_MIN \
		and float(settings["zoom_sensitivity"]) <= ZOOM_SENSITIVITY_MAX \
		and typeof(settings["hp_warning_threshold"]) == TYPE_INT \
		and settings["hp_warning_threshold"] >= HP_WARNING_MIN \
		and settings["hp_warning_threshold"] <= HP_WARNING_MAX \
		and typeof(settings["sfx_volume"]) == TYPE_INT \
		and settings["sfx_volume"] >= 0 \
		and settings["sfx_volume"] <= 100 \
		and typeof(settings["sfx_muted"]) == TYPE_BOOL \
		and (not settings.has("player_behavior_slot_id") or (typeof(settings["player_behavior_slot_id"]) == TYPE_STRING and _is_slot_id_valid(settings["player_behavior_slot_id"]))) \
		and (not settings.has("player_growth_slot_id") or (typeof(settings["player_growth_slot_id"]) == TYPE_STRING and _is_slot_id_valid(settings["player_growth_slot_id"])))


func _is_slot_id_valid(value: String) -> bool:
	if value.is_empty():
		return true
	if value.length() > 64:
		return false
	for character_code in value.to_ascii_buffer():
		if not ((character_code >= 48 and character_code <= 57) or (character_code >= 65 and character_code <= 90) or (character_code >= 97 and character_code <= 122) or character_code in [45, 46, 95]):
			return false
	return true


func _is_number(value: Variant) -> bool:
	return typeof(value) in [TYPE_INT, TYPE_FLOAT]
