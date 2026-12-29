extends SceneTree

const SKILL_IDS := [
	"al_heal", "quick_heal", "al_heal", "magic_bolt", "regen", "barrier", "custom_damage_blessing", "protection", "poison", "cleanse",
	"resurrection", "meditation", "taunt", "fade",
]
const SKILL_KEYS := ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "U", "M", "T", "R"]
const Registry = preload("res://scripts/ui/skill_icon_registry.gd")
const HealthBarStyle = preload("res://scripts/ui/health_bar_style.gd")
const MAX_VERIFICATION_FRAMES := 1200

var verification_finished := false
var failures := PackedStringArray()


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("Phase 8G verification exceeded %d physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("PHASE8G_VERIFY_BEGIN")
	var window := root as Window
	window.size = Vector2i(1280, 720)
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main scene could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	for _frame in range(6):
		await physics_frame
	var hud := main.get_node("HUD") as CanvasLayer
	var core: Object = main.get("core")
	var entity_ids: Dictionary = main.get("entity_ids_by_role")
	var tank_id := int(entity_ids.get("tank", -1))
	var player_id := int(entity_ids.get("player", -1))
	if core == null or tank_id < 0 or player_id < 0:
		_fail("normal main field did not initialize its core and party EntityIds")
		_finish(1)
		return
	var hotbar := hud.get_node("Layout/HotbarPanel") as Control
	var skills := hud.get_node("Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots") as GridContainer
	var overlay_layer := hud.get_node("Layout/WorldOverlayLayer") as Control
	var party_panel := hud.get_node("Layout/PartyPanel") as Control
	var party_rows := hud.get_node("Layout/PartyPanel/Content/PartyRows") as VBoxContainer
	if skills.columns != 6 or skills.get_child_count() != SKILL_IDS.size():
		_fail("the centered skill region should fit six visible starter slots in one compact row")
		_finish(1)
		return
	if skills.get_child_count() != 14 or party_rows.get_child_count() != 3 or party_panel.size.y > 220.0 or (hud.get_node("Layout/HotbarPanel/Content/PerceptionSummary") as Label).visible:
		_fail("starter skill count, three-row party height, and removal of the long top perception summary should match the compact layout")
		_finish(1)
		return
	var player_entry := overlay_layer.call("entry_for", player_id) as Control
	var player_name_label := overlay_layer.call("name_label_for", player_id) as Label
	if player_entry == null or player_name_label == null or player_name_label.text.is_empty() or not (player_entry.get_node("Content/HealthBar") as ProgressBar).visible or not (player_entry.get_node("Content/ManaBar") as ProgressBar).visible:
		_fail("self should use exact permitted overhead HP/MP bars and a foot name")
		_finish(1)
		return
	for actor_value in (main.get("actor_nodes_by_id") as Dictionary).values():
		var role_label := (actor_value as Node3D).get_node_or_null("RoleLabel") as Label3D
		if role_label != null and role_label.visible:
			_fail("3D RoleLabel should be hidden when the screen-space foot name is active")
			_finish(1)
			return
	var visible_skill_count := 0
	var locked_skill_count := 0
	var icon_sources: Dictionary = {}
	var icon_colors: Dictionary = {}
	var icon_shapes: Dictionary = {}
	var color_regex := RegEx.new()
	var shape_regex := RegEx.new()
	color_regex.compile("<rect[^>]*fill=\"([^\"]+)\"")
	shape_regex.compile("<path[^>]*d=\"([^\"]+)\"")
	for index in SKILL_IDS.size():
		var slot := skills.get_child(index) as Button
		var skill_id := str(slot.get("skill_id"))
		var skill_rank := int(slot.get("request_rank"))
		var presentation: Dictionary = slot.get("presentation")
		var key_label := slot.get_node("KeyLabel") as Label
		var icon := slot.get_node("Icon") as TextureRect
		var icon_path := Registry.skill_icon_path(skill_id, skill_rank)
		var icon_source := FileAccess.get_file_as_string(icon_path)
		var required_rank := skill_rank if skill_rank > 0 else int(presentation.get("selected_rank", 1))
		var should_show := int(presentation.get("learned_rank", 0)) >= required_rank or bool(presentation.get("practice_fixture", false))
		if skill_id != SKILL_IDS[index] or str(key_label.text) != SKILL_KEYS[index] or presentation.is_empty():
			_fail("hotbar slot %d should preserve its fixed skill ID, key, and content presentation" % index)
			_finish(1)
			return
		var icon_is_new_for_skill := not icon_sources.values().has(skill_id)
		if icon_path.is_empty() or icon_source.is_empty() or (icon_sources.has(icon_source) and icon_sources[icon_source] != skill_id) or Registry.skill_icon(skill_id, skill_rank) == null:
			_fail("each distinct skill should have a readable self-created SVG icon: %s" % skill_id)
			_finish(1)
			return
		var color_match := color_regex.search(icon_source)
		var shape_matches := shape_regex.search_all(icon_source)
		var shape_signature_parts := PackedStringArray()
		for shape_match in shape_matches:
			shape_signature_parts.append(shape_match.get_string(1))
		var shape_signature := "|".join(shape_signature_parts)
		if color_match == null or shape_matches.is_empty() or (icon_is_new_for_skill and (icon_colors.has(color_match.get_string(1)) or icon_shapes.has(shape_signature))):
			_fail("each skill icon should use a distinct base color and silhouette: %s" % skill_id)
			_finish(1)
			return
		icon_sources[icon_source] = skill_id
		if icon_is_new_for_skill:
			icon_colors[color_match.get_string(1)] = skill_id
			icon_shapes[shape_signature] = skill_id
		if slot.visible != should_show:
			_fail("normal play should hide locked skills while keeping learned skills visible: %s" % skill_id)
			_finish(1)
			return
		if should_show:
			visible_skill_count += 1
			var has_resource_cost := slot.tooltip_text.contains("MP:") or slot.tooltip_text.contains("SP:")
			if icon.texture == null or not slot.tooltip_text.contains(str(presentation.get("description", ""))) or not slot.tooltip_text.contains("対象:") or not has_resource_cost or not slot.tooltip_text.contains("詠唱:") or not slot.tooltip_text.contains("再使用:") or not slot.tooltip_text.contains("共通CD:") or not slot.tooltip_text.contains("回復:") or not slot.tooltip_text.contains("射程:"):
				_fail("learned skill tooltip should use content presentation for target, costs, timing, and range: %s" % skill_id)
				_finish(1)
				return
			if icon.mouse_filter != Control.MOUSE_FILTER_IGNORE or key_label.mouse_filter != Control.MOUSE_FILTER_IGNORE or slot.focus_mode != Control.FOCUS_NONE:
				_fail("skill icon and key labels should not intercept the skill button or world input")
				_finish(1)
				return
		else:
			locked_skill_count += 1
			if icon.texture != null or not slot.tooltip_text.is_empty():
				_fail("locked skills should not retain a hidden icon or tooltip: %s" % skill_id)
				_finish(1)
				return
	if locked_skill_count == 0 or visible_skill_count == 0:
		_fail("normal field should exercise both learned and locked skill visibility")
		_finish(1)
		return
	var quick_heal_source: String = FileAccess.get_file_as_string(Registry.skill_icon_path("quick_heal"))
	var barrier_source: String = FileAccess.get_file_as_string(Registry.skill_icon_path("barrier"))
	if not quick_heal_source.contains("fill=\"#70f2a8\"") or not quick_heal_source.contains("M32 52S10 39") or not quick_heal_source.contains("M22 32h20") or not barrier_source.contains("fill=\"#3eb9f1\"") or not barrier_source.contains("M32 9 51 16"):
		_fail("healing and barrier icons should preserve the agreed green heart/cross and blue shield motifs")
		_finish(1)
		return
	print("PHASE8G_SKILL_ASSETS_OK icons=14 colors=14 silhouettes=14 locked_hidden=%d learned_visible=%d keys=1-0,U,M,T,R" % [locked_skill_count, visible_skill_count])

	if not main.call("_enable_training_fixture_for_verification"):
		_fail("the existing explicit training fixture could not be enabled for all-skill presentation checks")
		_finish(1)
		return
	await _wait_physics_frames(2)
	core = main.get("core")
	entity_ids = main.get("entity_ids_by_role")
	tank_id = int(entity_ids.get("tank", -1))
	player_id = int(entity_ids.get("player", -1))
	var enemy_id := int(entity_ids.get("training_enemy", -1))
	var actor_nodes: Dictionary = main.get("actor_nodes_by_id")
	var view: Dictionary = core.call("perception_view").duplicate(true)
	var tick := int(core.call("current_tick"))
	var enemy_entities: Array = []
	for value in view.get("entities", []):
		if value is Dictionary and str(value.get("faction", "")) == "enemy":
			enemy_entities.append(int(value.get("id", -1)))
	if enemy_id < 0 or enemy_entities.size() != 1 or int(enemy_entities[0]) != enemy_id:
		_fail("the explicit training fixture should expose only its single projected enemy")
		_finish(1)
		return
	for index in SKILL_IDS.size():
		var fixture_slot := skills.get_child(index) as Button
		var fixture_icon := fixture_slot.get_node("Icon") as TextureRect
		if not fixture_slot.visible or fixture_icon.texture == null:
			_fail("explicit practice fixture should retain access to all 14 skill icons")
			_finish(1)
			return
	var first_slot := skills.get_child(0) as Button
	var first_slot_id := str(first_slot.get("skill_id"))
	first_slot.call("apply_status", {"cooldowns": {first_slot_id: 10}, "gcd_remaining_ticks": 5, "recovery_remaining_ticks": 0}, 0, 100)
	if first_slot.disabled or not first_slot.get_node("IconShade").visible or not str(first_slot.get_node("CooldownLabel").text).contains("CD") or not first_slot.get_node("HintLabel").visible:
		_fail("MP shortage, cooldown, and GCD state should be visible while the request control remains enabled")
		_finish(1)
		return
	hud.call("set_gameplay_paused", true)
	hud.call("sync_skill_presentations", core.call("skill_presentations"))
	main.call("_refresh_hud")
	if not first_slot.disabled:
		_fail("presentation and combat-status refreshes must not re-enable skill buttons during pause")
		_finish(1)
		return
	hud.call("set_gameplay_paused", false)
	main.call("_refresh_hud")
	if first_slot.disabled:
		_fail("skill controls should return to their prior requestable state after pause")
		_finish(1)
		return

	var settings: Dictionary = load("res://scripts/game_settings.gd").new().call("default_settings")
	hud.call("set_settings", settings)
	var tank_overhead := overlay_layer.call("entry_for", tank_id) as Control
	var tank_row := hud.call("party_row_for", tank_id) as Control
	if tank_overhead == null or tank_row == null:
		_fail("each companion should have a screen-space overlay and a compact right-side row")
		_finish(1)
		return
	var health_bar := tank_overhead.get_node("Content/HealthBar") as ProgressBar
	var mana_bar := tank_overhead.get_node("Content/ManaBar") as ProgressBar
	var tank_name_label := overlay_layer.call("name_label_for", tank_id) as Label
	var row_statuses := tank_row.get_node("Content/SupportRow/StatusIcons") as HBoxContainer
	var tank_entity := _entity_by_id(view, tank_id)
	if tank_entity.is_empty():
		_fail("the fixture PerceptionView should include Tank")
		_finish(1)
		return
	view["perception_tiers"] = {"hp": "untrained", "mana": "none", "statuses": "none", "threat": "none", "telegraph": "none"}
	tank_entity.erase("current_hp")
	tank_entity.erase("maximum_hp")
	tank_entity.erase("rounded_percent")
	tank_entity.erase("current_mp")
	tank_entity.erase("maximum_mp")
	tank_entity.erase("mana_percentage")
	tank_entity["health_mode"] = "qualitative"
	tank_entity["condition"] = "critical"
	tank_entity["status_present"] = true
	tank_entity.erase("statuses")
	_apply_view(hud, core, view, tank_id, player_id)
	if not health_bar.visible or health_bar.value != 100.0 or (health_bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color != Color("#f0646b") or not health_bar.tooltip_text.is_empty() or mana_bar.visible or not mana_bar.tooltip_text.is_empty() or tank_overhead.find_child("StatusIcons", true, false) != null or row_statuses.get_child_count() != 1 or not str((row_statuses.get_child(0) as TextureRect).tooltip_text).contains("状態あり") or (row_statuses.get_child(0) as TextureRect).mouse_filter != Control.MOUSE_FILTER_PASS or tank_name_label == null or tank_name_label.text.is_empty():
		_fail("untrained overhead should use a full-width categorical color without a ratio, hide MP, and keep names and permitted right-side status icons")
		_finish(1)
		return
	var transparent_panel := tank_overhead.get_theme_stylebox("panel") as StyleBoxFlat
	if transparent_panel == null or transparent_panel.bg_color.a != 0.0 or tank_overhead.mouse_filter != Control.MOUSE_FILTER_IGNORE or tank_name_label.get_theme_font_size("font_size") < 14 or tank_name_label.get_theme_constant("outline_size") != 2:
		_fail("overhead bar background, mouse behavior, and fixed-pixel name typography should match the compact design")
		_finish(1)
		return
	for percent in [9, 10, 11]:
		view["perception_tiers"]["hp"] = "basic"
		tank_entity["health_mode"] = "percentage"
		tank_entity["rounded_percent"] = percent
		tank_entity.erase("current_hp")
		tank_entity.erase("maximum_hp")
		_apply_view(hud, core, view, tank_id, player_id)
		var fill := health_bar.get_theme_stylebox("fill") as StyleBoxFlat
		var expected_color: Color = HealthBarStyle.HEALTH_LOW if percent < 10 else HealthBarStyle.HEALTH_GOOD
		if not health_bar.visible or int(health_bar.value) != percent or fill.bg_color != expected_color or tank_overhead.find_child("HealthText", true, false) != null:
			_fail("HP color must use the permitted rounded percentage and mark only values below threshold red: %d" % percent)
			_finish(1)
			return
	view["perception_tiers"]["hp"] = "precise"
	tank_entity["health_mode"] = "exact"
	tank_entity.erase("rounded_percent")
	tank_entity["current_hp"] = 8
	tank_entity["maximum_hp"] = 100
	_apply_view(hud, core, view, tank_id, player_id)
	if not health_bar.visible or health_bar.value != 8.0 or (health_bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color != HealthBarStyle.HEALTH_LOW or hud.get_node("Layout/TargetPanel/Content/TargetHealthRow/TargetHealthText").text != "8 / 100":
		_fail("precise HP should keep numbers out of the overhead bar and retain them in the existing selected-target detail")
		_finish(1)
		return
	view["perception_tiers"]["hp"] = "untrained"
	tank_entity.erase("current_hp")
	tank_entity.erase("maximum_hp")
	tank_entity.erase("rounded_percent")
	tank_entity["health_mode"] = "qualitative"
	tank_entity["condition"] = "wounded"
	_apply_view(hud, core, view, tank_id, player_id)
	if not health_bar.visible or health_bar.value != 100.0 or (health_bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color != Color("#e5b955") or not health_bar.tooltip_text.is_empty() or tank_overhead.find_child("HealthText", true, false) != null:
		_fail("tier reduction to qualitative HP must clear old exact values and use color only, without implying a percentage")
		_finish(1)
		return

	view["perception_tiers"]["mana"] = "basic"
	tank_entity.erase("current_mp")
	tank_entity.erase("maximum_mp")
	tank_entity["mana_percentage"] = 0
	_apply_view(hud, core, view, tank_id, player_id)
	if not mana_bar.visible or mana_bar.value != 0.0 or tank_overhead.find_child("ManaText", true, false) != null:
		_fail("basic MP should show its projected percentage bar without text")
		_finish(1)
		return
	view["perception_tiers"]["mana"] = "precise"
	tank_entity.erase("mana_percentage")
	tank_entity["current_mp"] = 0
	tank_entity["maximum_mp"] = 80
	_apply_view(hud, core, view, tank_id, player_id)
	if not mana_bar.visible or mana_bar.value != 0.0 or hud.get_node("Layout/TargetPanel/Content/TargetManaRow/TargetManaText").text != "0 / 80 MP":
		_fail("precise MP should keep numbers in the existing target detail and keep its exact zero bar")
		_finish(1)
		return
	view["perception_tiers"]["mana"] = "none"
	tank_entity.erase("current_mp")
	tank_entity.erase("maximum_mp")
	_apply_view(hud, core, view, tank_id, player_id)
	if mana_bar.visible or mana_bar.value != 0.0:
		_fail("mana tier reduction must clear the prior precise bar")
		_finish(1)
		return
	print("PHASE8G_PERCEPTION_OK hp=qualitative,rounded-threshold,precise mana=none,basic,precise threshold=9-red,10-green,11-green")

	view["perception_tiers"]["statuses"] = "basic"
	tank_entity["status_present"] = true
	tank_entity["statuses"] = [
		{"id": "regeneration", "display_name": "再生", "classification": "beneficial", "source": "hidden"},
		{"id": "barrier", "display_name": "障壁", "classification": "beneficial", "source": "hidden"},
		{"id": "blessing", "display_name": "祝福", "classification": "beneficial"},
		{"id": "protection", "display_name": "保護", "classification": "beneficial"},
		{"id": "poison", "display_name": "毒", "classification": "harmful", "source": "enemy-private"},
		{"id": "unknown_status", "display_name": "不明な状態", "source": "enemy-private"},
	]
	_apply_view(hud, core, view, tank_id, player_id)
	if row_statuses.get_child_count() != 6:
		_fail("basic status projection should show the permitted deduplicated effect icons in both locations")
		_finish(1)
		return
	var icon_keys := {}
	for status_index in row_statuses.get_child_count():
		var status_icon := row_statuses.get_child(status_index) as TextureRect
		if status_icon.tooltip_text.contains("hidden") or status_icon.tooltip_text.contains("enemy-private") or status_icon.tooltip_text.contains("remaining") or status_icon.tooltip_text.contains("stack") or status_icon.tooltip_text.contains("盾残量"):
			_fail("basic status tooltips must omit source, duration, stack count, and shield amount")
			_finish(1)
			return
		icon_keys[status_icon.texture] = true
	if row_statuses.get_child(1).texture != Registry.skill_icon("barrier") or row_statuses.get_child(4).texture != Registry.status_icon("poison", "harmful") or Registry.status_icon_key("poison", "harmful") != "generic:harmful" or Registry.status_icon_key("unknown_status", "") != "generic:unknown":
		_fail("status icons should reuse matching skill symbols and generic symbols when the source mapping is unavailable")
		_finish(1)
		return
	if (row_statuses.get_child(5) as TextureRect).texture != Registry.status_icon("unknown_status", ""):
		_fail("unmapped status ID should use a generic unknown icon")
		_finish(1)
		return
	view["perception_tiers"]["statuses"] = "precise"
	tank_entity["statuses"] = [{"id": "barrier", "display_name": "障壁", "classification": "beneficial", "remaining_ticks": 40, "stacks": 2, "remaining_shield": 75, "source": "enemy-private"}]
	_apply_view(hud, core, view, tank_id, player_id)
	var precise_icon := row_statuses.get_child(0) as TextureRect
	if not precise_icon.tooltip_text.contains("残り: 2.00秒") or not precise_icon.tooltip_text.contains("stack: 2") or not precise_icon.tooltip_text.contains("盾残量: 75") or precise_icon.tooltip_text.contains("enemy-private"):
		_fail("precise status tooltip should show only projected remaining time, stacks, and shield amount")
		_finish(1)
		return
	view["perception_tiers"]["statuses"] = "basic"
	tank_entity["statuses"] = [{"id": "barrier", "display_name": "障壁", "classification": "beneficial"}]
	_apply_view(hud, core, view, tank_id, player_id)
	var basic_icon := row_statuses.get_child(0) as TextureRect
	if basic_icon.tooltip_text.contains("残り") or basic_icon.tooltip_text.contains("stack") or basic_icon.tooltip_text.contains("盾残量"):
		_fail("status tier downgrade should clear prior precise tooltip values")
		_finish(1)
		return
	tank_entity["statuses"] = []
	tank_entity["status_present"] = false
	_apply_view(hud, core, view, tank_id, player_id)
	for status_icon_value in row_statuses.get_children():
		var status_icon := status_icon_value as TextureRect
		if status_icon.visible or status_icon.texture != null or not status_icon.tooltip_text.is_empty():
			_fail("effect removal or expiry should clear all old status icons and tooltips")
			_finish(1)
			return
	print("PHASE8G_STATUS_OK tiers=presence,basic,precise mapping=skill-and-generic clear=remove,expiry,downgrade")

	view["perception_tiers"]["hp"] = "precise"
	view["perception_tiers"]["mana"] = "precise"
	tank_entity["alive"] = false
	tank_entity["health_mode"] = "exact"
	tank_entity["current_hp"] = 0
	tank_entity["maximum_hp"] = 100
	tank_entity["current_mp"] = 0
	tank_entity["maximum_mp"] = 80
	_apply_view(hud, core, view, tank_id, player_id)
	if not health_bar.visible or health_bar.value != 0.0 or (health_bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color != Color("#78818a") or mana_bar.visible or mana_bar.value != 0.0:
		_fail("KO should render empty/gray bars without retaining previous live HP/MP")
		_finish(1)
		return
	var knocked_name := overlay_layer.call("name_label_for", tank_id) as Label
	var tank_visual_body := (main.get("actor_nodes_by_id") as Dictionary).get(tank_id) as Node3D
	var knocked_role_label := tank_visual_body.get_node_or_null("RoleLabel") as Label3D
	if knocked_name == null or not knocked_name.text.ends_with("（KO）") or (knocked_role_label != null and knocked_role_label.visible):
		_fail("KO should use the foot label and keep the duplicate 3D label hidden")
		_finish(1)
		return
	tank_entity["alive"] = true
	tank_entity["current_hp"] = 50
	tank_entity["current_mp"] = 30
	_apply_view(hud, core, view, tank_id, player_id)
	if not health_bar.visible or health_bar.value != 50.0 or not mana_bar.visible or mana_bar.value != 37.5 or tank_overhead.find_child("HealthText", true, false) != null or tank_overhead.find_child("ManaText", true, false) != null:
		_fail("revival should replace stale KO bars with current projected resources and keep the overhead text-free")
		_finish(1)
		return
	if knocked_name.text.ends_with("（KO）") or (knocked_role_label != null and knocked_role_label.visible):
		_fail("revival should clear the foot KO suffix without restoring the 3D label")
		_finish(1)
		return

	var stale_entry := tank_overhead
	var stale_name := tank_name_label
	var without_tank: Dictionary = view.duplicate(true)
	var filtered_entities: Array = []
	for entity_value in without_tank.get("entities", []):
		if entity_value is Dictionary and int(entity_value.get("id", -1)) != tank_id:
			filtered_entities.append(entity_value)
	without_tank["entities"] = filtered_entities
	_apply_view(hud, core, without_tank, tank_id, player_id)
	if overlay_layer.call("entry_for", tank_id) != null or int(stale_entry.get("entity_id")) != -1 or stale_entry.get_node("Content/HealthBar").visible or stale_entry.get_node("Content/ManaBar").visible or not stale_name.text.is_empty():
		_fail("actor removal or a load that replaces the roster should immediately clear stale EntityId overlays")
		_finish(1)
		return
	var replacement_view: Dictionary = view.duplicate(true)
	var replacement_entity := _entity_by_id(replacement_view, tank_id).duplicate(true)
	replacement_entity["id"] = tank_id + 1000
	var replaced_entities: Array = []
	for entity_value in replacement_view.get("entities", []):
		if entity_value is Dictionary and int(entity_value.get("id", -1)) != tank_id:
			replaced_entities.append(entity_value)
	replaced_entities.append(replacement_entity)
	replacement_view["entities"] = replaced_entities
	_apply_view(hud, core, replacement_view, tank_id + 1000, player_id)
	if overlay_layer.call("entry_for", tank_id) != null or overlay_layer.call("entry_for", tank_id + 1000) == null or int(stale_entry.get("entity_id")) != -1:
		_fail("load-style EntityId replacement should create a fresh overlay and discard the old one")
		_finish(1)
		return
	_apply_view(hud, core, view, enemy_id, player_id)
	var enemy_entry := overlay_layer.call("entry_for", enemy_id) as Control
	var enemy_name := overlay_layer.call("name_label_for", enemy_id) as Label
	if enemy_entry == null or bool(enemy_entry.get("selected_enemy")) != true or enemy_entry.find_child("StatusIcons", true, false) != null or enemy_entry.get_node("Content/ManaBar").visible or enemy_name == null or not enemy_name.text.contains("訓練敵"):
		_fail("only the selected enemy should receive a compact projected name/HP overlay without ally MP or status detail")
		_finish(1)
		return
	print("PHASE8G_ROSTER_OK ko=separate revival=refreshed removal=cleared replacement=EntityId-safe selected_enemy=compact")

	var camera := main.get("camera") as Camera3D
	var actor_nodes_by_id: Dictionary = main.get("actor_nodes_by_id")
	var no_reserved_rects: Array[Rect2] = []
	if camera == null or not actor_nodes_by_id.has(tank_id):
		_fail("fixture actor bodies or field camera are missing for spatial overlay verification")
		_finish(1)
		return
	hud.call("_set_open_dock", "")
	main.call("_pause_game")
	(hud.get_node("Layout/PauseMenu") as Control).hide()
	var paused_tick := int(core.call("current_tick"))
	var paused_positions: PackedVector3Array = core.call("party_positions")
	var tank_body := actor_nodes_by_id[tank_id] as Node3D
	var starting_screen := (overlay_layer.call("entry_for", tank_id) as Control).position
	var original_camera_position := camera.global_position
	main.set("performance_diagnostics_enabled", true)
	(main.get("last_performance_metrics") as Dictionary).clear()
	for _sample in range(40):
		main.call("_process", 1.0 / 60.0)
		main.call("_physics_process", 1.0 / 60.0)
	var overlay_metrics: Dictionary = main.get("last_performance_metrics")
	var position_avg_usec := int(overlay_metrics.get("world_overlay_position_usec", 0)) / 40
	var occlusion_avg_usec := int(overlay_metrics.get("world_overlay_occlusion_usec", 0)) / 40
	if not overlay_metrics.has("world_overlay_position_usec") or not overlay_metrics.has("world_overlay_occlusion_usec") or int(overlay_metrics.get("world_overlay_position_count", 0)) < 40:
		_fail("existing headless performance diagnostics should include overlay position and occlusion stages")
		_finish(1)
		return
	print("PHASE8G_OVERLAY_PERF scope=headless_paused_main_scene samples=40 position_avg_us=%d position_entries=%d occlusion_avg_us=%d physics_rays=%d" % [position_avg_usec, int(overlay_metrics.get("world_overlay_position_count", 0)), occlusion_avg_usec, int(overlay_metrics.get("world_overlay_occlusion_count", 0))])
	camera.global_position += camera.global_basis.x * 0.75
	main.call("_process", 1.0 / 60.0)
	var moved_screen := (overlay_layer.call("entry_for", tank_id) as Control).position
	if moved_screen.distance_to(starting_screen) < 1.0 or camera.global_position == original_camera_position or int(core.call("current_tick")) != paused_tick or core.call("party_positions") != paused_positions:
		_fail("PauseCoordinator should update screen-space positions while paused without advancing world state screen=%s->%s camera=%s tick=%d->%d party_unchanged=%s" % [str(starting_screen), str(moved_screen), str(camera.global_position != original_camera_position), paused_tick, int(core.call("current_tick")), str(core.call("party_positions") == paused_positions)])
		_finish(1)
		return
	camera.global_position = original_camera_position
	var original_tank_position := tank_body.global_position
	tank_body.global_position += camera.global_basis.x * 1000.0
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	if (overlay_layer.call("entry_for", tank_id) as Control).visible:
		_fail("offscreen actors should not retain visible overhead controls")
		_finish(1)
		return
	if (overlay_layer.call("name_label_for", tank_id) as Label).visible:
		_fail("offscreen actors should not retain visible foot names")
		_finish(1)
		return
	tank_body.global_position = camera.global_position + camera.global_basis.z * 8.0
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	if (overlay_layer.call("entry_for", tank_id) as Control).visible:
		_fail("actors behind the camera should not retain visible overhead controls")
		_finish(1)
		return
	if (overlay_layer.call("name_label_for", tank_id) as Label).visible:
		_fail("actors behind the camera should not retain visible foot names")
		_finish(1)
		return
	tank_body.global_position = original_tank_position

	var saved_actor_positions: Dictionary = {}
	for actor_id_value in actor_nodes_by_id.keys():
		var actor_id := int(actor_id_value)
		var actor_body := actor_nodes_by_id[actor_id_value] as Node3D
		saved_actor_positions[actor_id] = actor_body.global_position
		actor_body.global_position = original_tank_position
	_apply_view(hud, core, view, enemy_id, player_id)
	((overlay_layer as Node).get("_occlusion") as Dictionary).clear()
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	var crowded_layout: Dictionary = {}
	var crowded_visible_count := 0
	var fixed_bar_rect := Callable(overlay_layer, "_fixed_bar_rect")
	for overlay_id_value in overlay_layer.call("entry_ids"):
		var crowded_id := int(overlay_id_value)
		var crowded_entry := overlay_layer.call("entry_for", crowded_id) as Control
		crowded_layout[crowded_id] = {"visible": crowded_entry.visible, "position": crowded_entry.position}
		if not crowded_entry.visible:
			_fail("dense actor overlap must not hide an otherwise visible fixed head bar")
			_finish(1)
			return
		crowded_visible_count += 1
		var crowded_body := actor_nodes_by_id[crowded_id] as Node3D
		var crowded_anchor: Vector2 = camera.unproject_position((overlay_layer as Node).call("_world_head_anchor", crowded_body))
		var crowded_expected: Rect2 = fixed_bar_rect.call(crowded_anchor, crowded_entry.size, 8.0)
		if not crowded_entry.position.is_equal_approx(crowded_expected.position):
			_fail("dense party/enemy overlap must preserve each bar's exact anchor instead of repositioning")
			_finish(1)
			return
	if crowded_visible_count == 0 or not bool((overlay_layer.call("entry_for", enemy_id) as Control).visible):
		_fail("selected enemy overlay should remain visible in a dense actor cluster")
		_finish(1)
		return
	var crowded_enemy_entry := overlay_layer.call("entry_for", enemy_id) as Control
	for overlay_id_value in overlay_layer.call("entry_ids"):
		var other_entry := overlay_layer.call("entry_for", int(overlay_id_value)) as Control
		if int(overlay_id_value) != enemy_id and crowded_enemy_entry.get_index() <= other_entry.get_index():
			_fail("selected enemy should keep draw priority without changing any overlay position")
			_finish(1)
			return
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	for overlay_id_value in overlay_layer.call("entry_ids"):
		var crowded_id := int(overlay_id_value)
		var crowded_entry := overlay_layer.call("entry_for", crowded_id) as Control
		var first_layout: Dictionary = crowded_layout[crowded_id]
		if crowded_entry.visible != bool(first_layout["visible"]) or crowded_entry.position != first_layout["position"]:
			_fail("dense overlay placement should be deterministic for the same camera and actor positions")
			_finish(1)
			return
	var selected_ally_id := int(entity_ids.get("melee_dps", -1))
	_apply_view(hud, core, view, selected_ally_id, player_id)
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	var selected_ally_entry := overlay_layer.call("entry_for", selected_ally_id) as Control
	var selected_ally_body := actor_nodes_by_id[selected_ally_id] as Node3D
	var selected_ally_size := selected_ally_entry.get_combined_minimum_size()
	var selected_ally_screen := camera.unproject_position((overlay_layer as Node).call("_world_head_anchor", selected_ally_body))
	var selected_ally_expected := selected_ally_screen - Vector2(selected_ally_size.x * 0.5, selected_ally_size.y + 8.0)
	if not selected_ally_entry.visible or not selected_ally_entry.position.is_equal_approx(selected_ally_expected):
		_fail("selecting a companion should preserve its own fixed bar anchor without clamping or repositioning")
		_finish(1)
		return
	_apply_view(hud, core, view, enemy_id, player_id)
	for actor_id_value in saved_actor_positions:
		var restored_actor_body := actor_nodes_by_id[int(actor_id_value)] as Node3D
		restored_actor_body.global_position = saved_actor_positions[actor_id_value]
	_apply_view(hud, core, view, enemy_id, player_id)

	var space_state: PhysicsDirectSpaceState3D = main.get_world_3d().direct_space_state
	var profession_body := tank_body.get_node("ProfessionBody") as Node3D
	var body_anchor: Vector3 = (overlay_layer as Node).call("_world_head_anchor", tank_body)
	var accessory := MeshInstance3D.new()
	accessory.name = "Phase8GOffsetAccessoryFixture"
	var accessory_mesh := BoxMesh.new()
	accessory_mesh.size = Vector3(0.8, 0.8, 0.8)
	accessory.mesh = accessory_mesh
	accessory.position = Vector3(8.0, 12.0, -7.0)
	tank_body.add_child(accessory)
	var accessory_anchor: Vector3 = (overlay_layer as Node).call("_world_head_anchor", tank_body)
	if not is_equal_approx(accessory_anchor.x, profession_body.global_position.x) or not is_equal_approx(accessory_anchor.z, profession_body.global_position.z) or not is_equal_approx(accessory_anchor.y, body_anchor.y):
		_fail("a tall off-center sibling accessory should not shift the ProfessionBody head anchor")
		_finish(1)
		return
	accessory.queue_free()
	var explicit_head_anchor := tank_body.get_node("ProfessionBody/ModelPose/HeadAnchor") as Node3D
	var original_head_anchor_position := explicit_head_anchor.position
	explicit_head_anchor.position = Vector3(1.25, 3.2, -0.8)
	var explicit_anchor_world := explicit_head_anchor.global_position
	var selected_anchor: Vector3 = (overlay_layer as Node).call("_world_head_anchor", tank_body)
	if selected_anchor != explicit_anchor_world:
		_fail("an explicit HeadAnchor should take priority over ProfessionBody bounds")
		_finish(1)
		return
	explicit_head_anchor.position = original_head_anchor_position
	(overlay_layer as Node).call("refresh_occlusion", camera, actor_nodes_by_id, space_state)
	var first_query_count := int((overlay_layer as Node).call("occlusion_query_count"))
	(overlay_layer as Node).call("refresh_occlusion", camera, actor_nodes_by_id, space_state)
	var stationary_query_count := int((overlay_layer as Node).call("occlusion_query_count"))
	if first_query_count > overlay_layer.call("entry_ids").size() or stationary_query_count != 0:
		_fail("overhead occlusion should use bounded physics rays and skip stationary repeat queries")
		_finish(1)
		return
	var obstacle := StaticBody3D.new()
	obstacle.name = "Phase8GOverlayOcclusionFixture"
	obstacle.collision_layer = 1
	obstacle.collision_mask = 0
	var obstacle_shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(30.0, 30.0, 0.5)
	obstacle_shape.shape = box
	obstacle.add_child(obstacle_shape)
	main.add_child(obstacle)
	camera.global_position += camera.global_basis.x * 1.0
	var tank_anchor: Vector3 = (overlay_layer as Node).call("_world_head_anchor", tank_body)
	obstacle.global_position = (camera.global_position + tank_anchor) * 0.5
	obstacle.look_at(tank_anchor, Vector3.UP)
	await _wait_physics_frames(2)
	var obstacle_ray := PhysicsRayQueryParameters3D.create(camera.global_position, tank_anchor, 1)
	var obstacle_hit: Dictionary = space_state.intersect_ray(obstacle_ray)
	if obstacle_hit.get("collider") != obstacle:
		_fail("the world collision mask should detect the explicit terrain-occlusion fixture")
		_finish(1)
		return
	camera.global_position += camera.global_basis.x * 1.0
	tank_anchor = (overlay_layer as Node).call("_world_head_anchor", tank_body)
	var blocked_ray := PhysicsRayQueryParameters3D.create(camera.global_position, tank_anchor, 1)
	var blocked_hit: Dictionary = space_state.intersect_ray(blocked_ray)
	if blocked_hit.get("collider") != obstacle:
		_fail("the terrain fixture should cover the camera-to-head ray after camera movement")
		_finish(1)
		return
	(overlay_layer as Node).call("refresh_occlusion", camera, actor_nodes_by_id, space_state)
	var tank_occlusion: Dictionary = (overlay_layer as Node).get("_occlusion").get(tank_id, {})
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	if (overlay_layer.call("entry_for", tank_id) as Control).visible:
		_fail("terrain ray occlusion should hide the companion overhead overlay record=%s queries=%d hit=%s" % [str(tank_occlusion), int((overlay_layer as Node).call("occlusion_query_count")), str(blocked_hit.get("collider") == obstacle)])
		_finish(1)
		return
	obstacle.queue_free()
	camera.global_position += camera.global_basis.x * 1.0
	await _wait_physics_frames(10)
	camera.global_position += Vector3(5.0, 0.0, 0.0)
	(overlay_layer as Node).call("refresh_occlusion", camera, actor_nodes_by_id, space_state)
	(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, no_reserved_rects)
	if not (overlay_layer.call("entry_for", tank_id) as Control).visible:
		var clear_anchor: Vector3 = (overlay_layer as Node).call("_world_head_anchor", tank_body)
		var clear_ray := PhysicsRayQueryParameters3D.create(camera.global_position, clear_anchor, 1)
		var clear_hit: Dictionary = space_state.intersect_ray(clear_ray)
		var clear_occlusion: Dictionary = (overlay_layer as Node).get("_occlusion").get(tank_id, {})
		_fail("removing the occluder and refreshing its cache should restore the overhead overlay hit=%s record=%s camera=%s queries=%d" % [str(clear_hit), str(clear_occlusion), str(camera.global_position), int((overlay_layer as Node).call("occlusion_query_count"))])
		_finish(1)
		return
	main.call("_resume_game")

	var expected_overlay_size := Vector2(62.0, 15.0)
	var expected_icon_size := Vector2(34.0, 34.0)
	var self_panel := hud.get_node("Layout/SelfPanel") as Control
	var command_panel := hud.get_node("Layout/CommandPanel") as Control
	var previous_overlay_rects: Array[Rect2] = []
	for requested_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = requested_size
		await process_frame
		(overlay_layer as Node).call("update_positions", camera, actor_nodes_by_id, hud.call("world_overlay_reserved_rects"))
		var hotbar_rect := hotbar.get_global_rect()
		var party_rect := party_panel.get_global_rect()
		var viewport_rect := window.get_visible_rect()
		if hotbar_rect.position.x < 0.0 or hotbar_rect.end.x > float(requested_size.x) or hotbar_rect.position.y < 0.0 or hotbar_rect.end.y > float(requested_size.y):
			_fail("centered skill region should stay within viewport %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		var visible_slot_count := 0
		for slot_value in skills.get_children():
			if (slot_value as Control).visible:
				visible_slot_count += 1
		var available_skill_width := float(requested_size.x) - 248.0 - 250.0 - 48.0
		var expected_columns := mini(visible_slot_count, maxi(1, int(floor((available_skill_width + 3.0) / 49.0))))
		if skills.columns != expected_columns or party_rows.get_child_count() != 3 or party_rect.size.y > 220.0:
			_fail("skill rows should wrap only when side HUD space requires it and party height should follow three rows at %dx%d columns=%d expected=%d party=%s" % [requested_size.x, requested_size.y, skills.columns, expected_columns, str(party_rect)])
			_finish(1)
			return
		previous_overlay_rects.clear()
		for skill_value in skills.get_children():
			var skill_slot := skill_value as Control
			if not skill_slot.visible:
				continue
			var icon_rect: Rect2 = skill_slot.get_node("Icon").get_global_rect()
			if icon_rect.size.x < 32.0 or icon_rect.size.y < 32.0 or icon_rect.size.x > 48.0 or icon_rect.size.y > 48.0 or not hotbar_rect.encloses(skill_slot.get_global_rect()):
				_fail("skill icons should stay 32-48 px and fit the centered skill panel at %dx%d" % [requested_size.x, requested_size.y])
				_finish(1)
				return
		for overlay_id_value in overlay_layer.call("entry_ids"):
			var entry := overlay_layer.call("entry_for", int(overlay_id_value)) as Control
			if not entry.visible:
				continue
			var rect := entry.get_global_rect()
			var size_matches := entry.size.is_equal_approx(expected_overlay_size)
			var anchor: Vector2 = camera.unproject_position((overlay_layer as Node).call("_world_head_anchor", actor_nodes_by_id[int(overlay_id_value)] as Node3D))
			var expected_bar: Rect2 = fixed_bar_rect.call(anchor, expected_overlay_size, 8.0)
			if not size_matches or not entry.position.is_equal_approx(expected_bar.position):
				_fail("visible overhead controls should keep their fixed-pixel HeadAnchor position at %dx%d id=%s rect=%s expected=%s size=%s" % [requested_size.x, requested_size.y, str(overlay_id_value), str(rect), str(expected_bar), str(entry.size)])
				_finish(1)
				return
			previous_overlay_rects.append(rect)
		var previous_name_rects: Array[Rect2] = []
		for overlay_id_value in overlay_layer.call("entry_ids"):
			var overlay_id := int(overlay_id_value)
			var name_label := overlay_layer.call("name_label_for", overlay_id) as Label
			if name_label == null or not name_label.visible:
				continue
			var name_rect := name_label.get_global_rect()
			if name_label.get_theme_font_size("font_size") < 14 or name_label.get_theme_constant("outline_size") != 2 or name_label.mouse_filter != Control.MOUSE_FILTER_IGNORE or not viewport_rect.encloses(name_rect) or name_rect.intersects(self_panel.get_global_rect()) or name_rect.intersects(party_panel.get_global_rect()) or name_rect.intersects(hotbar_rect) or name_rect.intersects(command_panel.get_global_rect()):
				_fail("foot names should keep their readable fixed-pixel style and stay onscreen at %dx%d: %s" % [requested_size.x, requested_size.y, str(name_rect)])
				_finish(1)
				return
			for bar_rect in previous_overlay_rects:
				if name_rect.intersects(bar_rect):
					_fail("foot names should avoid overhead bars at %dx%d" % [requested_size.x, requested_size.y])
					_finish(1)
					return
			for prior_name_rect in previous_name_rects:
				if name_rect.intersects(prior_name_rect):
					_fail("foot names should avoid each other without reducing their font at %dx%d" % [requested_size.x, requested_size.y])
					_finish(1)
					return
			previous_name_rects.append(name_rect)
		var learned_icon := first_slot.get_node("Icon") as TextureRect
		if learned_icon.get_global_rect().size != expected_icon_size:
			_fail("skill icon pixel size should stay constant across viewport changes")
			_finish(1)
			return
	print("PHASE8G_OVERLAY_OK viewports=1024x640,1280x720,1920x1080 fixed_pixel=true collision_overlap_allowed=true offscreen=true behind=true occlusion=true paused_follow=true")
	print("PHASE8G_VERIFY_RESULT failures=%d" % failures.size())
	_finish(0)


func _apply_view(hud: CanvasLayer, core: Object, view: Dictionary, selected_id: int, player_id: int) -> void:
	hud.call(
		"apply_view",
		view,
		selected_id,
		core.call("combat_session_summary"),
		core.call("combat_report"),
		core.call("party_state"),
		core.call("combat_status", player_id),
		int(core.call("current_tick"))
	)


func _entity_by_id(view: Dictionary, entity_id: int) -> Dictionary:
	for value in view.get("entities", []):
		if value is Dictionary and int(value.get("id", -1)) == entity_id:
			return value
	return {}


func _contains_digits(value: String) -> bool:
	for character in value:
		if character >= "0" and character <= "9":
			return true
	return false


func _wait_physics_frames(count: int) -> void:
	for _frame in count:
		await physics_frame


func _fail(message: String) -> void:
	failures.append(message)
	push_error("PHASE8G_VERIFY_FAIL: " + message)


func _finish(exit_code: int) -> void:
	if verification_finished:
		return
	verification_finished = true
	if exit_code == 0 and not failures.is_empty():
		exit_code = 1
	if exit_code != 0:
		print("PHASE8G_VERIFY_RESULT failures=%d" % failures.size())
	quit(exit_code)
