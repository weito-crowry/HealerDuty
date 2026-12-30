extends SceneTree

var verification_finished := false
var selected_rank_signal_payload := -1

const MAX_VERIFICATION_FRAMES := 1800
const REQUIRED_HUD_PATHS := [
	"HUD/Layout/PartyPanel/Content/PartyRows",
	"HUD/Layout/TargetPanel/Content/IdentityRow/TargetName",
	"HUD/Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar",
	"HUD/Layout/SelfPanel/Content/SelfHealthRow/SelfHealthBar",
	"HUD/Layout/SelfPanel/Content/SelfManaRow/SelfManaBar",
	"HUD/Layout/SelfPanel/Content/SelfStatus",
	"HUD/Layout/CommandPanel/Content/StatusRow/CombatState",
	"HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton",
	"HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueReason",
	"HUD/Layout/PauseMenu",
	"HUD/Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots",
	"HUD/Layout/PracticePanel",
	"HUD/Layout/ReportPanel",
	"HUD/Layout/ProgressionPanel",
	"HUD/Layout/ProgressionPanel/Content/ProgressionSummary/IdentityRow/ClassAndLevel",
	"HUD/Layout/ProgressionPanel/Content/ProgressionSummary/XpRow/BaseXpBar",
	"HUD/Layout/ProgressionPanel/Content/ProgressionSummary/XpRow/JobXpBar",
	"HUD/Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/StatsPage/AllocationRow/AllocateButton",
	"HUD/Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/StatsPage/SaveNote",
	"HUD/Layout/HotbarPanel/Content/PerceptionSummary",
	"HUD/Layout/CommandPanel/Content/TabHeader/CombatLogTab",
	"HUD/Layout/CommandPanel/Content/MessagesPage/MessageViewport/MessageScroll/Rows",
	"HUD/Layout/CommandPanel/Content/CombatLogPage/LatestEntries",
	"HUD/Layout/CommandPanel/Content/CombatLogPage/LogViewport/LogScroll/Rows",
	"HUD/Layout/PracticePanel/Content/Items/PerceptionAxes/HpAxisRow/Tier",
	"HUD/Layout/PracticePanel/Content/Items/PerceptionAxes/ManaAxisRow/Tier",
	"HUD/Layout/PracticePanel/Content/Items/PerceptionAxes/StatusesAxisRow/Tier",
	"HUD/Layout/PracticePanel/Content/Items/PerceptionAxes/ThreatAxisRow/Tier",
	"HUD/Layout/PracticePanel/Content/Items/PerceptionAxes/TelegraphAxisRow/Tier",
]
const EXPECTED_SKILLS := [
	"al_heal", "quick_heal", "al_heal", "magic_bolt",
	"regen", "barrier", "custom_damage_blessing", "protection", "poison", "cleanse",
]
const EXPECTED_AUXILIARY_SKILLS := ["resurrection", "meditation", "taunt", "fade"]


func _init() -> void:
	call_deferred("_watchdog")
	call_deferred("_verify_main_scene")


func _watchdog() -> void:
	for _frame in range(MAX_VERIFICATION_FRAMES):
		if verification_finished:
			return
		await physics_frame
	if not verification_finished:
		_fail("HUD verification exceeded %d fixed physics frames" % MAX_VERIFICATION_FRAMES)
		_finish(2)


func _verify_main_scene() -> void:
	print("HUD_VERIFY_BEGIN")
	var window := get_root() as Window
	window.size = Vector2i(1280, 720)
	await process_frame
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	await _wait_physics_frames(5)
	var rescue_button := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueButton") as Button
	var rescue_reason := main.get_node("HUD/Layout/CommandPanel/Content/MainActionRow/CampRescueRow/CampRescueReason") as Label
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text.is_empty():
		_fail("camp rescue should remain visible and explain why it is disabled when no party member is KO")
		_finish(1)
		return
	var normal_core: Object = main.get("core")
	if rescue_reason.text != str(normal_core.call("camp_recovery_reason")):
		_fail("the disabled rescue reason should come from the same core rule that reports availability")
		_finish(1)
		return
	var normal_enemy_id := -1
	for _frame in range(240):
		for entity in normal_core.call("perception_view").get("entities", []):
			if entity is Dictionary and str(entity.get("faction", "")) == "enemy" and bool(entity.get("alive", true)):
				normal_enemy_id = int(entity.get("id", -1))
				break
		if normal_enemy_id >= 0:
			break
		await physics_frame
	if normal_enemy_id < 0:
		_fail("normal field should provide a live enemy for the recovery availability boundary check")
		_finish(1)
		return
	main.call("_select_entity", normal_enemy_id)
	main.call("_start_combat_session")
	if not normal_core.call("combat_session_summary").get("active", false) or not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text != str(normal_core.call("camp_recovery_reason")) or not rescue_reason.text.contains("戦闘終了後"):
		_fail("normal field combat should keep rescue visible, disabled, and explain that combat must end first")
		_finish(1)
		return
	main.call("_retreat_combat_session")
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("normal field session should complete through the ordinary Retreat request")
		_finish(1)
		return
	main.call("_refresh_hud")
	if not rescue_button.visible or not rescue_button.disabled or not rescue_reason.visible or rescue_reason.text != str(normal_core.call("camp_recovery_reason")) or not rescue_reason.text.contains("戦闘不能"):
		_fail("after a no-KO retreat, the always-visible rescue button should explain that there is no KO member")
		_finish(1)
		return
	if not main.call("_enable_training_fixture_for_verification"):
		_fail("explicit training fixture could not be activated for the legacy HUD checks")
		_finish(1)
		return
	await _wait_physics_frames(1)

	var missing: Array[String] = []
	for node_path in REQUIRED_HUD_PATHS:
		if main.get_node_or_null(node_path) == null:
			missing.append(node_path)
	if not missing.is_empty():
		_fail("game HUD is missing required regions: %s" % ", ".join(missing))
		_finish(1)
		return
	var hud := main.get_node("HUD") as CanvasLayer
	var first_run_help := hud.get_node_or_null("Layout/FirstRunHelp") as Control
	var first_run_help_text := hud.get_node_or_null("Layout/FirstRunHelp/Content/HelpScroll/HelpText") as Label
	if first_run_help == null or first_run_help.visible or first_run_help_text == null:
		_fail("the controls guide should be available from the pause menu without covering the initial field")
		_finish(1)
		return
	for topic in ["WASD", "F5", "F6", "自律狩り", "14", "感知", "所持品", "save", "load"]:
		if not first_run_help_text.text.contains(topic):
			_fail("first-run guide is missing %s" % topic)
			_finish(1)
			return
	if not hud.has_method("show_first_run_help") or not hud.has_method("is_help_open") or hud.call("is_help_open"):
		_fail("the controls guide should start closed and stay available from the pause menu")
		_finish(1)
		return
	main.call("_pause_game")
	hud.call("_on_pause_menu_action", "help")
	if not paused or not bool(hud.call("is_help_open")):
		_fail("the pause menu should open the controls guide while the world is paused")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if bool(hud.call("is_help_open")) or not hud.call("is_pause_menu_open"):
		_fail("Escape should return from the controls guide to the pause menu")
		_finish(1)
		return
	main.call("_unhandled_input", _key_event(KEY_ESCAPE))
	if paused:
		_fail("Escape at the pause menu should resume the field")
		_finish(1)
		return
	var report_panel := hud.get_node("Layout/ReportPanel") as Control
	var progression_panel := hud.get_node("Layout/ProgressionPanel") as Control
	var save_note := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll/Items/Phase7CDControls/StatsPage/SaveNote") as Label
	if progression_panel.visible or save_note == null or not save_note.text.contains("保存slotへ保存できます") or not save_note.text.contains("戦闘中"):
		_fail("progression should start in its own closed dock and disclose the save boundary")
		_finish(1)
		return
	main.call("_refresh_hud")
	var hud_refresh_closed_usec: Array[int] = []
	for _sample in range(20):
		var refresh_started_usec := Time.get_ticks_usec()
		main.call("_refresh_hud")
		hud_refresh_closed_usec.append(Time.get_ticks_usec() - refresh_started_usec)
	hud.call("_set_open_dock", "progression")
	if not progression_panel.visible:
		_fail("progression dock could not be opened for the performance sample")
		_finish(1)
		return
	var hud_refresh_open_usec: Array[int] = []
	for _sample in range(20):
		var refresh_started_usec := Time.get_ticks_usec()
		main.call("_refresh_hud")
		hud_refresh_open_usec.append(Time.get_ticks_usec() - refresh_started_usec)
	hud.close_open_dock()
	print("HUD_VERIFY_PERF scope=main_scene_refresh_hud_headless samples=%d closed_p50_us=%d closed_p95_us=%d open_progression_p50_us=%d open_progression_p95_us=%d" % [hud_refresh_closed_usec.size(), _percentile_usec(hud_refresh_closed_usec, 0.50), _percentile_usec(hud_refresh_closed_usec, 0.95), _percentile_usec(hud_refresh_open_usec, 0.50), _percentile_usec(hud_refresh_open_usec, 0.95)])
	if report_panel.scene_file_path != "res://scenes/ui/combat_report_panel.tscn" or not report_panel.has_method("apply_report"):
		_fail("combat report should use its own scene and receive completed report data through a dedicated script")
		_finish(1)
		return
	var core_value: Variant = main.get("core")
	var ids_value: Variant = main.get("entity_ids_by_role")
	if core_value == null or not ids_value is Dictionary:
		_fail("main scene script should initialize the core and EntityId mapping")
		_finish(1)
		return
	var core: Object = core_value
	var ids: Dictionary = ids_value
	var party_rows := hud.get_node("Layout/PartyPanel/Content/PartyRows") as VBoxContainer
	if core == null or ids.size() != 5:
		_fail("main scene should initialize the four party members and training enemy")
		_finish(1)
		return
	if party_rows.get_child_count() != 3:
		_fail("the right party list should show companions while self HP/MP stays in the upper-left panel")
		_finish(1)
		return
	var skill_slots := hud.get_node("Layout/HotbarPanel/Content/SkillSlotsCenter/SkillSlots") as GridContainer
	if skill_slots.get_child_count() != EXPECTED_SKILLS.size() + EXPECTED_AUXILIARY_SKILLS.size():
		_fail("the centered two-row hotbar should instantiate all 10 numbered and 4 auxiliary content slots")
		_finish(1)
		return
	for index in range(EXPECTED_SKILLS.size()):
		var slot := skill_slots.get_child(index) as Button
		var presentation: Dictionary = slot.get("presentation")
		if str(slot.get("skill_id")) != EXPECTED_SKILLS[index] or str(presentation.get("display_name", "")).is_empty() or str(presentation.get("description", "")).is_empty() or not slot.tooltip_text.contains(str(presentation.get("description", ""))) or slot.disabled:
			_fail("numbered slot %d should match its content definition and remain requestable" % (index + 1))
			_finish(1)
			return
	if int(skill_slots.get_child(0).get("request_rank")) != 1 or int(skill_slots.get_child(2).get("request_rank")) != 0:
		_fail("the basic Heal slot should stay at rank 1 and the alternate Heal slot should use the selected rank")
		_finish(1)
		return
	var rank_slot := skill_slots.get_child(2) as Button
	var rank_presentation: Dictionary = rank_slot.get("presentation").duplicate(true)
	rank_presentation["learned_rank"] = 10
	rank_presentation["selected_rank"] = 1
	rank_slot.call("sync_access", rank_presentation)
	rank_slot.skill_rank_selection_requested.connect(_capture_selected_rank)
	for expected_rank in range(2, 11):
		var rank_click := InputEventMouseButton.new()
		rank_click.button_index = MOUSE_BUTTON_RIGHT
		rank_click.pressed = true
		rank_slot.call("_gui_input", rank_click)
		if selected_rank_signal_payload != expected_rank:
			_fail("the alternate Heal slot should cycle every learned rank through the core selection signal")
			_finish(1)
			return
		rank_presentation["selected_rank"] = expected_rank
		rank_slot.call("sync_access", rank_presentation)
	rank_slot.call("sync_access", hud.skill_presentation("al_heal"))
	var passive: Dictionary = hud.call("skill_presentation", "al_dp")
	if str(passive.get("activation_kind", "")) != "passive" or int(passive.get("max_rank", 0)) != 10:
		_fail("AL_DP should be projected as a ten-rank passive skill")
		_finish(1)
		return
	var passive_slot := skill_slots.get_child(0) as Button
	var passive_requests: Array[String] = []
	passive_slot.connect("skill_requested", func(skill_id: String) -> void: passive_requests.append(skill_id))
	var learned_passive := passive.duplicate(true)
	learned_passive["learned_rank"] = 10
	learned_passive["selected_rank"] = 1
	learned_passive["learned"] = true
	learned_passive["locked"] = false
	passive_slot.call("sync_access", learned_passive)
	if not passive_slot.disabled or not passive_slot.tooltip_text.contains("習得rank: 10 / 10") or not passive_slot.tooltip_text.contains("選択rank: 1") or not passive_slot.tooltip_text.contains("発動不可"):
		_fail("learned passive presentation should show learned rank and remain unavailable as a hotbar request")
		_finish(1)
		return
	passive_slot.call("_on_pressed")
	if not passive_requests.is_empty():
		_fail("passive hotbar input should not emit a skill request")
		_finish(1)
		return
	passive_slot.call("sync_access", hud.skill_presentation("al_heal"))
	for index in range(EXPECTED_AUXILIARY_SKILLS.size()):
		var slot := skill_slots.get_child(EXPECTED_SKILLS.size() + index) as Button
		var presentation: Dictionary = slot.get("presentation")
		if str(slot.get("skill_id")) != EXPECTED_AUXILIARY_SKILLS[index] or str(presentation.get("display_name", "")).is_empty() or str(presentation.get("description", "")).is_empty() or not slot.tooltip_text.contains(str(presentation.get("description", ""))) or slot.disabled:
			_fail("auxiliary slot %s should match its content definition and remain requestable" % ["U", "M", "T", "R"][index])
			_finish(1)
			return
	if hud.call("is_practice_open"):
		_fail("practice and developer controls should be collapsed on normal start")
		_finish(1)
		return
	var report_data := {
		"outcome": "victory",
		"started_at_tick": 100,
		"ended_at_tick": 350,
		"duration_seconds": 12.5,
		"actors": [
			{"actor_id": 1, "faction": "ally", "display_name": "自分", "is_player": true, "damage_dealt": 12, "healing_effective": 80, "overheal": 20, "shield_absorbed": 2, "mana_spent": 8, "mana_restored": 3, "knockouts": 1, "revives": 1, "cleansed_status_count": 2, "beneficial_status_applications": 3},
			{"actor_id": 2, "faction": "ally", "display_name": "Tank", "is_player": false, "damage_dealt": 40, "healing_effective": 15, "overheal": 25, "shield_absorbed": 10, "mana_spent": 4, "mana_restored": 0, "knockouts": 0, "revives": 0, "cleansed_status_count": 0, "beneficial_status_applications": 1},
			{"actor_id": 5, "faction": "enemy", "display_name": "訓練敵", "is_player": false, "damage_dealt": 55, "healing_effective": 0, "overheal": 0, "shield_absorbed": 0, "mana_spent": 0, "mana_restored": 0, "knockouts": 0, "revives": 0, "cleansed_status_count": 0, "beneficial_status_applications": 0},
		],
	}
	if not bool(report_panel.call("apply_report", report_data)):
		_fail("a new ended report should populate the dedicated result panel")
		_finish(1)
		return
	var report_self_metrics := report_panel.get_node("Content/ReportScroll/Sections/SelfMetrics") as Label
	var report_party_metrics := report_panel.get_node("Content/ReportScroll/Sections/PartyMetrics") as Label
	var report_self_heal := report_panel.get_node("Content/ReportScroll/Sections/SelfHealing") as HBoxContainer
	if not str(report_panel.get_node("Content/OutcomeSummary").text).contains("勝利") or not str(report_panel.get_node("Content/OutcomeSummary").text).contains("12.5秒"):
		_fail("the result panel should translate outcome and duration into Japanese")
		_finish(1)
		return
	if float((report_self_heal.get_node("SelfHealingEffective/SelfHealingEffectiveBar") as ProgressBar).value) != 80.0 or float((report_self_heal.get_node("SelfHealingOverheal/SelfHealingOverhealBar") as ProgressBar).value) != 20.0 or not report_self_metrics.text.contains("80%"):
		_fail("self healing and overheal should use a shared visual scale and a nonzero-denominator efficiency")
		_finish(1)
		return
	if not report_party_metrics.text.contains("味方2人") or not report_party_metrics.text.contains("与ダメージ 52") or not report_party_metrics.text.contains("味方KO 1回") or not report_party_metrics.text.contains("68%"):
		_fail("party totals should sum only ally report rows, include their damage, and preserve their KO count")
		_finish(1)
		return
	var zero_heal_report := report_data.duplicate(true)
	zero_heal_report["started_at_tick"] = 400
	zero_heal_report["ended_at_tick"] = 401
	zero_heal_report["actors"] = [{"actor_id": 1, "faction": "ally", "display_name": "自分", "is_player": true, "healing_effective": 0, "overheal": 0}]
	if not bool(report_panel.call("apply_report", zero_heal_report)) or not report_self_metrics.text.contains("対象なし") or report_self_metrics.text.contains("0%"):
		_fail("a zero healing denominator should be labeled as no targets instead of 0 percent")
		_finish(1)
		return
	report_panel.call("apply_report", {})
	if bool(report_panel.call("has_report")) or report_panel.visible:
		_fail("clearing a report should remove the prior result from the display")
		_finish(1)
		return

	var player_id := int(ids["player"])
	var tank_id := int(ids["tank"])
	var enemy_id := int(ids["training_enemy"])
	if int(main.get("selected_entity_id")) != tank_id:
		_fail("initial selection should use the Tank EntityId")
		_finish(1)
		return
	var player_row := hud.call("party_row_for", player_id) as Control
	var tank_row := hud.call("party_row_for", tank_id) as Control
	if player_row != null or tank_row == null:
		_fail("the self should stay in its dedicated panel while companion rows remain indexed by EntityId")
		_finish(1)
		return
	var player_mana_row := hud.get_node("Layout/SelfPanel/Content/SelfManaRow") as Control
	var player_health_text := str(hud.get_node("Layout/SelfPanel/Content/SelfHealthRow/SelfHealthText").text)
	if not player_mana_row.visible or not _contains_digits(player_health_text):
		_fail("the dedicated self panel should show exact HP and MP")
		_finish(1)
		return
	var target_health_bar := hud.get_node("Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar") as ProgressBar
	var target_health_text := hud.get_node("Layout/TargetPanel/Content/TargetHealthRow/TargetHealthText") as Label
	var overlay_layer := hud.get_node("Layout/WorldOverlayLayer") as Control
	var tank_overhead := overlay_layer.call("entry_for", tank_id) as Control
	var tank_health_bar := tank_overhead.get_node("Content/HealthBar") as ProgressBar
	var tank_mana_bar := tank_overhead.get_node("Content/ManaBar") as ProgressBar
	if not tank_health_bar.visible or tank_health_bar.value != 100.0 or not tank_health_bar.tooltip_text.is_empty() or tank_overhead.find_child("HealthText", true, false) != null or target_health_bar.visible:
		_fail("untrained overhead should use a color-only full-width qualitative HP bar without revealing a ratio")
		_finish(1)
		return
	if tank_mana_bar.visible or tank_mana_bar.value != 0.0 or not tank_mana_bar.tooltip_text.is_empty() or tank_overhead.find_child("ManaText", true, false) != null:
		_fail("another actor's MP must not appear as a bar or zero value")
		_finish(1)
		return
	var initial_tank_status_icons := tank_row.get_node("Content/SupportRow/StatusIcons") as HBoxContainer
	if initial_tank_status_icons.get_child_count() == 0 or str(initial_tank_status_icons.get_child(0).tooltip_text) not in ["状態あり（詳細未習得）", "状態なし"]:
		_fail("party status icon should expose presence only while the status tier is untrained")
		_finish(1)
		return
	if str(hud.get_node("Layout/TargetPanel/Content/TargetStatus").text) not in ["状態あり", "状態なし"]:
		_fail("target status display should expose presence only")
		_finish(1)
		return
	if not target_health_text.text in ["健康", "負傷", "危険", "状態不明"]:
		_fail("target panel should show the permitted qualitative condition")
		_finish(1)
		return

	var view: Dictionary = core.call("perception_view")
	var tank_view := _entity_by_id(view, tank_id)
	var initial_tiers: Dictionary = core.call("perception_tiers")
	if initial_tiers != {"hp": "untrained", "mana": "none", "statuses": "none", "threat": "none", "telegraph": "none"}:
		_fail("main scene should start with independent perception tiers at their defaults")
		_finish(1)
		return
	if not core.call("set_perception_axis", "mana", "basic"):
		_fail("main scene bridge should set the mana tier for headless acceptance")
		_finish(1)
		return
	view = core.call("perception_view")
	tank_view = _entity_by_id(view, tank_id)
	if tank_view.get("mana_percentage") != 100 or tank_view.has("current_mp") or tank_view.has("maximum_mp") or tank_view.get("health_mode") != "qualitative":
		_fail("main scene basic mana projection should contain only the independent rounded bar")
		_finish(1)
		return
	if not core.call("reset_perception"):
		_fail("main scene bridge should reset training perception")
		_finish(1)
		return
	view = core.call("perception_view")
	tank_view = _entity_by_id(view, tank_id)
	main.call("_refresh_hud")
	if tank_view.get("health_mode") != "qualitative":
		_fail("initial core observation should be untrained for other actors")
		_finish(1)
		return
	core.call("advance_sense_stage")
	main.call("_refresh_hud")
	view = core.call("perception_view")
	tank_view = _entity_by_id(view, tank_id)
	if tank_view.get("health_mode") != "percentage" or not tank_health_bar.visible or not target_health_bar.visible:
		_fail("Life Sense should add health bars to party and target projections")
		_finish(1)
		return
	if tank_health_bar.value != float(tank_view.get("rounded_percent", -1)) or tank_overhead.find_child("HealthText", true, false) != null or target_health_text.text != "生命感知" or _contains_digits(target_health_text.text):
		_fail("Life Sense should show only the projected overhead bar and keep its qualitative label in the existing target detail")
		_finish(1)
		return
	if tank_mana_bar.visible:
		_fail("Life Sense must not reveal another actor's MP")
		_finish(1)
		return
	core.call("advance_sense_stage")
	main.call("_refresh_hud")
	view = core.call("perception_view")
	tank_view = _entity_by_id(view, tank_id)
	if tank_view.get("health_mode") != "exact" or tank_health_bar.value != 100.0 * float(tank_view.get("current_hp", 0)) / float(maxi(1, int(tank_view.get("maximum_hp", 1)))) or tank_overhead.find_child("HealthText", true, false) != null or not _contains_digits(target_health_text.text):
		_fail("Precise Sense should project exact HP only after its tier is unlocked")
		_finish(1)
		return
	if tank_mana_bar.visible:
		_fail("Precise HP Sense must not reveal another actor's MP")
		_finish(1)
		return
	var qualitative_view: Dictionary = view.duplicate(true)
	for entity in qualitative_view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == tank_id:
			entity.erase("current_hp")
			entity.erase("maximum_hp")
			entity.erase("rounded_percent")
			entity["health_mode"] = "qualitative"
			entity["condition"] = "wounded"
	hud.call(
		"apply_view",
		qualitative_view,
		tank_id,
		core.call("combat_session_summary"),
		core.call("combat_report"),
		core.call("party_state"),
		core.call("combat_status", player_id),
		int(core.call("current_tick"))
	)
	if not tank_health_bar.visible or tank_health_bar.value != 100.0 or (tank_health_bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color != Color("#e5b955") or not tank_health_bar.tooltip_text.is_empty() or tank_overhead.find_child("HealthText", true, false) != null or target_health_bar.visible or target_health_bar.value != 0.0:
		_fail("downgrading to qualitative HP should clear exact values and retain only the categorical overhead color")
		_finish(1)
		return
	main.call("_refresh_hud")
	print("HUD_VERIFY_PRIVACY_OK tiers=qualitative,percentage,exact other_mp=hidden status=presence-only")

	var slot_buttons: Array[Button] = []
	for slot in skill_slots.get_children():
		slot_buttons.append(slot as Button)
	for slot in slot_buttons:
		var skill: Dictionary = slot.get("presentation")
		var skill_id := str(skill.get("id", ""))
		var target_rule := str(skill.get("target_rule", ""))
		main.call("_reset_training")
		var selected_heal_rank := 0
		if skill_id == "al_heal" and str(slot.get("slot_key")) == "3":
			selected_heal_rank = 1
		var target_id := player_id
		match target_rule:
			"self_only":
				target_id = player_id
			"friendly":
				target_id = tank_id
				main.call("_choose_target", "tank")
			"friendly_or_undead_hostile":
				target_id = tank_id
				main.call("_choose_target", "tank")
			"friendly_or_demon_or_undead_hostile":
				target_id = tank_id
				main.call("_choose_target", "tank")
			"friendly_knocked_out":
				for _hit in range(12):
					if not core.call("queue_practice_damage") or int(main.call("_advance_core_combat_tick")) < 0:
						_fail("resurrection test should create the KO target through the core")
						_finish(1)
						return
				target_id = tank_id
				main.call("_choose_target", "tank")
			"hostile":
				target_id = enemy_id
				main.call("_choose_target", "training_enemy")
			_:
				_fail("hotbar skill has an unsupported target rule: %s" % target_rule)
				_finish(1)
				return
		slot.pressed.emit()
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("hotbar request should advance through the core for %s" % skill_id)
			_finish(1)
			return
		var player_event: Dictionary = {}
		for event in core.call("combat_events"):
			if event is Dictionary and int(event.get("actor", -1)) == player_id and str(event.get("skill_id", "")) == skill_id:
				player_event = event
		if player_event.is_empty() or int(player_event.get("target", -1)) != target_id:
			_fail("slot %s should request %s against EntityId %d through the player path" % [slot.get("slot_key"), skill_id, target_id])
			_finish(1)
			return
		if selected_heal_rank > 0:
			var completed_event: Dictionary = {}
			for event in core.call("combat_events"):
				if event is Dictionary and int(event.get("actor", -1)) == player_id and event.get("kind") == "cast_completed" and event.get("skill_id") == "al_heal":
					completed_event = event
			var heal_status: Dictionary = core.call("combat_status", player_id)
			var heal_cooldowns: Dictionary = heal_status.get("cooldowns", {})
			if completed_event.is_empty() or int(completed_event.get("skill_rank", 0)) != selected_heal_rank:
				_fail("the selected AL_HEAL rank should execute immediately through the hotbar")
				_finish(1)
				return
			var heal_cast: Dictionary = heal_status.get("cast", {})
			if int(heal_status.get("recovery_remaining_ticks", 0)) != 20 or int(heal_cooldowns.get("al_heal", 0)) != 0 or not heal_cast.is_empty():
				_fail("AL_HEAL should use one-second actor recovery without a skill cooldown or active cast")
				_finish(1)
				return
		main.call("_refresh_hud")
	var basic_slot := skill_slots.get_child(0) as Button
	basic_slot.call("apply_status", {"cooldowns": {"al_heal": 5}, "gcd_remaining_ticks": 4, "recovery_remaining_ticks": 2}, 0, 100)
	if basic_slot.disabled or not str(basic_slot.get_node("HintLabel").text).contains("MP不足") or not bool(basic_slot.get_node("CooldownFill").visible):
		_fail("MP/CD hints should not disable skill requests")
		_finish(1)
		return
	main.call("_reset_training")
	var q_event := InputEventKey.new()
	q_event.pressed = true
	q_event.keycode = KEY_Q
	main.call("_unhandled_input", q_event)
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("Q alias should submit the basic heal through the same combat path")
		_finish(1)
		return
	var q_alias_found := false
	for event in core.call("combat_events"):
		q_alias_found = q_alias_found or (event is Dictionary and int(event.get("actor", -1)) == player_id and event.get("skill_id") == "al_heal" and int(event.get("target", -1)) == tank_id)
	if not q_alias_found:
		_fail("Q should remain an alias for slot 1 basic heal")
		_finish(1)
		return
	print("HUD_VERIFY_HOTBAR_OK skills=14 buttons=14 ui_rank_cycle=1-10 instant=true acd=20 skill_cd=0 q_alias=true request_gate=false")

	for keycode in [KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_E]:
		var key_event := InputEventKey.new()
		key_event.pressed = true
		key_event.keycode = keycode
		main.call("_unhandled_input", key_event)
		var expected_id := player_id
		match keycode:
			KEY_F2: expected_id = tank_id
			KEY_F3: expected_id = int(ids["melee_dps"])
			KEY_F4: expected_id = int(ids["magic_dps"])
			KEY_E: expected_id = enemy_id
		if int(main.get("selected_entity_id")) != expected_id:
			_fail("F1-F4/E selection should update the single selected EntityId")
			_finish(1)
			return
	main.call("_select_entity", -999)
	if int(main.get("selected_entity_id")) != player_id:
		_fail("invalid EntityId should fall back to the current player EntityId")
		_finish(1)
		return
	var enemy_world_pos: Vector3 = main.get_node("TrainingEnemy").global_position
	var camera := main.get_node("Camera3D") as Camera3D
	var enemy_screen_pos := camera.unproject_position(enemy_world_pos + Vector3.UP * 0.8)
	if not main.call("_pick_entity_from_world", enemy_screen_pos) or int(main.get("selected_entity_id")) != enemy_id:
		_fail("camera ray picking should select the visible actor through its world collider")
		_finish(1)
		return
	var enemy_ring: MeshInstance3D = main.get("selection_ring_nodes")[enemy_id]
	if not enemy_ring.visible:
		_fail("world selection should show the selected actor's field ring")
		_finish(1)
		return
	var ray_origin := camera.project_ray_origin(enemy_screen_pos)
	var ray_direction := camera.project_ray_normal(enemy_screen_pos)
	var target_point := enemy_world_pos + Vector3.UP * 0.8
	var wall := StaticBody3D.new()
	wall.collision_layer = 1
	wall.collision_mask = 0
	var wall_shape := CollisionShape3D.new()
	var wall_box := BoxShape3D.new()
	wall_box.size = Vector3(4.0, 4.0, 0.5)
	wall_shape.shape = wall_box
	wall.add_child(wall_shape)
	main.add_child(wall)
	wall.global_position = ray_origin + ray_direction * ray_origin.distance_to(target_point) * 0.55
	wall.look_at(target_point, Vector3.UP)
	await _wait_physics_frames(2)
	if main.call("_pick_entity_from_world", enemy_screen_pos) or int(main.get("selected_entity_id")) != enemy_id:
		_fail("world ray picking should respect a nearer terrain-layer occluder")
		_finish(1)
		return
	wall.queue_free()
	await _wait_physics_frames(2)
	var selected_before_empty_click := int(main.get("selected_entity_id"))
	var empty_ground := camera.unproject_position(Vector3(2.0, 0.0, 0.0))
	if main.call("_pick_entity_from_world", empty_ground) or int(main.get("selected_entity_id")) != selected_before_empty_click:
		_fail("ground or empty clicks should preserve the current selection")
		_finish(1)
		return
	var ui_root := hud.get_node("Layout") as Control
	if ui_root.mouse_filter != Control.MOUSE_FILTER_IGNORE or tank_row.mouse_filter != Control.MOUSE_FILTER_STOP or tank_row.focus_mode != Control.FOCUS_NONE:
		_fail("HUD should ignore blank space, consume row clicks, and avoid keyboard focus")
		_finish(1)
		return
	tank_row.pressed.emit()
	if int(main.get("selected_entity_id")) != tank_id or int(tank_row.get("entity_id")) != tank_id:
		_fail("party row click signal should select its EntityId")
		_finish(1)
		return
	var wait_button := hud.get_node("Layout/CommandPanel/Content/MainActionRow/Orders/WaitButton") as Button
	for pressed in [true, false]:
		var order_click := InputEventMouseButton.new()
		order_click.button_index = MOUSE_BUTTON_LEFT
		order_click.pressed = pressed
		order_click.position = wait_button.get_global_rect().get_center()
		order_click.global_position = order_click.position
		get_root().push_input(order_click)
	await process_frame
	if str(core.call("party_state").get("order", "")) != "wait" or int(main.get("selected_entity_id")) != tank_id:
		_fail("a synthetic GUI click should issue Wait without reaching world selection")
		_finish(1)
		return
	main.call("_set_camp_mode")
	if not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/PartyMode").text).contains("狩り: 定点"):
		_fail("the accepted Camp mode should appear in the ordinary party status row")
		_finish(1)
		return
	main.call("_set_mobile_mode")
	if not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/PartyMode").text).contains("狩り: 移動"):
		_fail("the accepted MoveWithPlayer mode should appear in the ordinary party status row")
		_finish(1)
		return
	main.call("_order_follow")
	var practice_toggle := hud.get_node("Layout/CommandPanel/Content/UtilityRow/PracticeToggle") as Button
	practice_toggle.pressed.emit()
	if not hud.call("is_practice_open"):
		_fail("practice controls should open only on an explicit toggle")
		_finish(1)
		return
	var axis_rows := {
		"hp": "HpAxisRow",
		"mana": "ManaAxisRow",
		"statuses": "StatusesAxisRow",
		"threat": "ThreatAxisRow",
		"telegraph": "TelegraphAxisRow",
	}
	for axis in axis_rows:
		var row_path := "Layout/PracticePanel/Content/Items/PerceptionAxes/%s" % axis_rows[axis]
		var axis_row := hud.get_node(row_path)
		var tier_select := axis_row.get_node("Tier") as OptionButton
		if tier_select.item_count != 3:
			_fail("each perception axis should have its own three-tier selector: %s" % axis)
			_finish(1)
			return
		if axis == "hp":
			tier_select.select(1)
			tier_select.item_selected.emit(1)
			if str(core.call("perception_tiers").get("hp", "")) != "life_sense":
				_fail("HP tier selector should update only the legacy health sense")
				_finish(1)
				return
			(axis_row.get_node("Reset") as Button).pressed.emit()
			continue
		tier_select.select(1)
		tier_select.item_selected.emit(1)
		var tier_snapshot: Dictionary = core.call("perception_tiers")
		if str(tier_snapshot.get(axis, "")) != "basic" or str(tier_snapshot.get("hp", "")) != "untrained":
			_fail("setting %s should not raise another perception axis" % axis)
			_finish(1)
			return
		(axis_row.get_node("Advance") as Button).pressed.emit()
		tier_snapshot = core.call("perception_tiers")
		if str(tier_snapshot.get(axis, "")) != "precise":
			_fail("the %s axis should advance independently" % axis)
			_finish(1)
			return
		if axis == "mana":
			hud.append_combat_feedback({"kind": "damage", "target_role": "tank"})
			hud.set_feedback("tier-clear-private-fixture")
		(axis_row.get_node("Reset") as Button).pressed.emit()
		tier_snapshot = core.call("perception_tiers")
		if str(tier_snapshot.get(axis, "")) != "none":
			_fail("the %s axis should reset without changing other tiers" % axis)
			_finish(1)
			return
		if axis == "mana" and not hud.combat_log_messages().is_empty():
			_fail("lowering a perception tier should clear historical combat log entries")
			_finish(1)
			return
		if axis == "mana" and _message_history_contains(hud, "tier-clear-private-fixture"):
			_fail("lowering a perception tier should clear old system notifications with the combat history")
			_finish(1)
			return
	var perception_summary := hud.get_node("Layout/HotbarPanel/Content/PerceptionSummary") as Label
	if not perception_summary.text.contains("HP:未習得") or not perception_summary.text.contains("MP:未習得"):
		_fail("the hotbar should summarize current perception tiers")
		_finish(1)
		return
	var sense_button := hud.get_node("Layout/PracticePanel/Content/Items/SenseButton") as Button
	sense_button.pressed.emit()
	if sense_button.focus_mode != Control.FOCUS_NONE or get_root().gui_get_focus_owner() != null:
		_fail("HUD buttons should not retain keyboard focus")
		_finish(1)
		return
	var log_toggle := hud.get_node("Layout/CommandPanel/Content/TabHeader/CombatLogTab") as Button
	log_toggle.pressed.emit()
	if not hud.call("combat_log_is_open") or hud.call("is_practice_open"):
		_fail("the combat log should open on demand and replace the practice panel")
		_finish(1)
		return
	log_toggle.pressed.emit()
	hud.clear_combat_log()
	hud.append_combat_feedback({"kind": "request_rejected", "rejection_reason": "cooldown"})
	hud.append_combat_feedback({"kind": "request_rejected", "rejection_reason": "cooldown"})
	if hud.combat_log_messages().size() != 1 or not str(hud.combat_log_messages()[0]).contains("×2"):
		_fail("repeated identical player rejections should coalesce in the combat log")
		_finish(1)
		return
	hud.clear_combat_log()
	hud.append_combat_feedback({"kind": "request_rejected", "source_id": player_id, "skill_id": "al_heal", "target_id": tank_id, "rejection_reason": "cooldown"})
	hud.append_combat_feedback({"kind": "request_rejected", "source_id": player_id, "skill_id": "quick_heal", "target_id": tank_id, "rejection_reason": "cooldown"})
	if hud.combat_log_messages().size() != 2:
		_fail("different rejected skills should not be merged by a common message prefix")
		_finish(1)
		return
	hud.clear_combat_log()
	var mana_spent_message := str(hud.append_combat_feedback({"kind": "mana_spent", "source_role": "player", "amount": 8}))
	var mana_restored_message := str(hud.append_combat_feedback({"kind": "mana_restored", "source_role": "magic_dps", "target_role": "tank", "amount": 5}))
	if not mana_spent_message.contains("自分") or not mana_spent_message.contains("8") or not mana_restored_message.contains("Mage") or not mana_restored_message.contains("Tank") or not mana_restored_message.contains("5"):
		_fail("MP feedback should use the projected source/target and amount fields")
		_finish(1)
		return
	hud.clear_combat_log()
	var hidden_damage: String = str(hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank"}))
	if _contains_digits(hidden_damage) or not hidden_damage.contains("被弾"):
		_fail("hidden damage amounts should remain qualitative in combat feedback")
		_finish(1)
		return
	var zero_damage: String = str(hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": 0}))
	if not zero_damage.contains("0"):
		_fail("an authorized numeric zero should remain distinct from a hidden amount")
		_finish(1)
		return
	var basic_status_event: String = str(hud.append_combat_feedback({"kind": "status_applied", "target_role": "tank", "status_name": "毒"}))
	var precise_status_event: String = str(hud.append_combat_feedback({"kind": "status_applied", "target_role": "tank", "status_name": "毒", "remaining_ticks": 0, "stacks": 0, "remaining_shield": 0}))
	if _contains_digits(basic_status_event) or not precise_status_event.contains("残り0 tick") or not precise_status_event.contains("stack 0") or not precise_status_event.contains("盾残量0"):
		_fail("combat status feedback should show precise details only when the projected event contains them")
		_finish(1)
		return
	hud.clear_combat_log()
	for amount in range(170):
		hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": amount})
	if hud.combat_log_messages().size() != 150 or str(hud.combat_log_messages()[0]) != "訓練敵がTankに 20ダメージ":
		_fail("combat history should keep only the newest 150 projected events")
		_finish(1)
		return
	log_toggle.pressed.emit()
	for _frame in range(5):
		await process_frame
	var log_scroll := hud.get_node("Layout/CommandPanel/Content/CombatLogPage/LogViewport/LogScroll") as ScrollContainer
	if not hud.call("combat_log_is_open") or log_scroll.get_v_scroll_bar().max_value <= 0.0:
		_fail("combat history should remain scrollable when it reaches the retention limit")
		_finish(1)
		return
	await process_frame
	var log_bar := log_scroll.get_v_scroll_bar()
	var log_rows := hud.get_node("Layout/CommandPanel/Content/CombatLogPage/LogViewport/LogScroll/Rows") as VBoxContainer
	var latest_entries := hud.get_node("Layout/CommandPanel/Content/CombatLogPage/LatestEntries") as Button
	log_scroll.scroll_vertical = int(log_bar.max_value / 2.0)
	for _frame in range(5):
		await process_frame
	var prior_log_scroll := float(log_scroll.scroll_vertical)
	var removed_row := log_rows.get_child(0) as Control
	var expected_removed_height := removed_row.get_combined_minimum_size().y + log_rows.get_theme_constant("separation")
	hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": 170})
	for _frame in range(5):
		await process_frame
	if absf(float(log_scroll.scroll_vertical) - maxf(0.0, prior_log_scroll - expected_removed_height)) > 4.0 or not latest_entries.visible:
		_fail("evicting the oldest log row should preserve history position and show a latest-entry affordance: prior=%s expectedRemoval=%s current=%s max=%s latest=%s" % [str(prior_log_scroll), str(expected_removed_height), str(log_scroll.scroll_vertical), str(log_bar.max_value), str(latest_entries.visible)])
		_finish(1)
		return
	latest_entries.pressed.emit()
	for _frame in range(5):
		await process_frame
	if log_bar.max_value - log_bar.page - log_scroll.scroll_vertical > 20.0 or latest_entries.visible:
		_fail("the latest-entry action should return to the bottom and clear the new-entry count: max=%s scroll=%s latest=%s rect=%s" % [str(log_bar.max_value), str(log_scroll.scroll_vertical), str(latest_entries.visible), str(log_scroll.get_global_rect())])
		_finish(1)
		return
	hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": 171})
	for _frame in range(5):
		await process_frame
	if log_bar.max_value - log_bar.page - log_scroll.scroll_vertical > 20.0 or latest_entries.visible:
		_fail("new combat events should keep following the latest row while the reader is at the bottom")
		_finish(1)
		return
	var zoom_before_log_wheel := (main.get("camera") as Camera3D).size
	var log_scroll_before_wheel := float(log_scroll.scroll_vertical)
	var log_wheel := InputEventMouseButton.new()
	log_wheel.button_index = MOUSE_BUTTON_WHEEL_UP
	log_wheel.pressed = true
	log_wheel.position = log_scroll.get_global_rect().get_center()
	log_wheel.global_position = log_wheel.position
	get_root().push_input(log_wheel)
	await process_frame
	await process_frame
	if (main.get("camera") as Camera3D).size != zoom_before_log_wheel or float(log_scroll.scroll_vertical) >= log_scroll_before_wheel:
		_fail("wheel input over the combat log should scroll its history without changing camera zoom: zoom %s->%s, scroll %s->%s, rect=%s" % [str(zoom_before_log_wheel), str((main.get("camera") as Camera3D).size), str(log_scroll_before_wheel), str(log_scroll.scroll_vertical), str(log_scroll.get_global_rect())])
		_finish(1)
		return
	hud.call("select_command_tab", "operation")
	var field_wheel := InputEventMouseButton.new()
	field_wheel.button_index = MOUSE_BUTTON_WHEEL_DOWN
	field_wheel.pressed = true
	field_wheel.position = Vector2(640.0, 360.0)
	field_wheel.global_position = field_wheel.position
	var zoom_before_field_wheel := (main.get("camera") as Camera3D).size
	get_root().push_input(field_wheel)
	await process_frame
	if not is_equal_approx((main.get("camera") as Camera3D).size, zoom_before_field_wheel + 2.0):
		_fail("wheel input over the open field should reach camera zoom after GUI controls consume their own events zoom=%s->%s command=%s log=%s active=%s paused=%s game_paused=%s hovered=%s" % [str(zoom_before_field_wheel), str((main.get("camera") as Camera3D).size), str(hud.get_node("Layout/CommandPanel").get_global_rect()), str(log_scroll.get_global_rect()), str(hud.call("active_command_tab")), str(paused), str(hud.get("_gameplay_paused")), str(get_root().gui_get_hovered_control())])
		_finish(1)
		return
	var before_empty_consume: int = hud.combat_log_messages().size()
	main.call("_consume_combat_feedback")
	main.call("_consume_combat_feedback")
	if hud.combat_log_messages().size() != before_empty_consume:
		_fail("combat feedback consumption should not replay a previously consumed tick")
		_finish(1)
		return
	hud.clear_combat_log()

	var synthetic_view: Dictionary = core.call("perception_view").duplicate(true)
	synthetic_view["perception_tiers"] = {"hp": "untrained", "mana": "basic", "statuses": "basic", "threat": "basic", "telegraph": "none"}
	var synthetic_entities: Array = synthetic_view.get("entities", [])
	for entity in synthetic_entities:
		if not entity is Dictionary:
			continue
		if int(entity.get("id", -1)) == tank_id:
			entity.erase("current_mp")
			entity.erase("maximum_mp")
			entity["mana_percentage"] = 0
			entity["status_present"] = true
			entity["statuses"] = [
				{"id": "poison", "display_name": "毒", "classification": "harmful"},
				{"id": "poison", "display_name": "毒", "classification": "harmful", "source": "hidden"},
			]
		if int(entity.get("id", -1)) == enemy_id:
			entity["threat_target_role"] = "magic_dps"
			entity["threat_ranks"] = [
				{"rank": 1, "target_id": player_id, "target_role": "player"},
				{"rank": 2, "target_id": tank_id, "target_role": "tank"},
			]
	hud.apply_view(synthetic_view, tank_id, core.call("combat_session_summary"), core.call("combat_report"), core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
	var synthetic_tank_row := hud.call("party_row_for", tank_id) as Control
	var synthetic_tank_overhead := overlay_layer.call("entry_for", tank_id) as Control
	var synthetic_tank_mana_bar := synthetic_tank_overhead.get_node("Content/ManaBar") as ProgressBar
	var synthetic_target_mana := hud.get_node("Layout/TargetPanel/Content/TargetManaRow") as Control
	if not synthetic_tank_mana_bar.visible or synthetic_tank_mana_bar.value != 0.0 or not synthetic_tank_mana_bar.tooltip_text.is_empty() or synthetic_tank_overhead.find_child("ManaText", true, false) != null or not synthetic_target_mana.visible:
		_fail("basic mana perception should show its projected bar, including a meaningful zero, without overhead text")
		_finish(1)
		return
	var tank_status_icons := synthetic_tank_row.get_node("Content/SupportRow/StatusIcons") as HBoxContainer
	var tank_status_icon := tank_status_icons.get_child(0) as TextureRect
	var target_status_label := hud.get_node("Layout/TargetPanel/Content/TargetStatus") as Label
	if tank_status_icons.get_child_count() != 1 or not tank_status_icon.tooltip_text.contains("毒") or not tank_status_icon.tooltip_text.contains("有害") or tank_status_icon.tooltip_text.contains("hidden") or tank_status_icon.tooltip_text.contains("残り") or target_status_label.text != "毒":
		_fail("basic status icons should deduplicate IDs and omit source and duration details")
		_finish(1)
		return
	hud.apply_view(synthetic_view, enemy_id, core.call("combat_session_summary"), core.call("combat_report"), core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
	var threat_text := str(hud.get_node("Layout/TargetPanel/Content/ThreatTarget").text)
	if not threat_text.contains("敵の注目: Mage") or not threat_text.contains("1:自分 > 2:Tank") or threat_text.contains("(100)"):
		_fail("basic threat perception should separate attention target from qualitative rank order")
		_finish(1)
		return
	var tank_threat_label := synthetic_tank_row.get_node("Content/SupportRow/ThreatMark") as Label
	if tank_threat_label.text != "敵意" or not tank_threat_label.tooltip_text.contains("順位 2") or tank_threat_label.tooltip_text.contains("threat"):
		_fail("party rows should retain threat rank in an on-demand tooltip without the hidden value")
		_finish(1)
		return
	synthetic_view["perception_tiers"]["mana"] = "precise"
	synthetic_view["perception_tiers"]["statuses"] = "precise"
	synthetic_view["perception_tiers"]["threat"] = "precise"
	for entity in synthetic_entities:
		if not entity is Dictionary:
			continue
		if int(entity.get("id", -1)) == tank_id:
			entity.erase("mana_percentage")
			entity["current_mp"] = 0
			entity["maximum_mp"] = 80
			entity["statuses"] = [{"id": "poison", "display_name": "毒", "classification": "harmful", "remaining_ticks": 0, "stacks": 0, "remaining_shield": 0}]
		if int(entity.get("id", -1)) == enemy_id:
			entity["threat_ranks"] = [
				{"rank": 1, "target_id": player_id, "target_role": "player", "threat": 0},
				{"rank": 2, "target_id": tank_id, "target_role": "tank", "threat": 80},
			]
	hud.apply_view(synthetic_view, tank_id, core.call("combat_session_summary"), core.call("combat_report"), core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
	var precise_status_icon := tank_status_icons.get_child(0) as TextureRect
	var precise_tank_mana_bar := synthetic_tank_overhead.get_node("Content/ManaBar") as ProgressBar
	var target_mana_text := hud.get_node("Layout/TargetPanel/Content/TargetManaRow/TargetManaText") as Label
	if not precise_tank_mana_bar.visible or precise_tank_mana_bar.value != 0.0 or not precise_tank_mana_bar.tooltip_text.is_empty() or synthetic_tank_overhead.find_child("ManaText", true, false) != null or target_mana_text.text != "0 / 80 MP" or not precise_status_icon.tooltip_text.contains("残り: 0.00秒") or not precise_status_icon.tooltip_text.contains("stack: 0") or not precise_status_icon.tooltip_text.contains("盾残量: 0") or not target_status_label.tooltip_text.contains("残り: 0.00秒") or not target_status_label.tooltip_text.contains("stack 0") or not target_status_label.tooltip_text.contains("盾残量0"):
		_fail("precise mana values should stay in the existing target detail, while status tooltips retain authorized numeric zero values")
		_finish(1)
		return
	hud.apply_view(synthetic_view, enemy_id, core.call("combat_session_summary"), core.call("combat_report"), core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
	threat_text = str(hud.get_node("Layout/TargetPanel/Content/ThreatTarget").text)
	if not threat_text.contains("敵の注目: Mage") or not threat_text.contains("1:自分(0) > 2:Tank(80)"):
		_fail("precise threat values should coexist with the separately projected attention target")
		_finish(1)
		return
	synthetic_view["perception_tiers"] = {"hp": "untrained", "mana": "none", "statuses": "none", "threat": "none", "telegraph": "none"}
	for entity in synthetic_entities:
		if not entity is Dictionary:
			continue
		if int(entity.get("id", -1)) == tank_id:
			entity.erase("mana_percentage")
			entity.erase("current_mp")
			entity.erase("maximum_mp")
			entity.erase("statuses")
			entity["status_present"] = false
		if int(entity.get("id", -1)) == enemy_id:
			entity.erase("threat_ranks")
			entity.erase("threat_target_role")
	hud.apply_view(synthetic_view, tank_id, core.call("combat_session_summary"), core.call("combat_report"), core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
	if synthetic_tank_mana_bar.visible or synthetic_tank_mana_bar.value != 0.0 or not synthetic_tank_mana_bar.tooltip_text.is_empty() or synthetic_target_mana.visible or target_status_label.text != "状態なし" or tank_status_icons.get_child_count() == 0 or (tank_status_icons.get_child(0) as TextureRect).tooltip_text != "状態なし" or (tank_status_icons.get_child(0) as TextureRect).tooltip_text.contains("毒") or not tank_threat_label.text.is_empty() or not tank_threat_label.tooltip_text.is_empty():
		_fail("target changes and lost perception tiers should clear prior mana, status, and threat values")
		_finish(1)
		return
	main.call("_refresh_hud")
	hud.clear_combat_log()
	main.call("_clear_floating_numbers")
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "target_role": "tank"})
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "target_role": "tank", "effective_hp_amount": 0, "sequence": 1})
	var floating_numbers: Dictionary = hud.call("world_combat_number_pool_stats")
	if int(floating_numbers.get("active", -1)) != 0:
		_fail("floating damage numbers should omit hidden and zero amounts")
		_finish(1)
		return
	for number_index in range(8):
		main.call("_show_combat_event_visual", {"kind": "heal", "target_id": tank_id, "target_role": "tank", "effective_hp_amount": number_index, "sequence": number_index})
	floating_numbers = hud.call("world_combat_number_pool_stats")
	if int(floating_numbers.get("active", -1)) != 7 or int(floating_numbers.get("allocated", -1)) > int(floating_numbers.get("capacity", 0)):
		_fail("floating combat numbers should keep each positive projected event independently within the bounded pool")
		_finish(1)
		return
	var test_warning := {"id": 9001, "shape": "cone", "center": Vector3.ZERO, "direction": Vector3.FORWARD, "range_m": 4.0, "half_angle_degrees": 28.0, "caster_role": "training_enemy"}
	main.call("_apply_telegraph_specs", [test_warning])
	var telegraph_map: Dictionary = main.get("telegraph_nodes")
	var first_telegraph := telegraph_map[9001] as MeshInstance3D
	var first_telegraph_instance := first_telegraph.get_instance_id()
	main.call("_apply_telegraph_specs", [test_warning.duplicate(true)])
	telegraph_map = main.get("telegraph_nodes")
	if int((telegraph_map[9001] as MeshInstance3D).get_instance_id()) != first_telegraph_instance or telegraph_map.size() != 1:
		_fail("a stable telegraph ID should reuse its MeshInstance3D across refreshes")
		_finish(1)
		return
	var detailed_warning := test_warning.duplicate(true)
	detailed_warning["remaining_ticks"] = 9
	detailed_warning["base_damage"] = 80
	detailed_warning["skill_name"] = "扇形攻撃"
	main.call("_set_perception_axis", "telegraph", "precise")
	hud.apply_telegraphs([detailed_warning])
	if not hud.get_node("Layout/TargetPanel/Content/TelegraphSummary").tooltip_text.contains("基礎ダメージ80") or not hud.get_node("Layout/TargetPanel/Content/TelegraphSummary").tooltip_text.contains("対象の軽減等を適用する前"):
		_fail("precise telegraph guidance should label its damage as a base estimate")
		_finish(1)
		return
	main.call("_show_combat_event_visual", {"kind": "damage", "target_id": tank_id, "target_role": "tank", "effective_hp_amount": 80, "sequence": 101})
	hud.append_combat_feedback({"kind": "damage", "source_role": "training_enemy", "target_role": "tank", "amount": 80})
	main.call("_set_perception_axis", "telegraph", "none")
	if int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 0 or not hud.combat_log_messages().is_empty() or not hud.get_node("Layout/TargetPanel/Content/TelegraphSummary").tooltip_text.is_empty() or not main.get("telegraph_nodes").is_empty():
		_fail("lowering perception should immediately clear prior floating numbers, projected history, and detailed telegraph display")
		_finish(1)
		return
	main.call("_apply_telegraph_specs", [])
	telegraph_map = main.get("telegraph_nodes")
	if not telegraph_map.is_empty() or not str(hud.get_node("Layout/TargetPanel/Content/TelegraphSummary").text).is_empty():
		_fail("telegraph cancellation should remove its visual and clear the summary")
		_finish(1)
		return
	print("HUD_VERIFY_PHASE5CD_OK axes=independent basic=rounded+qualitative precise=numeric-zero status-dedupe=true threat=rank+attention separate log-cap=150 downgrade-clear=true number-pool=128 independent=true zero-omitted=true telegraph-reuse=true")
	practice_toggle.pressed.emit()

	for _hit in range(30):
		if not core.call("queue_practice_damage") or int(main.call("_advance_core_combat_tick")) < 0:
			_fail("training damage should reach the core for KO selection coverage")
			_finish(1)
			return
	main.call("_refresh_hud")
	view = core.call("perception_view")
	var knocked_out_tank := _entity_by_id(view, tank_id)
	if knocked_out_tank.get("alive", true):
		_fail("KO selection fixture should knock out Tank: hp=%s/%s session=%s party=%s" % [str(knocked_out_tank.get("current_hp", "hidden")), str(knocked_out_tank.get("maximum_hp", "hidden")), str(core.call("combat_session_summary")), str(core.call("party_state"))])
		_finish(1)
		return
	tank_row.pressed.emit()
	if int(main.get("selected_entity_id")) != tank_id or not str(tank_row.get_node("Content/IdentityRow/LifeState").text).contains("KO"):
		_fail("a KO party member should remain selectable and visibly marked")
		_finish(1)
		return
	print("HUD_VERIFY_SELECTION_OK entity_id=true invalid_fallback=true hotkeys=true world_pick=true terrain_occlusion=true empty_click=preserved ko_select=true ui_filters=ignore+consume")
	main.call("_start_combat_session")
	if not core.call("combat_session_summary").is_empty() or not str(hud.get_node("Layout/CommandPanel/Content/TabHeader/MessagePreview").text).contains("生存中の敵"):
		_fail("F5 on an explicitly selected KO ally should show the core reason without falling back to the training enemy")
		_finish(1)
		return
	hud.set_feedback("reset-clear-private-fixture")
	main.call("_reset_training")
	if _message_history_contains(hud, "reset-clear-private-fixture"):
		_fail("training reset should clear messages from its previous field state")
		_finish(1)
		return
	main.call("_start_combat_session")
	if not bool(core.call("combat_session_summary").get("active", false)) or int(core.call("party_state").get("target_id", -1)) != enemy_id or not core.call("combat_report").is_empty() or not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/CombatState").text).contains("戦闘中") or not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/PartyMode").text).contains("訓練敵"):
		_fail("F5 on a living party member should use the documented training enemy fallback and hide any prior report during combat")
		_finish(1)
		return
	main.call("_order_rest")
	if not str(hud.get_node("Layout/CommandPanel/Content/TabHeader/MessagePreview").text).contains("戦闘中は休憩できません") or str(core.call("party_state").get("order", "")) != "attack":
		_fail("a rejected Rest command should show the core reason and leave the accepted Attack order unchanged")
		_finish(1)
		return
	main.call("_retreat_combat_session")
	if not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/CombatState").text).contains("撤退中"):
		_fail("F6 should expose the core-accepted Retreat order in the party state row")
		_finish(1)
		return
	if not core.call("combat_report").is_empty():
		_fail("an active combat should not expose its report before the retreat completes")
		_finish(1)
		return
	if int(main.call("_advance_core_combat_tick")) < 0:
		_fail("the actual main scene should advance the retreat through its normal core tick")
		_finish(1)
		return
	var completed_report: Dictionary = core.call("combat_report")
	main.call("_refresh_hud")
	var report_toggle := hud.get_node("Layout/CommandPanel/Content/UtilityRow/ReportToggle") as Button
	if completed_report.is_empty() or not report_toggle.visible or report_toggle.text != "新着" or hud.call("report_is_open"):
		_fail("an ended combat should expose one new-result affordance after the core report is available")
		_finish(1)
		return
	report_toggle.pressed.emit()
	var report_outcome := report_panel.get_node("Content/OutcomeSummary") as Label
	var actor_rows := report_panel.get_node("Content/ReportScroll/Sections/ActorRows") as VBoxContainer
	if not hud.call("report_is_open") or report_toggle.text != "閉じる" or not report_outcome.text.contains("撤退") or actor_rows.get_child_count() < 15:
		_fail("the manually opened result panel should show the actual Retreat outcome and per-actor identity rows")
		_finish(1)
		return
	for actor in completed_report.get("actors", []):
		if not actor is Dictionary or not actor.has("actor_id") or not actor.has("faction") or not actor.has("display_name") or not actor.has("is_player"):
			_fail("completed actor report rows should carry their end-of-session ID, faction, display name, and player identity")
			_finish(1)
			return
	var frozen_report := completed_report.duplicate(true)
	main.call("_order_rest")
	for _rest_tick in range(10):
		if int(main.call("_advance_core_combat_tick")) < 0:
			_fail("rest after combat should continue through the existing core tick")
			_finish(1)
			return
	if core.call("combat_report") != frozen_report or not str(hud.get_node("Layout/CommandPanel/Content/StatusRow/CombatState").text).contains("休憩中") or not hud.call("report_is_open"):
		_fail("rest outside combat should show the current Rest state and keep the frozen result panel available")
		_finish(1)
		return
	var escape_report := InputEventKey.new()
	escape_report.pressed = true
	escape_report.keycode = KEY_ESCAPE
	get_root().push_input(escape_report)
	await process_frame
	if hud.call("report_is_open") or report_toggle.text != "結果":
		_fail("Escape should close the open result panel before it can cancel a cast")
		_finish(1)
		return
	main.call("_start_combat_session")
	if not core.call("combat_report").is_empty() or report_toggle.visible or hud.call("report_is_open"):
		_fail("a second battle should clear the prior report and close its result panel")
		_finish(1)
		return
	main.call("_reset_training")
	if not core.call("combat_report").is_empty() or report_toggle.visible:
		_fail("training reset should clear the latest report and its result affordance")
		_finish(1)
		return
	print("HUD_VERIFY_PHASE5EF_OK report=ended-retreat-identity-freeze-rest-reset-rebattle=true invalid_f5_no_fallback=true input=gui-order-click-wheel-escape=true")

	var original_size := window.size
	var layout_report := report_data.duplicate(true)
	layout_report["started_at_tick"] = 900
	layout_report["ended_at_tick"] = 980
	for actor_index in range(6, 19):
		layout_report["actors"].append({"actor_id": actor_index, "faction": "enemy", "display_name": "敵%d" % actor_index, "is_player": false, "damage_dealt": actor_index * 5, "healing_effective": 0, "overheal": 0, "shield_absorbed": 0, "mana_spent": 0, "mana_restored": 0, "knockouts": 0, "revives": 0, "cleansed_status_count": 0, "beneficial_status_applications": 0})
	for axis in ["hp", "mana", "statuses", "threat", "telegraph"]:
		main.call("_set_perception_axis", axis, "precise")
	main.call("_refresh_hud")
	main.get_node("PauseCoordinator").set_physics_process(false)
	var progression_toggle := hud.get_node("Layout/CommandPanel/Content/UtilityRow/ProgressionToggle") as Button
	var progression_scroll := hud.get_node("Layout/ProgressionPanel/Content/ProgressionScroll") as ScrollContainer
	var progression_fixture: Dictionary = core.call("player_progression")
	var fixture_items: Array[Dictionary] = []
	for index in range(16):
		fixture_items.append({"id": "fixture_%d" % index, "display_name": "検証品%d" % index, "count": 1})
	progression_fixture["items"] = fixture_items
	for requested_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = requested_size
		await process_frame
		hud.call("select_command_tab", "operation")
		hud.call("show_first_run_help")
		await process_frame
		var help_rect := first_run_help.get_global_rect()
		if not _inside_viewport(help_rect, float(requested_size.x), float(requested_size.y)):
			_fail("first-run guide should stay inside %dx%d viewport bounds" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		main.call("_unhandled_input", _key_event(KEY_ESCAPE))
		if bool(hud.call("is_help_open")):
			_fail("Escape should close first-run guide at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		var layout_view: Dictionary = core.call("perception_view")
		hud.apply_view(layout_view, int(main.get("selected_entity_id")), core.call("combat_session_summary"), layout_report, core.call("party_state"), core.call("combat_status", player_id), int(core.call("current_tick")))
		var width := float(window.size.x)
		var height := float(window.size.y)
		var self_rect := (hud.get_node("Layout/SelfPanel") as Control).get_global_rect()
		var party_rect := (hud.get_node("Layout/PartyPanel") as Control).get_global_rect()
		var command_rect := (hud.get_node("Layout/CommandPanel") as Control).get_global_rect()
		var target_rect := (hud.get_node("Layout/TargetPanel") as Control).get_global_rect()
		var hotbar_rect := (hud.get_node("Layout/HotbarPanel") as Control).get_global_rect()
		var report_rect := (hud.get_node("Layout/ReportPanel") as Control).get_global_rect()
		var progression_rect := (hud.get_node("Layout/ProgressionPanel") as Control).get_global_rect()
		if not _inside_viewport(party_rect, width, height) or not _inside_viewport(command_rect, width, height) or not _inside_viewport(target_rect, width, height) or not _inside_viewport(report_rect, width, height) or not _inside_viewport(progression_rect, width, height) or not _inside_viewport(hotbar_rect, width, height):
			_fail("HUD panels should stay inside %dx%d viewport bounds: party=%s command=%s target=%s report=%s progression=%s hotbar=%s" % [requested_size.x, requested_size.y, str(party_rect), str(command_rect), str(target_rect), str(report_rect), str(progression_rect), str(hotbar_rect)])
			_finish(1)
			return
		if party_rect.intersects(hotbar_rect):
			_fail("party list and hotbar should not overlap at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		if report_rect.intersects(hotbar_rect):
			_fail("report panel should preserve the hotbar clear area at %dx%d: report=%s hotbar=%s" % [requested_size.x, requested_size.y, str(report_rect), str(hotbar_rect)])
			_finish(1)
			return
		hud.call("apply_progression_view", progression_fixture)
		progression_toggle.pressed.emit()
		if not progression_panel.visible or hud.call("report_is_open") or hud.call("is_practice_open") or hud.call("combat_log_is_open") or not _inside_viewport(progression_rect, width, height) or progression_rect.size.x < width * 0.82 or progression_rect.size.y < height * 0.82 or not _inside_viewport(progression_scroll.get_global_rect(), width, height):
			_fail("growth modal should open alone, occupy most of the viewport, and stay onscreen at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		hud.call("_select_progression_tab", "inventory")
		var allocate_control := progression_panel.get_node("Content/ProgressionScroll/Items/Phase7CDControls/StatsPage/AllocationRow/AllocateButton") as Button
		if allocate_control.focus_mode != Control.FOCUS_NONE or get_root().gui_get_focus_owner() != null:
			_fail("growth allocation controls should not retain keyboard focus")
			_finish(1)
			return
		if requested_size == Vector2i(1024, 640):
			if progression_scroll.get_v_scroll_bar().max_value <= progression_scroll.get_v_scroll_bar().page:
				_fail("growth inventory projection should remain scrollable at 1024x640")
				_finish(1)
				return
			progression_scroll.scroll_vertical = int(progression_scroll.get_v_scroll_bar().max_value - progression_scroll.get_v_scroll_bar().page)
			await process_frame
			var growth_scroll_before_wheel := float(progression_scroll.scroll_vertical)
			var growth_zoom_before_wheel := (main.get("camera") as Camera3D).size
			var growth_wheel := InputEventMouseButton.new()
			growth_wheel.button_index = MOUSE_BUTTON_WHEEL_UP
			growth_wheel.pressed = true
			growth_wheel.position = progression_scroll.get_global_rect().get_center()
			growth_wheel.global_position = growth_wheel.position
			if not bool(hud.call("handle_scroll_wheel", growth_wheel)) or progression_scroll.scroll_vertical >= growth_scroll_before_wheel or (main.get("camera") as Camera3D).size != growth_zoom_before_wheel:
				_fail("wheel over the growth dock should scroll inventory without zooming the field")
				_finish(1)
				return
		main.call("_unhandled_input", _key_event(KEY_ESCAPE))
		if progression_panel.visible or report_panel.visible:
			_fail("Escape should close the growth dock before other gameplay input at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		report_toggle.pressed.emit()
		var report_scroll := report_panel.get_node("Content/ReportScroll") as ScrollContainer
		if not hud.call("report_is_open") or hud.call("is_practice_open") or hud.call("combat_log_is_open") or report_toggle.text != "閉じる" or not _inside_viewport(report_scroll.get_global_rect(), width, height) or report_scroll.get_v_scroll_bar().max_value <= report_scroll.get_v_scroll_bar().page:
			_fail("the result dock should open alone and keep a scrollable report inside %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		if requested_size == Vector2i(1024, 640):
			var report_scroll_bar := report_scroll.get_v_scroll_bar()
			report_scroll.scroll_vertical = int(report_scroll_bar.max_value - report_scroll_bar.page)
			await process_frame
			var report_scroll_before_wheel := float(report_scroll.scroll_vertical)
			var report_zoom_before_wheel := (main.get("camera") as Camera3D).size
			var report_wheel := InputEventMouseButton.new()
			report_wheel.button_index = MOUSE_BUTTON_WHEEL_UP
			report_wheel.pressed = true
			report_wheel.position = report_scroll.get_global_rect().get_center()
			report_wheel.global_position = report_wheel.position
			var report_motion := InputEventMouseMotion.new()
			report_motion.position = report_wheel.position
			report_motion.global_position = report_wheel.position
			main.get_viewport().push_input(report_motion, true)
			await process_frame
			main.get_viewport().push_input(report_wheel, true)
			for _frame in range(2):
				await process_frame
			if report_scroll.scroll_vertical >= report_scroll_before_wheel or (main.get("camera") as Camera3D).size != report_zoom_before_wheel:
				_fail("wheel input over the result report should scroll rows without zooming the field: scroll=%s->%s zoom=%s->%s" % [str(report_scroll_before_wheel), str(report_scroll.scroll_vertical), str(report_zoom_before_wheel), str((main.get("camera") as Camera3D).size)])
				_finish(1)
				return
		main.call("_unhandled_input", _key_event(KEY_ESCAPE))
		if hud.call("report_is_open") or report_toggle.text != "結果":
			_fail("the result dock toggle should return to a consistent closed state at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		practice_toggle.pressed.emit()
		var practice_rect := (hud.get_node("Layout/PracticePanel") as Control).get_global_rect()
		if not hud.call("is_practice_open") or hud.call("report_is_open") or hud.call("combat_log_is_open") or practice_toggle.text != "閉じる" or not _inside_viewport(practice_rect, width, height) or practice_rect.intersects(hotbar_rect):
			_fail("scrollable practice controls should fit above the hotbar at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		practice_toggle.pressed.emit()
		log_toggle.pressed.emit()
		var combat_log_rect := (hud.get_node("Layout/CommandPanel") as Control).get_global_rect()
		if not hud.call("combat_log_is_open") or hud.call("is_practice_open") or hud.call("report_is_open") or not _inside_viewport(combat_log_rect, width, height) or combat_log_rect.intersects(hotbar_rect):
			_fail("combat log should fit above the hotbar at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		log_toggle.pressed.emit()
		for slot in slot_buttons:
			if not hotbar_rect.encloses(slot.get_global_rect()):
				_fail("hotbar slot %s should stay inside its panel at %dx%d" % [slot.get("slot_key"), requested_size.x, requested_size.y])
				_finish(1)
				return
		var central_width := party_rect.position.x - self_rect.end.x
		var central_height := command_rect.position.y - hotbar_rect.end.y
		if central_width < 320.0 or central_height < 180.0:
			_fail("layout should preserve a useful central field view at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
	window.size = original_size
	main.set_physics_process(true)

	main.call("_reset_training")
	if not hud.combat_log_messages().is_empty() or int(hud.call("world_combat_number_pool_stats").get("active", -1)) != 0 or not (main.get("telegraph_nodes") as Dictionary).is_empty():
		_fail("training reset should clear gameplay feedback history and transient visuals")
		_finish(1)
		return
	print("HUD_VERIFY_LAYOUT_OK viewports=1024x640,1280x720,1920x1080 central_field=true")
	print("HUD_VERIFY_OK scene=main hud=party,target,commands,hotbar privacy=true targeting=true responsive=true")
	_finish(0)


func _entity_by_id(view: Dictionary, entity_id: int) -> Dictionary:
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			return entity
	return {}


func _capture_selected_rank(_skill_id: String, rank: int) -> void:
	selected_rank_signal_payload = rank


func _message_history_contains(hud: CanvasLayer, fragment: String) -> bool:
	for record in hud.call("messages"):
		if record is Dictionary and str(record.get("message", "")).contains(fragment):
			return true
	return false


func _contains_digits(text: String) -> bool:
	return RegEx.create_from_string("[0-9]").search(text) != null


func _key_event(keycode: Key) -> InputEventKey:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = keycode
	return event


func _inside_viewport(rect: Rect2, width: float, height: float) -> bool:
	return rect.position.x >= -1.0 and rect.position.y >= -1.0 and rect.end.x <= width + 1.0 and rect.end.y <= height + 1.0


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _percentile_usec(samples: Array[int], percentile: float) -> int:
	if samples.is_empty():
		return 0
	var ordered := samples.duplicate()
	ordered.sort()
	var index := clampi(int(ceil(float(ordered.size()) * percentile)) - 1, 0, ordered.size() - 1)
	return ordered[index]


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)


func _fail(message: String) -> void:
	push_error("HUD_VERIFY_FAILED: " + message)
