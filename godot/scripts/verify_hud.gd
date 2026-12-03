extends SceneTree

var verification_finished := false

const MAX_VERIFICATION_FRAMES := 1800
const REQUIRED_HUD_PATHS := [
	"HUD/Layout/PartyPanel/Content/PartyRows",
	"HUD/Layout/TargetPanel/Content/IdentityRow/TargetName",
	"HUD/Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar",
	"HUD/Layout/CommandPanel/Content/CombatState",
	"HUD/Layout/HotbarPanel/Content/SkillSlots",
	"HUD/Layout/PracticePanel",
	"HUD/Layout/ReportPanel",
]
const EXPECTED_SKILLS := [
	"basic_heal", "quick_heal", "greater_heal", "magic_bolt",
	"regen", "barrier", "blessing", "protection", "poison", "cleanse",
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
	var packed_scene := load("res://scenes/main.tscn") as PackedScene
	if packed_scene == null:
		_fail("main.tscn could not be loaded")
		_finish(1)
		return
	var main := packed_scene.instantiate()
	root.add_child(main)
	await _wait_physics_frames(5)

	var missing: Array[String] = []
	for node_path in REQUIRED_HUD_PATHS:
		if main.get_node_or_null(node_path) == null:
			missing.append(node_path)
	if not missing.is_empty():
		_fail("game HUD is missing required regions: %s" % ", ".join(missing))
		_finish(1)
		return
	var hud := main.get_node("HUD") as CanvasLayer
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
	if party_rows.get_child_count() != 4:
		_fail("party list should render one row for each current ally")
		_finish(1)
		return
	var skill_slots := hud.get_node("Layout/HotbarPanel/Content/SkillSlots") as HBoxContainer
	var auxiliary_slots := hud.get_node("Layout/HotbarPanel/Content/AuxiliarySlots") as HBoxContainer
	if skill_slots.get_child_count() != EXPECTED_SKILLS.size() or auxiliary_slots.get_child_count() != EXPECTED_AUXILIARY_SKILLS.size():
		_fail("hotbar should instantiate all 10 numbered and 4 auxiliary content slots")
		_finish(1)
		return
	for index in range(EXPECTED_SKILLS.size()):
		var slot := skill_slots.get_child(index) as Button
		var presentation: Dictionary = slot.get("presentation")
		if str(slot.get("skill_id")) != EXPECTED_SKILLS[index] or str(presentation.get("display_name", "")).is_empty() or str(presentation.get("description", "")).is_empty() or not slot.tooltip_text.contains(str(presentation.get("description", ""))) or slot.disabled:
			_fail("numbered slot %d should match its content definition and remain requestable" % (index + 1))
			_finish(1)
			return
	for index in range(EXPECTED_AUXILIARY_SKILLS.size()):
		var slot := auxiliary_slots.get_child(index) as Button
		var presentation: Dictionary = slot.get("presentation")
		if str(slot.get("skill_id")) != EXPECTED_AUXILIARY_SKILLS[index] or str(presentation.get("display_name", "")).is_empty() or str(presentation.get("description", "")).is_empty() or not slot.tooltip_text.contains(str(presentation.get("description", ""))) or slot.disabled:
			_fail("auxiliary slot %s should match its content definition and remain requestable" % ["U", "M", "T", "R"][index])
			_finish(1)
			return
	if hud.call("is_practice_open"):
		_fail("practice and developer controls should be collapsed on normal start")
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
	if player_row == null or tank_row == null:
		_fail("party rows should be indexed by EntityId")
		_finish(1)
		return
	var player_mana_row := player_row.get_node("Content/ManaRow") as Control
	var player_health_text := str(player_row.get_node("Content/HealthRow/HealthText").text)
	if not player_mana_row.visible or not _contains_digits(player_health_text):
		_fail("self row should show exact HP and MP")
		_finish(1)
		return
	var target_health_bar := hud.get_node("Layout/TargetPanel/Content/TargetHealthRow/TargetHealthBar") as ProgressBar
	var target_health_text := hud.get_node("Layout/TargetPanel/Content/TargetHealthRow/TargetHealthText") as Label
	var tank_health_bar := tank_row.get_node("Content/HealthRow/HealthBar") as ProgressBar
	var tank_health_text := tank_row.get_node("Content/HealthRow/HealthText") as Label
	var tank_mana_row := tank_row.get_node("Content/ManaRow") as Control
	if tank_health_bar.visible or target_health_bar.visible or _contains_digits(tank_health_text.text):
		_fail("untrained health view must stay qualitative in the party row and target panel")
		_finish(1)
		return
	if tank_mana_row.visible:
		_fail("another actor's MP must not appear as a bar or zero value")
		_finish(1)
		return
	if str(tank_row.get_node("Content/IdentityRow/Status").text) not in ["状態あり", "状態なし"]:
		_fail("party status display should expose presence only")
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
	if tank_health_text.text != "生命感知" or target_health_text.text != "生命感知" or _contains_digits(tank_health_text.text) or _contains_digits(target_health_text.text):
		_fail("Life Sense should show a bar without a numeric percentage label")
		_finish(1)
		return
	if tank_mana_row.visible:
		_fail("Life Sense must not reveal another actor's MP")
		_finish(1)
		return
	core.call("advance_sense_stage")
	main.call("_refresh_hud")
	view = core.call("perception_view")
	tank_view = _entity_by_id(view, tank_id)
	if tank_view.get("health_mode") != "exact" or not _contains_digits(tank_health_text.text) or not _contains_digits(target_health_text.text):
		_fail("Precise Sense should project exact HP only after its tier is unlocked")
		_finish(1)
		return
	if tank_mana_row.visible:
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
	if tank_health_bar.visible or target_health_bar.visible or tank_health_bar.value != 0.0 or target_health_bar.value != 0.0:
		_fail("hidden qualitative bars should also clear stale exact HP values")
		_finish(1)
		return
	main.call("_refresh_hud")
	print("HUD_VERIFY_PRIVACY_OK tiers=qualitative,percentage,exact other_mp=hidden status=presence-only")

	var slot_buttons: Array[Button] = []
	for slot in skill_slots.get_children() + auxiliary_slots.get_children():
		slot_buttons.append(slot as Button)
	for slot in slot_buttons:
		var skill: Dictionary = slot.get("presentation")
		var skill_id := str(skill.get("id", ""))
		var target_rule := str(skill.get("target_rule", ""))
		main.call("_reset_training")
		var target_id := player_id
		match target_rule:
			"self_only":
				target_id = player_id
			"friendly":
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
		if skill_id == "greater_heal":
			main.call("_refresh_hud")
			var cast_status := hud.get_node("Layout/HotbarPanel/Content/CastRow/CastStatus") as Label
			var cast_progress := hud.get_node("Layout/HotbarPanel/Content/CastRow/CastProgress") as ProgressBar
			if not cast_status.text.contains("大回復") or not cast_status.text.contains("Tank") or not cast_progress.visible:
				_fail("self cast projection should show skill, target, and a progress bar")
				_finish(1)
				return
			for _tick in range(10):
				if int(main.call("_advance_core_combat_tick")) < 0:
					_fail("player cast progress should use the main scene combat tick")
					_finish(1)
					return
				main.call("_refresh_hud")
			if cast_progress.value <= 0.0 or not bool(slot.get_node("CooldownFill").visible):
				_fail("cast progress and per-skill cooldown overlay should update from CombatStatus")
				_finish(1)
				return
			var escape_event := InputEventKey.new()
			escape_event.pressed = true
			escape_event.keycode = KEY_ESCAPE
			main.call("_unhandled_input", escape_event)
			if int(main.call("_advance_core_combat_tick")) < 0:
				_fail("Esc cancellation should flow through the core")
				_finish(1)
				return
			main.call("_refresh_hud")
			var cancelled_event: Dictionary = {}
			for event in core.call("combat_events"):
				if event is Dictionary and int(event.get("actor", -1)) == player_id and event.get("kind") == "cast_cancelled":
					cancelled_event = event
			if cancelled_event.is_empty() or cancelled_event.has("completes_at_tick") or cast_progress.visible:
				_fail("player cancellation should update the cast bar without exposing exact completion ticks")
				_finish(1)
				return
		main.call("_refresh_hud")
	var basic_slot := skill_slots.get_child(0) as Button
	basic_slot.call("apply_status", {"cooldowns": {"basic_heal": 5}, "gcd_remaining_ticks": 4, "recovery_remaining_ticks": 2}, 0)
	if basic_slot.disabled or not str(basic_slot.get_node("Content/BottomRow/HintLabel").text).contains("MP不足") or not bool(basic_slot.get_node("CooldownFill").visible):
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
		q_alias_found = q_alias_found or (event is Dictionary and int(event.get("actor", -1)) == player_id and event.get("skill_id") == "basic_heal" and int(event.get("target", -1)) == tank_id)
	if not q_alias_found:
		_fail("Q should remain an alias for slot 1 basic heal")
		_finish(1)
		return
	print("HUD_VERIFY_HOTBAR_OK skills=14 buttons=14 self_target=true cast_cd=true q_alias=true request_gate=false")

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
	var practice_toggle := hud.get_node("Layout/CommandPanel/Content/UtilityRow/PracticeToggle") as Button
	practice_toggle.pressed.emit()
	if not hud.call("is_practice_open"):
		_fail("practice controls should open only on an explicit toggle")
		_finish(1)
		return
	var sense_button := hud.get_node("Layout/PracticePanel/Content/SenseButton") as Button
	sense_button.pressed.emit()
	if sense_button.focus_mode != Control.FOCUS_NONE or get_root().gui_get_focus_owner() != null:
		_fail("HUD buttons should not retain keyboard focus")
		_finish(1)
		return
	practice_toggle.pressed.emit()

	for _hit in range(12):
		if not core.call("queue_practice_damage") or int(main.call("_advance_core_combat_tick")) < 0:
			_fail("training damage should reach the core for KO selection coverage")
			_finish(1)
			return
	main.call("_refresh_hud")
	view = core.call("perception_view")
	var knocked_out_tank := _entity_by_id(view, tank_id)
	if knocked_out_tank.get("alive", true):
		_fail("KO selection fixture should knock out Tank")
		_finish(1)
		return
	tank_row.pressed.emit()
	if int(main.get("selected_entity_id")) != tank_id or not str(tank_row.get_node("Content/IdentityRow/LifeState").text).contains("KO"):
		_fail("a KO party member should remain selectable and visibly marked")
		_finish(1)
		return
	print("HUD_VERIFY_SELECTION_OK entity_id=true invalid_fallback=true hotkeys=true world_pick=true terrain_occlusion=true empty_click=preserved ko_select=true ui_filters=ignore+consume")

	var window := get_root() as Window
	var original_size := window.size
	for requested_size in [Vector2i(1024, 640), Vector2i(1280, 720), Vector2i(1920, 1080)]:
		window.size = requested_size
		await process_frame
		var width := float(window.size.x)
		var height := float(window.size.y)
		var party_rect := (hud.get_node("Layout/PartyPanel") as Control).get_global_rect()
		var command_rect := (hud.get_node("Layout/CommandPanel") as Control).get_global_rect()
		var target_rect := (hud.get_node("Layout/TargetPanel") as Control).get_global_rect()
		var hotbar_rect := (hud.get_node("Layout/HotbarPanel") as Control).get_global_rect()
		if not _inside_viewport(party_rect, width, height) or not _inside_viewport(command_rect, width, height) or not _inside_viewport(target_rect, width, height) or not _inside_viewport(hotbar_rect, width, height):
			_fail("HUD panels should stay inside %dx%d viewport bounds" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		if party_rect.intersects(hotbar_rect):
			_fail("party list and hotbar should not overlap at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
		for slot in slot_buttons:
			if not hotbar_rect.encloses(slot.get_global_rect()):
				_fail("hotbar slot %s should stay inside its panel at %dx%d" % [slot.get("slot_key"), requested_size.x, requested_size.y])
				_finish(1)
				return
		var central_width := command_rect.position.x - party_rect.end.x
		var central_height := hotbar_rect.position.y - target_rect.end.y
		if central_width < 320.0 or central_height < 180.0:
			_fail("layout should preserve a useful central field view at %dx%d" % [requested_size.x, requested_size.y])
			_finish(1)
			return
	window.size = original_size

	main.call("_reset_training")
	print("HUD_VERIFY_LAYOUT_OK viewports=1024x640,1280x720,1920x1080 central_field=true")
	print("HUD_VERIFY_OK scene=main hud=party,target,commands,hotbar privacy=true targeting=true responsive=true")
	_finish(0)


func _entity_by_id(view: Dictionary, entity_id: int) -> Dictionary:
	for entity in view.get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			return entity
	return {}


func _contains_digits(text: String) -> bool:
	return RegEx.create_from_string("[0-9]").search(text) != null


func _inside_viewport(rect: Rect2, width: float, height: float) -> bool:
	return rect.position.x >= -1.0 and rect.position.y >= -1.0 and rect.end.x <= width + 1.0 and rect.end.y <= height + 1.0


func _wait_physics_frames(count: int) -> void:
	for _frame in range(count):
		await physics_frame


func _finish(exit_code: int) -> void:
	verification_finished = true
	quit(exit_code)


func _fail(message: String) -> void:
	push_error("HUD_VERIFY_FAILED: " + message)
