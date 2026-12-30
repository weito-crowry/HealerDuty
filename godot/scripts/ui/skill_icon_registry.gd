extends RefCounted

const SKILL_ICON_PATHS := {
	"al_heal": "res://assets/ui/skills/basic_heal.svg",
	"al_heal_rank_1": "res://assets/ui/skills/basic_heal.svg",
	"al_heal_rank_2": "res://assets/ui/skills/greater_heal.svg",
	"al_holylight": "res://assets/ui/skills/holy_light.svg",
	"al_ruwach": "res://assets/ui/skills/ruwach.svg",
	"quick_heal": "res://assets/ui/skills/quick_heal.svg",
	"magic_bolt": "res://assets/ui/skills/magic_bolt.svg",
	"regen": "res://assets/ui/skills/regen.svg",
	"barrier": "res://assets/ui/skills/barrier.svg",
	"custom_damage_blessing": "res://assets/ui/skills/blessing.svg",
	"al_blessing": "res://assets/ui/skills/blessing.svg",
	"al_incagi": "res://assets/ui/skills/increase_agi.svg",
	"al_decagi": "res://assets/ui/skills/decrease_agi.svg",
	"protection": "res://assets/ui/skills/protection.svg",
	"poison": "res://assets/ui/skills/poison.svg",
	"cleanse": "res://assets/ui/skills/cleanse.svg",
	"resurrection": "res://assets/ui/skills/resurrection.svg",
	"meditation": "res://assets/ui/skills/meditation.svg",
	"taunt": "res://assets/ui/skills/taunt.svg",
	"fade": "res://assets/ui/skills/fade.svg",
}

const PERCEPTION_ICON_PATHS := {
	"hp_basic": "res://assets/ui/perception/hp_basic.svg",
	"hp_precise": "res://assets/ui/perception/hp_precise.svg",
	"mana_basic": "res://assets/ui/perception/mana_basic.svg",
	"mana_precise": "res://assets/ui/perception/mana_precise.svg",
	"statuses_basic": "res://assets/ui/perception/statuses_basic.svg",
	"statuses_precise": "res://assets/ui/perception/statuses_precise.svg",
	"threat_basic": "res://assets/ui/perception/threat_basic.svg",
	"threat_precise": "res://assets/ui/perception/threat_precise.svg",
	"telegraph_basic": "res://assets/ui/perception/telegraph_basic.svg",
	"telegraph_precise": "res://assets/ui/perception/telegraph_precise.svg",
}

const STATUS_SKILL_ICONS := {
	"regeneration": "regen",
	"barrier": "barrier",
	"blessing": "custom_damage_blessing",
	"al_blessing": "al_blessing",
	"al_ruwach": "al_ruwach",
	"increase_agi": "al_incagi",
	"decrease_agi": "al_decagi",
	"protection": "protection",
}

const STATUS_ICON_PATHS := {
	"none": "res://assets/ui/skills/status_none.svg",
	"present": "res://assets/ui/skills/status_present.svg",
	"unknown": "res://assets/ui/skills/status_unknown.svg",
	"beneficial": "res://assets/ui/skills/status_beneficial.svg",
	"harmful": "res://assets/ui/skills/status_harmful.svg",
}

static var _texture_cache: Dictionary = {}


static func skill_icon_path(skill_id: String, rank: int = 0) -> String:
	var rank_key := "%s_rank_%d" % [skill_id, rank]
	return str(SKILL_ICON_PATHS.get(rank_key, SKILL_ICON_PATHS.get(skill_id, STATUS_ICON_PATHS["unknown"])))


static func skill_icon(skill_id: String, rank: int = 0) -> Texture2D:
	return _texture(skill_icon_path(skill_id, rank))


static func perception_icon(axis: String, tier: String) -> Texture2D:
	var key := axis + "_" + tier
	return _texture(str(PERCEPTION_ICON_PATHS.get(key, STATUS_ICON_PATHS["unknown"])))


static func status_icon_key(status_id: String, classification: String) -> String:
	if STATUS_SKILL_ICONS.has(status_id):
		return "skill:" + str(STATUS_SKILL_ICONS[status_id])
	if status_id == "poison":
		return "generic:harmful"
	if classification == "beneficial" or classification == "harmful":
		return "generic:" + classification
	return "generic:unknown"


static func status_icon(status_id: String, classification: String) -> Texture2D:
	var key := status_icon_key(status_id, classification)
	if key.begins_with("skill:"):
		return skill_icon(key.trim_prefix("skill:"))
	return _texture(str(STATUS_ICON_PATHS.get(key.trim_prefix("generic:"), STATUS_ICON_PATHS["unknown"])))


static func status_marker(present: bool) -> Texture2D:
	return _texture(str(STATUS_ICON_PATHS["present"] if present else STATUS_ICON_PATHS["none"]))


static func status_tooltip(status: Dictionary, tier: String) -> String:
	if tier == "none":
		return "状態あり（詳細未習得）" if bool(status.get("status_present", false)) else "状態なし"
	var lines := PackedStringArray([str(status.get("display_name", status.get("id", "状態")))])
	var classification := str(status.get("classification", ""))
	if classification in ["beneficial", "harmful"]:
		lines.append("分類: " + ("有益" if classification == "beneficial" else "有害"))
	if tier == "precise":
		if status.has("remaining_ticks"):
			lines.append("残り: %.2f秒" % (float(status["remaining_ticks"]) / 20.0))
		if status.has("stacks"):
			lines.append("stack: %d" % int(status["stacks"]))
		if status.has("remaining_shield"):
			lines.append("盾残量: %d" % int(status["remaining_shield"]))
	return "\n".join(lines)


static func status_entries(entity: Dictionary, tier: String) -> Array[Dictionary]:
	if tier == "none":
		return [{
			"id": "__presence__",
			"texture": status_marker(bool(entity.get("status_present", false))),
			"tooltip": status_tooltip({"status_present": bool(entity.get("status_present", false))}, "none"),
		}]
	var entries: Array[Dictionary] = []
	var seen: Dictionary = {}
	for value in entity.get("statuses", []):
		if not value is Dictionary:
			continue
		var status_id := str(value.get("id", ""))
		if status_id.is_empty() or seen.has(status_id):
			continue
		seen[status_id] = true
		var status: Dictionary = value
		entries.append({
			"id": status_id,
			"texture": status_icon(status_id, str(status.get("classification", ""))),
			"tooltip": status_tooltip(status, tier),
		})
	return entries


static func _texture(path: String) -> Texture2D:
	if not _texture_cache.has(path):
		_texture_cache[path] = load(path) as Texture2D
	return _texture_cache[path] as Texture2D
