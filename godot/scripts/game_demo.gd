extends Node3D

const EXTENSION_RESOURCE := "res://healer_duty.gdextension"
const FieldBuilder = preload("res://scripts/field_builder.gd")
const GameSettings = preload("res://scripts/game_settings.gd")
const ActorVisualAdapter = preload("res://scripts/actor_visual_adapter.gd")
const CombatPresentation = preload("res://scripts/combat_presentation.gd")
const PARTY_ROLES := ["player", "tank", "melee_dps", "magic_dps"]
const DEMO_ROLES := ["player", "tank", "melee_dps", "magic_dps", "training_enemy"]
const FIELD_REGION_ID := "forest"
const SAVE_SLOT_URI := "user://HealerDuty/save.json"
const GRAVITY := 24.0
const CAMERA_ZOOM_STEP := 2.0
const CAMERA_ZOOM_MIN := 12.0
const CAMERA_ZOOM_MAX := 36.0
const COMBAT_FRAMES_PER_TICK := 3
const NAV_CLOSEST_POINT_CACHE_CAPACITY := 8192
const FOLLOW_STOP_DISTANCE := 0.9
const FOLLOW_TARGET_UPDATE_DISTANCE := 0.4
const FOLLOW_TARGET_UPDATE_INTERVAL_FRAMES := 5
const COMBAT_TARGET_UPDATE_DISTANCE := 0.8
const COMBAT_TARGET_UPDATE_INTERVAL_FRAMES := 12
const PARTY_SEPARATION_DISTANCE := 1.4
const PARTY_SEPARATION_WEIGHT := 3.0
const DEMO_SPAWN_POSITIONS := {
	"player": Vector3(-7.0, 0.0, 3.0),
	"tank": Vector3(-9.0, 0.0, 3.0),
	"melee_dps": Vector3(-8.0, 0.0, 5.0),
	"magic_dps": Vector3(-6.0, 0.0, 5.0),
	"training_enemy": Vector3(-7.0, 0.0, 11.0),
}

@onready var hud: CanvasLayer = $HUD

var combat_presentation: Node
var core: Object
var player: CharacterBody3D
var camera: Camera3D
var navigation_region: NavigationRegion3D
var party_nodes: Dictionary = {}
var actor_nodes_by_id: Dictionary = {}
var actor_roles_by_id: Dictionary = {}
var entity_ids_by_role: Dictionary = {}
var knocked_out_roles: Dictionary = {}
var selected_entity_id := -1
var combat_frame_accumulator := 0
var last_follow_targets: Dictionary = {}
var last_follow_target_frames: Dictionary = {}
var last_movement_signatures: Dictionary = {}
var force_next_target_update: Dictionary = {}
var _movement_cadence_combat_active := false
var target_update_counts := {"tank": 0, "melee_dps": 0, "magic_dps": 0, "training_enemy": 0}
var follower_status := {"tank": "waiting", "melee_dps": "waiting", "magic_dps": "waiting"}
var telegraph_nodes: Dictionary = {}
var telegraph_specifications: Dictionary = {}
var ground_unit_nodes: Dictionary = {}
var ground_range_preview: MeshInstance3D
var ground_footprint_preview: MeshInstance3D
var pending_ground_skill_id := ""
var pending_ground_skill_rank := 0
var active_warp_cast_ground_position := Vector3.ZERO
var active_warp_cast_ground_position_valid := false
var last_perception_tiers: Dictionary = {}
var selection_ring_nodes: Dictionary = {}
var field_mode := false
var training_fixture_mode := false
var performance_diagnostics_enabled := false
var last_performance_metrics: Dictionary = {}
var performance_physics_samples: Array[int] = []
var _save_slot_path := ""
var _load_sync_pending := false
var _load_sync_error := ""
var _load_failure_injection := ""
var _pending_loaded_stage_root: Node3D
var _pending_loaded_bodies: Array[CharacterBody3D] = []
var _nav_closest_point_cache: Dictionary = {}
var _nav_closest_point_cache_map := RID()
var _nav_closest_point_cache_iteration_id := 0
var _settings_store: Object
var _active_settings: Dictionary = {}
var _camera_follow_rate := 10.0
var _zoom_sensitivity := 2.0
var _player_routine_auto_enabled := false
var _player_routine_movement_enabled := false
var _player_routine_manual_suppression_ticks := 0
var _player_manual_movement_active := false
var _player_routine_movement_target_id := -1
var _player_routine_last_navigation_target_id := -1
var _player_routine_ui_signature: Dictionary = {}
var _player_growth_ui_signature: Dictionary = {}
var teleport_menu: PopupMenu
var pending_teleport_rank := 0
var warp_rank_menu: PopupMenu
var warp_destination_menu: PopupMenu
var pending_warp_rank := 0
var pending_warp_destination := ""


func _ready() -> void:
	set_process(false)
	set_physics_process(false)
	set_process_unhandled_input(false)
	_save_slot_path = ProjectSettings.globalize_path(SAVE_SLOT_URI)
	_settings_store = GameSettings.new()
	_active_settings = _settings_store.load_settings()
	combat_presentation = CombatPresentation.new()
	combat_presentation.name = "CombatPresentation"
	add_child(combat_presentation)
	combat_presentation.set_audio_settings(int(_active_settings.get("sfx_volume", 50)), bool(_active_settings.get("sfx_muted", false)))
	hud.set_settings(_active_settings)
	_apply_game_settings(_active_settings)
	navigation_region = FieldBuilder.build(self)
	_create_demo_entities()
	_create_selection_rings()
	camera = FieldBuilder.create_camera(self, player.global_position)
	_connect_hud()
	_create_teleport_menu()
	_create_warp_menus()
	_disable_hud_focus($HUD)
	if _load_core():
		_configure_monster_routines(core)
		if not _set_fresh_campaign_id(core):
			hud.set_feedback("新規campaign IDを設定できませんでした。")
			return
		if not core.call("initialize_field"):
			hud.set_feedback("森林フィールド初期化に失敗しました: %s" % core.call("last_error"))
			return
		_apply_player_routine_slot(core)
		_apply_player_growth_slot(core)
		field_mode = true
		hud.set_practice_fixture_mode(bool(core.call("is_practice_fixture_mode")))
		if not _sync_core_roster():
			return
		if not hud.configure_skills(core.call("skill_presentations")):
			hud.set_feedback("スキル表示を読み込めませんでした。")
		selected_entity_id = int(entity_ids_by_role.get("tank", -1))
		_refresh_field_spawn_candidates()
		_refresh_hud()
		_refresh_telegraphs()
		_update_save_controls()
	else:
		hud.set_feedback("Rust GDExtensionを読み込めません。先に build-godot.ps1 を実行してください。")


func _connect_hud() -> void:
	hud.entity_selected.connect(_select_entity)
	hud.skill_requested.connect(_submit_skill)
	hud.warp_memo_requested.connect(_register_warp_memo)
	hud.skill_rank_use_requested.connect(_submit_skill)
	hud.skill_rank_selection_requested.connect(_select_skill_rank)
	hud.sense_requested.connect(_advance_sense)
	hud.perception_axis_set.connect(_set_perception_axis)
	hud.perception_axis_advance.connect(_advance_perception_axis)
	hud.perception_axis_reset.connect(_reset_perception_axis)
	hud.practice_damage_requested.connect(_damage_ally)
	hud.practice_poison_requested.connect(_poison_ally)
	hud.training_reset_requested.connect(_reset_training)
	hud.combat_start_requested.connect(_start_combat_session)
	hud.combat_retreat_requested.connect(_retreat_combat_session)
	hud.boss_rechallenge_requested.connect(_rechallenge_boss)
	hud.progression_allocate_requested.connect(_allocate_progression_stat)
	hud.job_change_requested.connect(_change_player_job_to_priest)
	hud.skill_node_learn_requested.connect(_learn_skill_node)
	hud.item_use_requested.connect(_use_item)
	hud.shop_buy_requested.connect(_buy_shop_item)
	hud.stack_sell_requested.connect(_sell_stack_item)
	hud.equipment_sell_requested.connect(_sell_equipment_instance)
	hud.equipment_equip_requested.connect(_equip_item)
	hud.equipment_unequip_requested.connect(_unequip_item)
	hud.party_order_requested.connect(_apply_party_order)
	hud.camp_rescue_requested.connect(_return_party_to_camp)
	hud.hunting_mode_requested.connect(_apply_hunting_mode)
	hud.autonomous_hunting_toggle_requested.connect(_toggle_autonomous_hunting)
	hud.save_requested.connect(_save_game)
	hud.load_requested.connect(_load_game)
	hud.backup_restore_requested.connect(_restore_backup)
	hud.new_game_requested.connect(_start_new_game)
	hud.pause_requested.connect(_pause_game)
	hud.resume_requested.connect(_resume_game)
	hud.pause_action_requested.connect(_handle_pause_action)
	hud.settings_changed.connect(_save_and_apply_settings)
	hud.routine_control_requested.connect(_on_player_routine_control_requested)
	hud.growth_control_requested.connect(_on_player_growth_control_requested)
	hud.routine_management_refresh_requested.connect(_refresh_routine_manager_status)
	hud.routine_reload_requested.connect(_reload_routines_from_pause)


func _update_save_controls() -> void:
	if core == null or not is_instance_valid(hud):
		return
	var reason := str(core.call("save_blocking_reason"))
	if _load_sync_pending:
		reason = _load_sync_error if not _load_sync_error.is_empty() else "空間同期完了後に保存・読込操作を利用できます。"
	var allowed := reason.is_empty() and not _load_sync_pending
	var recovery_available := _load_sync_pending and not _load_sync_error.is_empty()
	hud.set_save_slot_state(
		_save_slot_path,
		bool(core.call("save_file_exists", _save_slot_path)),
		bool(core.call("save_backup_exists", _save_slot_path)),
		allowed,
		recovery_available,
		reason,
		_load_sync_pending,
		_load_sync_error
	)


func _pause_game() -> void:
	combat_frame_accumulator = 0.0
	if is_instance_valid(combat_presentation):
		combat_presentation.set_gameplay_paused(true)
	if get_tree().paused:
		hud.close_open_dock()
		_update_player_growth_routine_ui()
		hud.open_pause_menu()
		return
	get_tree().paused = true
	hud.set_gameplay_paused(true)
	_update_player_growth_routine_ui()
	hud.open_pause_menu()


func _resume_game() -> void:
	if _load_sync_pending:
		hud.set_feedback("空間同期が完了するまでゲームを再開できません。")
		_update_save_controls()
		return
	combat_frame_accumulator = 0.0
	hud.close_pause_menu()
	hud.set_gameplay_paused(false)
	get_tree().paused = false
	if is_instance_valid(combat_presentation):
		combat_presentation.set_gameplay_paused(false)


func _handle_pause_action(action: String) -> void:
	if action == "quit_confirmed":
		get_tree().quit()


func _save_and_apply_settings(settings: Dictionary) -> void:
	if not bool(_settings_store.save_settings(GameSettings.SETTINGS_PATH, settings)):
		hud.set_settings_feedback("設定を保存できません。入力値を確認し、既存設定を維持しました。")
		hud.set_settings(_active_settings)
		return
	_active_settings = settings.duplicate(true)
	_apply_game_settings(_active_settings)
	hud.set_settings(_active_settings)
	if core != null and is_instance_valid(core):
		_apply_player_routine_slot(core)
		_apply_player_growth_slot(core)
	hud.set_settings_feedback("設定を保存しました。")


func _apply_game_settings(settings: Dictionary) -> void:
	_camera_follow_rate = float(settings.get("camera_follow_rate", 10.0))
	_zoom_sensitivity = float(settings.get("zoom_sensitivity", 2.0))
	Engine.max_fps = int(settings.get("fps_limit", 60))
	if is_instance_valid(combat_presentation):
		combat_presentation.set_audio_settings(int(settings.get("sfx_volume", 50)), bool(settings.get("sfx_muted", false)))
	if DisplayServer.get_name() != "headless":
		DisplayServer.window_set_mode(
			DisplayServer.WINDOW_MODE_FULLSCREEN if bool(settings.get("fullscreen", false)) else DisplayServer.WINDOW_MODE_WINDOWED
		)


func _save_game() -> void:
	if core == null:
		return
	if not _commit_demo_positions():
		return
	if bool(core.call("save_to_path", _save_slot_path, FIELD_REGION_ID)):
		hud.set_feedback("通常fieldを保存しました。現在のtick %d" % int(core.call("current_tick")))
	else:
		hud.set_feedback(_core_feedback("セーブに失敗しました。"))
	_update_save_controls()


func _load_game() -> void:
	_load_from_slot(false)


func _restore_backup() -> void:
	_load_from_slot(true)


func _load_from_slot(restore_backup: bool) -> void:
	if core == null:
		return
	if not bool(core.call("save_allowed")):
		hud.set_feedback("読込できません: " + str(core.call("save_blocking_reason")))
		_update_save_controls()
		return
	var candidate_core: Object = ClassDB.instantiate(&"HealerCore")
	if candidate_core == null:
		hud.set_feedback("ロード候補を初期化できませんでした。現在のfieldを維持しています。")
		_update_save_controls()
		return
	_configure_monster_routines(candidate_core)
	if not bool(candidate_core.call("initialize_field")):
		hud.set_feedback("ロード候補を初期化できませんでした。現在のfieldを維持しています。")
		_update_save_controls()
		return
	var candidate_path := _save_slot_path + ".bak" if restore_backup else _save_slot_path
	if not bool(candidate_core.call("load_from_path", candidate_path, FIELD_REGION_ID, false)):
		hud.set_feedback("セーブを検証できませんでした。現在のfieldを維持しています。%s" % str(candidate_core.call("last_error")))
		_update_save_controls()
		return
	_apply_player_routine_slot(candidate_core)
	_apply_player_growth_slot(candidate_core)
	var staged_scene: Dictionary = _stage_loaded_field_scene(candidate_core)
	if not bool(staged_scene.get("ok", false)):
		hud.set_feedback("field再構築の事前確認に失敗しました。現在のfieldとsaveを維持しています。%s" % str(staged_scene.get("error", "")))
		_update_save_controls()
		return
	if restore_backup and _load_failure_injection == "remove_backup_after_stage":
		_load_failure_injection = ""
		DirAccess.remove_absolute(_save_slot_path + ".bak")
	if restore_backup and not bool(candidate_core.call("restore_loaded_backup_snapshot_to_path", _save_slot_path, FIELD_REGION_ID)):
		_discard_staged_field_scene(staged_scene)
		hud.set_feedback("backupをprimaryへ復元できませんでした。現在のfieldを維持しています。%s" % str(candidate_core.call("last_error")))
		_update_save_controls()
		return
	_commit_loaded_field_scene(candidate_core, staged_scene, "player")
	hud.set_feedback("tick %d からfieldを復元しています。空間同期が終わるまで時間を止めています。" % int(core.call("current_tick")))
	_update_save_controls()


func _stage_loaded_field_scene(candidate_core: Object) -> Dictionary:
	var roster: Array = candidate_core.call("party_entities")
	var positions: PackedVector3Array = candidate_core.call("party_positions")
	var projections: Array = candidate_core.call("field_actor_projections")
	var presentations: Array = candidate_core.call("skill_presentations")
	if roster.size() != PARTY_ROLES.size() or positions.size() != PARTY_ROLES.size():
		return {"ok": false, "error": "MVPの4 roleと位置が揃っていません。"}
	if not bool(hud.call("skill_presentations_are_valid", presentations)):
		return {"ok": false, "error": "skill presentationが現在のHUDと互換ではありません。"}
	var positions_by_role: Dictionary = {}
	var ids_by_role: Dictionary = {}
	var actor_nodes: Dictionary = {}
	var actor_roles: Dictionary = {}
	var rings_by_id: Dictionary = {}
	var seen_ids: Dictionary = {}
	var seen_character_ids: Dictionary = {}
	for index in PARTY_ROLES.size():
		var member: Variant = roster[index]
		var position: Vector3 = positions[index]
		if not member is Dictionary or not position.is_finite():
			return {"ok": false, "error": "partyのrole/位置が不正です。"}
		var role := str(member.get("role", ""))
		var actor_id := int(member.get("id", -1))
		var character_id := int(member.get("character_id", -1))
		if role not in PARTY_ROLES or ids_by_role.has(role) or actor_id < 0 or character_id <= 0 or seen_ids.has(actor_id) or seen_character_ids.has(character_id):
			return {"ok": false, "error": "MVP partyのEntityId/CharacterId/roleが一意ではありません。"}
		positions_by_role[role] = position
		ids_by_role[role] = actor_id
		seen_ids[actor_id] = true
		seen_character_ids[character_id] = true
	for role in PARTY_ROLES:
		if not ids_by_role.has(role):
			return {"ok": false, "error": "必須roleがありません: %s" % role}
	var projection_by_id: Dictionary = {}
	for projection in projections:
		if not projection is Dictionary:
			return {"ok": false, "error": "field actor projectionが辞書ではありません。"}
		var actor_id := int(projection.get("id", -1))
		var position_value: Variant = projection.get("position", null)
		var kind := str(projection.get("kind", ""))
		if actor_id < 0 or projection_by_id.has(actor_id) or not position_value is Vector3 or not position_value.is_finite():
			return {"ok": false, "error": "world actorの登録・ID・位置が整合しません。"}
		if kind in ["player", "party_member"]:
			var role := str(projection.get("role", ""))
			if str(projection.get("faction", "")) != "ally" or not ids_by_role.has(role) or int(ids_by_role[role]) != actor_id:
				return {"ok": false, "error": "world actorとMVP party roleが対応しません。"}
		elif kind != "monster" or str(projection.get("faction", "")) != "enemy":
			return {"ok": false, "error": "field actor kind/factionを現在のGodot sceneで復元できません。"}
		projection_by_id[actor_id] = projection
	for role in PARTY_ROLES:
		var actor_id := int(ids_by_role[role])
		if not projection_by_id.has(actor_id):
			return {"ok": false, "error": "party actorのfield登録がありません: %s" % role}
	if projection_by_id.size() < PARTY_ROLES.size():
		return {"ok": false, "error": "field actor登録数がMVP party未満です。"}
	var staging_root := Node3D.new()
	staging_root.name = "LoadedFieldStage"
	staging_root.visible = false
	add_child(staging_root)
	for role in PARTY_ROLES:
		var body := FieldBuilder.create_party_member(staging_root, role, positions_by_role[role])
		if body == null:
			staging_root.queue_free()
			return {"ok": false, "error": "party bodyを準備できません: %s" % role}
		body.set_meta("entity_id", int(ids_by_role[role]))
		body.set_meta("role", role)
		body.set_meta("faction", "ally")
		_disable_actor_collisions(body, true)
		actor_nodes[int(ids_by_role[role])] = body
		actor_roles[int(ids_by_role[role])] = role
		rings_by_id[int(ids_by_role[role])] = _build_actor_selection_ring(body, int(ids_by_role[role]))
	for actor_id_value in projection_by_id.keys():
		var actor_id := int(actor_id_value)
		if ids_by_role.values().has(actor_id):
			continue
		var projection: Dictionary = projection_by_id[actor_id]
		var body := FieldBuilder.create_monster(
			staging_root,
			actor_id,
			str(projection.get("appearance_key", "")),
			str(projection.get("display_name", "敵")),
			projection.get("position", Vector3.ZERO),
			float(projection.get("movement_speed", 3.0))
		)
		if body == null:
			staging_root.queue_free()
			return {"ok": false, "error": "monster bodyを準備できません: %d" % actor_id}
		_disable_actor_collisions(body, true)
		actor_nodes[actor_id] = body
		actor_roles[actor_id] = "enemy"
		rings_by_id[actor_id] = _build_actor_selection_ring(body, actor_id)
	if _load_failure_injection == "scene_precommit":
		_load_failure_injection = ""
		staging_root.queue_free()
		return {"ok": false, "error": "検証用scene再構築故障注入"}
	var staged_bodies: Array[CharacterBody3D] = []
	for body_value in actor_nodes.values():
		staged_bodies.append(body_value as CharacterBody3D)
	return {
		"ok": true,
		"root": staging_root,
		"party_nodes": _party_nodes_from_stage(ids_by_role, actor_nodes),
		"actor_nodes": actor_nodes,
		"actor_roles": actor_roles,
		"entity_ids_by_role": ids_by_role,
		"selection_rings": rings_by_id,
		"bodies": staged_bodies,
	}


func _party_nodes_from_stage(ids_by_role: Dictionary, actor_nodes: Dictionary) -> Dictionary:
	var result: Dictionary = {}
	for role in PARTY_ROLES:
		result[role] = actor_nodes[int(ids_by_role[role])]
	return result


func _discard_staged_field_scene(staged_scene: Dictionary) -> void:
	var root_value: Variant = staged_scene.get("root", null)
	if root_value is Node3D and is_instance_valid(root_value):
		root_value.queue_free()


func _commit_loaded_field_scene(candidate_core: Object, staged_scene: Dictionary, selected_role: String) -> void:
	_stop_player_routine_runtime()
	_stop_player_growth_runtime()
	_clear_combat_presentations()
	_clear_telegraphs()
	_clear_floating_numbers()
	hud.clear_combat_log()
	hud.clear_messages()
	hud.clear_combat_feedback_preview()
	var old_bodies: Dictionary = {}
	for body_value in party_nodes.values() + actor_nodes_by_id.values():
		var body := body_value as CharacterBody3D
		if is_instance_valid(body):
			old_bodies[body.get_instance_id()] = body
	for body_value in old_bodies.values():
		var old_body := body_value as CharacterBody3D
		_disable_actor_collisions(old_body, false)
		old_body.queue_free()
	if is_instance_valid(_pending_loaded_stage_root):
		_pending_loaded_stage_root.queue_free()
	core = candidate_core
	if core.has_method("clear_player_routine_movement"):
		core.call("clear_player_routine_movement")
	party_nodes = staged_scene["party_nodes"]
	actor_nodes_by_id = staged_scene["actor_nodes"]
	actor_roles_by_id = staged_scene["actor_roles"]
	entity_ids_by_role = staged_scene["entity_ids_by_role"]
	selection_ring_nodes = staged_scene["selection_rings"]
	player = party_nodes["player"] as CharacterBody3D
	_pending_loaded_stage_root = staged_scene["root"] as Node3D
	_pending_loaded_bodies.clear()
	for body_value in staged_scene["bodies"]:
		_pending_loaded_bodies.append(body_value as CharacterBody3D)
	field_mode = true
	training_fixture_mode = false
	_movement_cadence_combat_active = false
	hud.set_practice_fixture_mode(false)
	selected_entity_id = int(entity_ids_by_role.get(selected_role, entity_ids_by_role.get("player", -1)))
	last_perception_tiers.clear()
	last_follow_targets.clear()
	last_follow_target_frames.clear()
	last_movement_signatures.clear()
	force_next_target_update.clear()
	target_update_counts.clear()
	follower_status.clear()
	combat_frame_accumulator = 0
	last_performance_metrics.clear()
	_clear_nav_closest_point_cache()
	_load_sync_pending = true
	_load_sync_error = ""
	_player_routine_ui_signature.clear()
	_refresh_hud()
	_refresh_telegraphs()


func _sync_camera_to_player() -> void:
	if player == null or camera == null:
		return
	var target := player.global_position + Vector3.UP * FieldBuilder.CAMERA_TARGET_HEIGHT
	camera.global_position = target + FieldBuilder.CAMERA_OFFSET
	camera.look_at(target, Vector3.UP)


func _disable_actor_collisions(body: CharacterBody3D, staged: bool) -> void:
	if body == null or not is_instance_valid(body):
		return
	if staged:
		body.set_meta("_staged_collision_layer", body.collision_layer)
		body.set_meta("_staged_collision_mask", body.collision_mask)
	for shape_node in body.find_children("*", "CollisionShape3D", true, false):
		(shape_node as CollisionShape3D).disabled = true
	body.collision_layer = 0
	body.collision_mask = 0
	body.velocity = Vector3.ZERO


func _enable_staged_actor_collisions(body: CharacterBody3D) -> void:
	if body == null or not is_instance_valid(body):
		return
	body.collision_layer = int(body.get_meta("_staged_collision_layer", 2))
	body.collision_mask = int(body.get_meta("_staged_collision_mask", 1))
	for shape_node in body.find_children("*", "CollisionShape3D", true, false):
		(shape_node as CollisionShape3D).disabled = false
	body.remove_meta("_staged_collision_layer")
	body.remove_meta("_staged_collision_mask")


func _load_sync_failed(reason: String) -> void:
	if _load_sync_error == reason:
		return
	_clear_combat_presentations()
	_load_sync_error = reason
	hud.set_feedback("fieldは空間同期に失敗したため停止中です。読込を再試行するか、新規開始で復旧できます。%s" % reason)
	_update_save_controls()
	_refresh_camp_recovery_state()


func _start_new_game() -> void:
	if core == null or not bool(core.call("save_allowed")):
		hud.set_feedback("新規開始できません: " + str(core.call("save_blocking_reason")))
		return
	var candidate_core: Object = ClassDB.instantiate(&"HealerCore")
	if candidate_core == null:
		hud.set_feedback("新規fieldを初期化できませんでした。現在のfieldとsave slotを維持しています。")
		return
	_configure_monster_routines(candidate_core)
	if not _set_fresh_campaign_id(candidate_core):
		hud.set_feedback("新規campaign IDを設定できませんでした。現在のfieldとsave slotを維持しています。")
		return
	if not bool(candidate_core.call("initialize_field")):
		hud.set_feedback("新規fieldを初期化できませんでした。現在のfieldとsave slotを維持しています。")
		return
	_apply_player_routine_slot(candidate_core)
	_apply_player_growth_slot(candidate_core)
	var staged_scene: Dictionary = _stage_loaded_field_scene(candidate_core)
	if not bool(staged_scene.get("ok", false)):
		hud.set_feedback("新規fieldの事前確認に失敗しました。現在のfieldとsave slotを維持しています。%s" % str(staged_scene.get("error", "")))
		return
	_commit_loaded_field_scene(candidate_core, staged_scene, "tank")
	hud.set_feedback("新しいfieldを開始しました。保存slotはそのまま保持しています。")
	_update_save_controls()


func _exit_tree() -> void:
	_clear_combat_presentations()
	_clear_telegraphs()
	_clear_floating_numbers()


func _disable_hud_focus(node: Node) -> void:
	if node is Control:
		node.focus_mode = Control.FOCUS_NONE
	for child in node.get_children():
		_disable_hud_focus(child)


func _process(delta: float) -> void:
	if not get_tree().paused and not _load_sync_pending and player != null and camera != null:
		var target := player.global_position + Vector3.UP * FieldBuilder.CAMERA_TARGET_HEIGHT
		var smoothing := 1.0 - exp(-_camera_follow_rate * delta)
		camera.global_position = camera.global_position.lerp(target + FieldBuilder.CAMERA_OFFSET, smoothing)
		camera.look_at(camera.global_position - FieldBuilder.CAMERA_OFFSET, Vector3.UP)
		_advance_actor_visuals(delta)
		if not pending_ground_skill_id.is_empty():
			_update_ground_target_preview(get_viewport().get_mouse_position())
		hud.advance_combat_feedback_preview(delta)
		hud.advance_world_combat_numbers(delta)
		if is_instance_valid(combat_presentation):
			combat_presentation.advance(delta, actor_nodes_by_id)
	if camera != null and is_instance_valid(camera) and is_instance_valid(hud):
		var overlay_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
		hud.update_world_overlay_positions(camera, actor_nodes_by_id)
		_record_performance_since("world_overlay_position", overlay_started_usec, int(hud.get_node("Layout/WorldOverlayLayer").call("entry_ids").size()))


func _physics_process(delta: float) -> void:
	var physics_callback_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	if camera != null and is_instance_valid(camera) and get_world_3d() != null and is_instance_valid(hud) and not _load_sync_pending:
		var overlay_occlusion_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
		hud.refresh_world_overlay_occlusion(camera, actor_nodes_by_id, get_world_3d().direct_space_state)
		var overlay_layer := hud.get_node("Layout/WorldOverlayLayer")
		_record_performance_since("world_overlay_occlusion", overlay_occlusion_started_usec, int(overlay_layer.call("occlusion_query_count")))
	if core == null or player == null:
		_record_physics_callback(physics_callback_started_usec)
		return
	if _load_sync_pending:
		if not _load_sync_error.is_empty():
			_record_physics_callback(physics_callback_started_usec)
			return
		var navigation_map: RID = navigation_region.get_navigation_map()
		if NavigationServer3D.map_get_iteration_id(navigation_map) == 0:
			_record_physics_callback(physics_callback_started_usec)
			return
		if _load_failure_injection == "sync_position":
			_load_failure_injection = ""
			_load_sync_failed("検証用position同期故障注入")
			_record_physics_callback(physics_callback_started_usec)
			return
		if not _commit_demo_positions():
			_load_sync_failed("position同期: " + str(core.call("last_error")))
			_record_physics_callback(physics_callback_started_usec)
			return
		if not _refresh_field_spawn_candidates(true):
			_load_sync_failed("Nav/LOS/spawn同期に失敗しました。")
			_record_physics_callback(physics_callback_started_usec)
			return
		for body in _pending_loaded_bodies:
			_enable_staged_actor_collisions(body)
		_pending_loaded_bodies.clear()
		if is_instance_valid(_pending_loaded_stage_root):
			_pending_loaded_stage_root.visible = true
		_pending_loaded_stage_root = null
		_sync_camera_to_player()
		_load_sync_pending = false
		_load_sync_error = ""
		combat_frame_accumulator = 0
		_update_save_controls()
		_record_physics_callback(physics_callback_started_usec)
		return
	if get_tree().paused:
		_record_physics_callback(physics_callback_started_usec)
		return
	_move_player(delta)
	_move_followers(delta)
	if not _commit_demo_positions():
		_record_physics_callback(physics_callback_started_usec)
		return
	combat_frame_accumulator += 1
	if combat_frame_accumulator < COMBAT_FRAMES_PER_TICK:
		_record_physics_callback(physics_callback_started_usec)
		return
	combat_frame_accumulator -= COMBAT_FRAMES_PER_TICK
	var tick_result: int = _advance_core_combat_tick()
	if tick_result < 0:
		hud.set_feedback("core combat tickに失敗しました: %s" % core.call("last_error"))
		_record_physics_callback(physics_callback_started_usec)
		return
	_sync_ground_units()
	var hud_projection_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	_refresh_hud()
	_record_performance_since("hud_projection", hud_projection_started_usec, 1)
	var telegraph_update_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	_refresh_telegraphs()
	_record_performance_since("telegraph_update", telegraph_update_started_usec, 1)
	_record_physics_callback(physics_callback_started_usec)


func _record_physics_callback(started_usec: int) -> void:
	if not performance_diagnostics_enabled:
		return
	var callback_usec := Time.get_ticks_usec() - started_usec
	last_performance_metrics["physics_callback_last_usec"] = callback_usec
	last_performance_metrics["physics_callback_count"] = int(last_performance_metrics.get("physics_callback_count", 0)) + 1
	performance_physics_samples.append(callback_usec)
	if performance_physics_samples.size() > 4096:
		performance_physics_samples.pop_front()


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_ESCAPE:
			if not pending_ground_skill_id.is_empty():
				_cancel_ground_targeting()
				get_viewport().set_input_as_handled()
				return
			if not hud.handle_escape():
				if get_tree().paused:
					_resume_game()
				else:
					_pause_game()
			get_viewport().set_input_as_handled()
			return
		if get_tree().paused:
			get_viewport().set_input_as_handled()
			return
		if event.keycode == KEY_X:
			_cancel_cast()
			get_viewport().set_input_as_handled()
			return
	if get_tree().paused:
		get_viewport().set_input_as_handled()
		return
	if hud.handle_scroll_wheel(event):
		get_viewport().set_input_as_handled()
	elif event.is_action_pressed("zoom_in"):
		_adjust_camera_zoom(-CAMERA_ZOOM_STEP)
		get_viewport().set_input_as_handled()
	elif event.is_action_pressed("zoom_out"):
		_adjust_camera_zoom(CAMERA_ZOOM_STEP)
		get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		if not pending_ground_skill_id.is_empty():
			_submit_ground_target(event.position)
			get_viewport().set_input_as_handled()
		elif _pick_entity_from_world(event.position):
			get_viewport().set_input_as_handled()
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_F:
				_advance_sense()
				get_viewport().set_input_as_handled()
			KEY_Q, KEY_1:
				_submit_skill("al_heal", 1)
				get_viewport().set_input_as_handled()
			KEY_2:
				_submit_skill("quick_heal")
				get_viewport().set_input_as_handled()
			KEY_3:
				_submit_skill("al_heal")
				get_viewport().set_input_as_handled()
			KEY_4:
				_submit_skill("magic_bolt")
				get_viewport().set_input_as_handled()
			KEY_5:
				_submit_skill("regen")
				get_viewport().set_input_as_handled()
			KEY_6:
				_submit_skill("barrier")
				get_viewport().set_input_as_handled()
			KEY_7:
				_submit_skill("custom_damage_blessing")
				get_viewport().set_input_as_handled()
			KEY_8:
				_submit_skill("protection")
				get_viewport().set_input_as_handled()
			KEY_9:
				_submit_skill("poison")
				get_viewport().set_input_as_handled()
			KEY_0:
				_submit_skill("cleanse")
				get_viewport().set_input_as_handled()
			KEY_U:
				_submit_skill("resurrection")
				get_viewport().set_input_as_handled()
			KEY_M:
				_submit_skill("meditation")
				get_viewport().set_input_as_handled()
			KEY_T:
				_submit_skill("taunt")
				get_viewport().set_input_as_handled()
			KEY_R:
				_submit_skill("fade")
				get_viewport().set_input_as_handled()
			KEY_F1:
				_choose_target("player")
				get_viewport().set_input_as_handled()
			KEY_F2:
				_choose_target("tank")
				get_viewport().set_input_as_handled()
			KEY_F3:
				_choose_target("melee_dps")
				get_viewport().set_input_as_handled()
			KEY_F4:
				_choose_target("magic_dps")
				get_viewport().set_input_as_handled()
			KEY_E, KEY_TAB:
				_cycle_enemy_target()
				get_viewport().set_input_as_handled()
			KEY_F5:
				_start_combat_session()
				get_viewport().set_input_as_handled()
			KEY_F6:
				_retreat_combat_session()
				get_viewport().set_input_as_handled()
			KEY_H:
				_toggle_autonomous_hunting()
				get_viewport().set_input_as_handled()
			KEY_J:
				_order_follow()
				get_viewport().set_input_as_handled()
			KEY_K:
				_order_wait()
				get_viewport().set_input_as_handled()
			KEY_G:
				_order_gather()
				get_viewport().set_input_as_handled()
			KEY_B:
				_order_rest()
				get_viewport().set_input_as_handled()
			KEY_C:
				_set_camp_mode()
				get_viewport().set_input_as_handled()
			KEY_P:
				_set_mobile_mode()
				get_viewport().set_input_as_handled()
func _movement_input_direction() -> Vector3:
	if camera == null or hud.is_help_open() or get_viewport().gui_get_focus_owner() != null:
		return Vector3.ZERO
	var input_vector := Input.get_vector("move_left", "move_right", "move_forward", "move_back")
	var forward := -camera.global_basis.z
	forward.y = 0.0
	var right := camera.global_basis.x
	right.y = 0.0
	if forward.length_squared() > 0.0:
		forward = forward.normalized()
	if right.length_squared() > 0.0:
		right = right.normalized()
	var direction := right * input_vector.x + forward * -input_vector.y
	if direction.length_squared() > 1.0:
		direction = direction.normalized()
	return direction


func _move_player(delta: float) -> void:
	_sync_actor_navigation_speed(int(player.get_meta("entity_id", entity_ids_by_role.get("player", -1))), player)
	var movement := Vector3.ZERO
	if not knocked_out_roles.get("player", false):
		movement = _movement_input_direction()
	_player_manual_movement_active = movement.length_squared() > 0.0001
	if _player_manual_movement_active:
		if _player_routine_auto_enabled and _player_routine_movement_enabled:
			_player_routine_manual_suppression_ticks = 10
			_clear_player_routine_movement()
		_move_follower_body(player, movement, delta)
		return
	if _move_player_with_routine(delta):
		return
	_move_follower_body(player, Vector3.ZERO, delta)


func _move_player_with_routine(delta: float) -> bool:
	if not _player_routine_auto_enabled or not _player_routine_movement_enabled or _player_routine_manual_suppression_ticks > 0:
		return false
	if knocked_out_roles.get("player", false):
		_move_follower_body(player, Vector3.ZERO, delta)
		return true
	var target_id := _player_routine_movement_target_id
	var target_body := actor_nodes_by_id.get(target_id) as CharacterBody3D
	if target_id < 0 or target_body == null or knocked_out_roles.get(target_id, false):
		if target_id >= 0:
			_clear_player_routine_movement()
		return false
	var toward_target := target_body.global_position - player.global_position
	toward_target.y = 0.0
	var distance := toward_target.length()
	if distance <= FOLLOW_STOP_DISTANCE:
		_move_follower_body(player, Vector3.ZERO, delta)
		return true
	var navigation_agent := player.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
	if navigation_agent == null:
		_player_routine_auto_enabled = false
		_player_routine_movement_enabled = false
		_clear_player_routine_movement()
		_update_player_routine_ui()
		return false
	var goal := target_body.global_position - toward_target.normalized() * FOLLOW_STOP_DISTANCE
	goal.y = player.global_position.y
	navigation_agent.target_desired_distance = 0.2
	var target_changed := target_id != _player_routine_last_navigation_target_id
	if _update_follow_target("player_routine", navigation_agent, goal, target_changed, _movement_cadence_combat_active):
		_player_routine_last_navigation_target_id = target_id
	var next_path_position := navigation_agent.get_next_path_position()
	var path_direction := next_path_position - player.global_position
	path_direction.y = 0.0
	if not navigation_agent.is_target_reachable() or navigation_agent.is_navigation_finished() or path_direction.length_squared() <= 0.0001:
		_move_follower_body(player, Vector3.ZERO, delta)
		return true
	_move_follower_body(player, path_direction.normalized(), delta)
	return true


func _clear_player_routine_movement() -> void:
	_player_routine_movement_target_id = -1
	_player_routine_last_navigation_target_id = -1
	last_follow_targets.erase("player_routine")
	last_follow_target_frames.erase("player_routine")
	force_next_target_update.erase("player_routine")
	if core != null and is_instance_valid(core) and core.has_method("clear_player_routine_movement"):
		core.call("clear_player_routine_movement")
	if is_instance_valid(player):
		var navigation_agent := player.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
		if navigation_agent != null:
			navigation_agent.target_position = player.global_position


func _move_followers(delta: float) -> void:
	var actions_by_id: Dictionary = {}
	for action in core.call("npc_actions"):
		if action is Dictionary:
			actions_by_id[int(action.get("actor_id", -1))] = action
	var actor_ids := actor_nodes_by_id.keys()
	actor_ids.sort()
	for actor_id_value in actor_ids:
		var actor_id := int(actor_id_value)
		var role := _role_for_entity_id(actor_id)
		if role == "player":
			continue
		var body := actor_nodes_by_id[actor_id] as CharacterBody3D
		_sync_actor_navigation_speed(actor_id, body)
		var action_key: Variant = actor_id if actor_id >= 0 else -1
		if knocked_out_roles.get(actor_id, false):
			last_movement_signatures.erase(actor_id)
			force_next_target_update[actor_id] = true
			follower_status[_actor_navigation_key(actor_id, role)] = "knocked_out"
			_move_follower_body(body, Vector3.ZERO, delta)
			continue
		if actions_by_id.has(action_key):
			_move_npc_action(actor_id, role, body, actions_by_id[action_key], delta)
			continue
		follower_status[_actor_navigation_key(actor_id, role)] = "idle" if role in ["enemy", "training_enemy"] else "no_core_action"
		_move_follower_body(body, Vector3.ZERO, delta)


func _sync_actor_navigation_speed(actor_id: int, body: CharacterBody3D) -> void:
	if core == null or not is_instance_valid(body) or not core.has_method("actor_movement_speed_milli_mps"):
		return
	var speed_milli := int(core.call("actor_movement_speed_milli_mps", actor_id))
	if speed_milli <= 0:
		return
	var agent := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
	if agent != null:
		var core_speed := float(speed_milli) / 1000.0
		if not is_equal_approx(agent.max_speed, core_speed):
			agent.max_speed = core_speed


func _move_npc_action(actor_id: int, role: String, body: CharacterBody3D, action: Dictionary, delta: float) -> void:
	var navigation_key := _actor_navigation_key(actor_id, role)
	if _movement_command_changed(actor_id, action):
		force_next_target_update[actor_id] = true
	var movement_kind: String = str(action.get("movement_kind", "stop"))
	if movement_kind == "stop":
		follower_status[navigation_key] = "stopped"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var destination_value: Variant = action.get("destination", null)
	if destination_value is Vector3:
		var destination: Vector3 = destination_value
		destination.y = body.global_position.y
		var to_destination := destination - body.global_position
		to_destination.y = 0.0
		if to_destination.length() <= 0.35:
			follower_status[navigation_key] = "arrived"
			_move_follower_body(body, Vector3.ZERO, delta)
			return
		var destination_agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
		destination_agent.target_desired_distance = 0.2
		if _update_follow_target(navigation_key, destination_agent, destination, force_next_target_update.has(actor_id), _movement_cadence_combat_active):
			force_next_target_update.erase(actor_id)
		var destination_next := destination_agent.get_next_path_position()
		var destination_direction := destination_next - body.global_position
		destination_direction.y = 0.0
		if not destination_agent.is_target_reachable() or destination_agent.is_navigation_finished() or destination_direction.length_squared() <= 0.0001:
			follower_status[navigation_key] = "unreachable"
			_move_follower_body(body, Vector3.ZERO, delta)
			return
		var destination_steering := destination_direction.normalized()
		if role not in ["enemy", "training_enemy"]:
			destination_steering += _party_separation(body, destination_steering) * PARTY_SEPARATION_WEIGHT
		follower_status[navigation_key] = movement_kind
		_move_follower_body(body, destination_steering.normalized(), delta)
		return
	var target_id := int(action.get("movement_target_id", -1))
	if target_id < 0:
		var target_role: String = str(action.get("movement_target_role", ""))
		target_id = int(entity_ids_by_role.get(target_role, -1))
	if target_id < 0 or not actor_nodes_by_id.has(target_id):
		follower_status[navigation_key] = "no_target"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var target_body := actor_nodes_by_id[target_id] as CharacterBody3D
	var target_position := target_body.global_position
	var preferred_range := float(action.get("preferred_range_m", 0.0))
	if movement_kind == "follow":
		preferred_range = maxf(preferred_range, FOLLOW_STOP_DISTANCE)
	var toward_target := target_position - body.global_position
	toward_target.y = 0.0
	var distance := toward_target.length()
	var is_combat_approach := movement_kind in ["approach", "reposition", "evade"]
	if is_combat_approach and distance <= preferred_range:
		follower_status[navigation_key] = "arrived"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	if not is_combat_approach and distance <= preferred_range + 0.3:
		follower_status[navigation_key] = "arrived"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var goal := target_position
	if preferred_range > 0.0 and distance > 0.001:
		var goal_range := maxf(preferred_range - 0.25, 0.0) if is_combat_approach else preferred_range
		goal -= toward_target.normalized() * goal_range
	goal.y = body.global_position.y
	var agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
	agent.target_desired_distance = 0.2 if is_combat_approach else 1.0
	if _update_follow_target(navigation_key, agent, goal, force_next_target_update.has(actor_id), _movement_cadence_combat_active):
		force_next_target_update.erase(actor_id)
	var next_path_position: Vector3 = agent.get_next_path_position()
	var path_direction := next_path_position - body.global_position
	path_direction.y = 0.0
	if not agent.is_target_reachable() or agent.is_navigation_finished() or path_direction.length_squared() <= 0.0001:
		follower_status[navigation_key] = "unreachable"
		_move_follower_body(body, Vector3.ZERO, delta)
		return
	var desired_direction := path_direction.normalized()
	var steering_direction := desired_direction
	if role not in ["enemy", "training_enemy"]:
		steering_direction += _party_separation(body, desired_direction) * PARTY_SEPARATION_WEIGHT
	follower_status[navigation_key] = "moving"
	_move_follower_body(body, steering_direction.normalized(), delta)


func _party_separation(body: CharacterBody3D, desired_direction: Vector3) -> Vector3:
	var separation := Vector3.ZERO
	for other_role in PARTY_ROLES:
		var other := party_nodes[other_role] as CharacterBody3D
		if other == body:
			continue
		var away := body.global_position - other.global_position
		away.y = 0.0
		var distance := away.length()
		if distance > 0.001 and distance < PARTY_SEPARATION_DISTANCE:
			var lateral := away - desired_direction * away.dot(desired_direction)
			if lateral.length_squared() <= 0.0001:
				lateral = desired_direction.cross(Vector3.UP)
				if body.get_instance_id() < other.get_instance_id():
					lateral = -lateral
			separation += lateral.normalized() * ((PARTY_SEPARATION_DISTANCE - distance) / PARTY_SEPARATION_DISTANCE)
	return separation


func _move_follower_body(body: CharacterBody3D, direction: Vector3, delta: float) -> void:
	var agent := body.get_node("NavigationAgent3D") as NavigationAgent3D
	body.velocity.x = direction.x * agent.max_speed
	body.velocity.z = direction.z * agent.max_speed
	if body.is_on_floor():
		if body.velocity.y < 0.0:
			body.velocity.y = 0.0
	else:
		body.velocity.y -= GRAVITY * delta
	body.move_and_slide()


func _update_follow_target(role: String, agent: NavigationAgent3D, target: Vector3, force_immediate: bool = false, combat_cadence: bool = false) -> bool:
	var current_frame := Engine.get_physics_frames()
	var update_distance := COMBAT_TARGET_UPDATE_DISTANCE if combat_cadence else FOLLOW_TARGET_UPDATE_DISTANCE
	var update_interval := COMBAT_TARGET_UPDATE_INTERVAL_FRAMES if combat_cadence else FOLLOW_TARGET_UPDATE_INTERVAL_FRAMES
	var should_update := force_immediate or not last_follow_targets.has(role)
	if not should_update:
		var previous_target: Vector3 = last_follow_targets[role]
		var moved_distance := previous_target.distance_to(target)
		var frames_since_update: int = current_frame - int(last_follow_target_frames[role])
		should_update = moved_distance >= update_distance and frames_since_update >= update_interval
	if not should_update:
		return false
	agent.target_position = target
	last_follow_targets[role] = target
	last_follow_target_frames[role] = current_frame
	target_update_counts[role] = int(target_update_counts.get(role, 0)) + 1
	follower_status[role] = "moving"
	return true


func _movement_command_changed(actor_id: int, action: Dictionary) -> bool:
	var movement_kind := str(action.get("movement_kind", "stop"))
	var target_role := str(action.get("movement_target_role", ""))
	var target_id := int(action.get("movement_target_id", -1))
	if target_id < 0 and not target_role.is_empty():
		target_id = int(entity_ids_by_role.get(target_role, -1))
	var signature := {
		"movement_kind": movement_kind,
		"target_id": target_id,
		"target_role": target_role,
	}
	var destination_value: Variant = action.get("destination", null)
	if movement_kind in ["reposition", "evade"] and destination_value is Vector3:
		signature["goal"] = destination_value
	var previous: Variant = last_movement_signatures.get(actor_id, null)
	var changed := false
	if previous is Dictionary:
		changed = str(previous.get("movement_kind", "")) != movement_kind \
			or int(previous.get("target_id", -1)) != target_id \
			or str(previous.get("target_role", "")) != target_role
		var previous_goal: Variant = previous.get("goal", null)
		var current_goal: Variant = signature.get("goal", null)
		if not changed and previous_goal is Vector3 and current_goal is Vector3:
			changed = not previous_goal.is_equal_approx(current_goal)
		elif not changed and (previous_goal is Vector3) != (current_goal is Vector3):
			changed = true
	last_movement_signatures[actor_id] = signature
	return changed


func _actor_navigation_key(actor_id: int, role: String) -> String:
	return role if entity_ids_by_role.get(role, -1) == actor_id else str(actor_id)


func _create_demo_entities() -> void:
	for role in PARTY_ROLES:
		party_nodes[role] = FieldBuilder.create_party_member(self, role, DEMO_SPAWN_POSITIONS[role])
	player = party_nodes["player"] as CharacterBody3D


func _create_selection_rings() -> void:
	selection_ring_nodes.clear()
	for role in PARTY_ROLES:
		var ring := MeshInstance3D.new()
		ring.name = "SelectionRing"
		var mesh := TorusMesh.new()
		mesh.inner_radius = 0.72
		mesh.outer_radius = 0.88
		mesh.rings = 32
		mesh.ring_segments = 8
		ring.mesh = mesh
		var material := StandardMaterial3D.new()
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		material.albedo_color = Color(0.22, 0.9, 0.82, 0.88)
		ring.material_override = material
		ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		ring.position = Vector3(0.0, 0.045, 0.0)
		ring.visible = false
		(party_nodes[role] as CharacterBody3D).add_child(ring)
		selection_ring_nodes[role] = ring


func _sync_core_roster(restore_core_positions: bool = false) -> bool:
	last_follow_targets.clear()
	last_follow_target_frames.clear()
	last_movement_signatures.clear()
	force_next_target_update.clear()
	var roster: Array = core.call("party_entities")
	if roster.size() != PARTY_ROLES.size():
		hud.set_feedback("core party entityとGodot bodyの人数が一致しません。")
		return false
	var previous_entity_ids_by_role: Dictionary = entity_ids_by_role.duplicate()
	var selection_rings_by_role: Dictionary = {}
	for role in PARTY_ROLES:
		var previous_entity_id := int(previous_entity_ids_by_role.get(role, -1))
		var ring: Variant = selection_ring_nodes.get(previous_entity_id)
		if ring == null:
			ring = selection_ring_nodes.get(role)
		if ring != null:
			selection_rings_by_role[role] = ring
		if previous_entity_id >= 0:
			actor_nodes_by_id.erase(previous_entity_id)
			actor_roles_by_id.erase(previous_entity_id)
	entity_ids_by_role.clear()
	for member in roster:
		if not member is Dictionary:
			hud.set_feedback("core demo mappingが不正です。")
			return false
		var role: String = member.get("role", "")
		if not party_nodes.has(role) or entity_ids_by_role.has(role):
			hud.set_feedback("core roleがGodot bodyへ対応しません: %s" % role)
			return false
		var entity_id := int(member.get("id", -1))
		entity_ids_by_role[role] = entity_id
		var body := party_nodes[role] as CharacterBody3D
		body.set_meta("entity_id", entity_id)
		body.set_meta("role", role)
		body.set_meta("faction", "ally")
		actor_nodes_by_id[entity_id] = body
		actor_roles_by_id[entity_id] = role
	for role in PARTY_ROLES:
		if not entity_ids_by_role.has(role):
			hud.set_feedback("core mappingにroleがありません: %s" % role)
			return false
	if restore_core_positions:
		var stored_party_positions: PackedVector3Array = core.call("party_positions")
		if stored_party_positions.size() != PARTY_ROLES.size():
			return false
		for index in PARTY_ROLES.size():
			var body := party_nodes.get(PARTY_ROLES[index]) as CharacterBody3D
			if not is_instance_valid(body):
				return false
			body.global_position = stored_party_positions[index]
	var rings_by_entity_id: Dictionary = selection_ring_nodes.duplicate()
	for role in PARTY_ROLES:
		rings_by_entity_id.erase(role)
		rings_by_entity_id.erase(int(previous_entity_ids_by_role.get(role, -1)))
		var entity_id := int(entity_ids_by_role[role])
		var ring: Variant = selection_rings_by_role.get(role)
		if ring != null:
			rings_by_entity_id[entity_id] = ring
	selection_ring_nodes = rings_by_entity_id
	if not _commit_demo_positions():
		return false
	if core.has_method("ensure_world_save_point") and is_instance_valid(player):
		core.call("ensure_world_save_point", FIELD_REGION_ID, player.global_position.x, player.global_position.y, player.global_position.z)
	return true


func _enable_training_fixture_for_verification() -> bool:
	if training_fixture_mode:
		return true
	_stop_player_routine_runtime()
	_stop_player_growth_runtime()
	_movement_cadence_combat_active = false
	_clear_telegraphs()
	_clear_floating_numbers()
	var party_ids: Dictionary = {}
	for id in entity_ids_by_role.values():
		party_ids[int(id)] = true
	for actor_id in actor_nodes_by_id.keys():
		if not party_ids.has(int(actor_id)):
			var old_body := actor_nodes_by_id[actor_id] as CharacterBody3D
			if is_instance_valid(old_body):
				old_body.queue_free()
	actor_nodes_by_id.clear()
	actor_roles_by_id.clear()
	core = ClassDB.instantiate(&"HealerCore")
	if core == null or not core.call("initialize_demo"):
		hud.set_feedback("明示練習fixtureを初期化できませんでした。")
		return false
	field_mode = false
	training_fixture_mode = true
	hud.set_practice_fixture_mode(true)
	party_nodes["training_enemy"] = FieldBuilder.create_party_member(
		self,
		"training_enemy",
		DEMO_SPAWN_POSITIONS["training_enemy"]
	)
	_create_selection_rings()
	if not _sync_core_roster():
		return false
	for member in core.call("demo_entities"):
		if member is Dictionary and str(member.get("role", "")) == "training_enemy":
			var enemy_id := int(member.get("id", -1))
			var enemy_body := party_nodes["training_enemy"] as CharacterBody3D
			enemy_body.set_meta("entity_id", enemy_id)
			enemy_body.set_meta("role", "training_enemy")
			enemy_body.set_meta("faction", "enemy")
			actor_nodes_by_id[enemy_id] = enemy_body
			actor_roles_by_id[enemy_id] = "training_enemy"
			_create_actor_selection_ring(enemy_body, enemy_id)
			break
	entity_ids_by_role["training_enemy"] = int(party_nodes["training_enemy"].get_meta("entity_id", -1))
	last_perception_tiers = core.call("perception_tiers")
	selected_entity_id = int(entity_ids_by_role.get("tank", -1))
	_refresh_hud()
	return entity_ids_by_role.get("training_enemy", -1) >= 0


func _create_actor_selection_ring(body: CharacterBody3D, actor_id: int) -> MeshInstance3D:
	var ring := _build_actor_selection_ring(body, actor_id)
	selection_ring_nodes[actor_id] = ring
	return ring


func _build_actor_selection_ring(body: CharacterBody3D, actor_id: int) -> MeshInstance3D:
	var ring := MeshInstance3D.new()
	ring.name = "SelectionRing"
	var mesh := TorusMesh.new()
	mesh.inner_radius = 0.72
	mesh.outer_radius = 0.88
	mesh.rings = 32
	mesh.ring_segments = 8
	ring.mesh = mesh
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color = Color(1.0, 0.48, 0.24, 0.9)
	ring.material_override = material
	ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	ring.position = Vector3(0.0, 0.045, 0.0)
	ring.visible = actor_id == selected_entity_id
	body.add_child(ring)
	return ring


func _refresh_field_spawn_candidates(force_boss: bool = false) -> bool:
	if not field_mode or core == null or navigation_region == null:
		return true
	var started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	var point_checks := 0
	var field_due := bool(core.call("field_spawn_candidates_due"))
	var boss_due := force_boss or bool(core.call("boss_spawn_candidates_due", "forest_guardian"))
	var summon_due := bool(core.call("boss_summon_candidates_due", "forest_guardian"))
	if not field_due and not boss_due and not summon_due:
		_record_performance_since("spawn_query", started_usec, 0)
		return true
	var navigation_map: RID = navigation_region.get_navigation_map()
	if NavigationServer3D.map_get_iteration_id(navigation_map) == 0:
		if field_due:
			core.call("set_field_spawn_candidates", PackedInt64Array())
		if boss_due:
			core.call("set_boss_spawn_candidates", "forest_guardian", PackedInt64Array())
		if summon_due:
			core.call("set_boss_summon_candidates", "forest_guardian", PackedInt64Array())
		_record_performance_since("spawn_query", started_usec, 0)
		return true
	var space := get_world_3d().direct_space_state
	if field_due:
		var points: PackedVector3Array = core.call("field_spawn_points")
		point_checks += points.size()
		var candidate_indices := _confirmed_spawn_indices(points, navigation_map, space, Vector3(0.78, 1.55, 0.78), 0.92)
		if not core.call("set_field_spawn_candidates", candidate_indices):
			hud.set_feedback("spawn候補を同期できませんでした: %s" % core.call("last_error"))
			return false
	if boss_due:
		var boss_points: PackedVector3Array = core.call("boss_spawn_points", "forest_guardian")
		point_checks += boss_points.size()
		var boss_candidates := _confirmed_spawn_indices(boss_points, navigation_map, space, Vector3(1.8, 2.65, 1.8), 1.5)
		if not core.call("set_boss_spawn_candidates", "forest_guardian", boss_candidates):
			hud.set_feedback("守護者のspawn候補を同期できませんでした: %s" % core.call("last_error"))
			return false
	if summon_due:
		var summon_points: PackedVector3Array = core.call("boss_summon_spawn_points", "forest_guardian")
		point_checks += summon_points.size()
		var summon_candidates := _confirmed_spawn_indices(summon_points, navigation_map, space, Vector3(0.86, 1.4, 0.86), 0.82)
		if not core.call("set_boss_summon_candidates", "forest_guardian", summon_candidates):
			hud.set_feedback("増援のspawn候補を同期できませんでした: %s" % core.call("last_error"))
			return false
	_record_performance_since("spawn_query", started_usec, point_checks)
	return true


func _confirmed_spawn_indices(points: PackedVector3Array, navigation_map: RID, space: PhysicsDirectSpaceState3D, body_size: Vector3, center_y: float) -> PackedInt64Array:
	var candidates := PackedInt64Array()
	var closest_point_usec := 0
	var closest_point_cache_lookup_usec := 0
	var path_usec := 0
	var shape_query_usec := 0
	var closest_point_count := 0
	var closest_point_request_count := 0
	var closest_point_cache_hit_count := 0
	var path_count := 0
	var shape_query_count := 0
	var shape := BoxShape3D.new()
	shape.size = body_size
	var cacheable_nav_map := _update_nav_closest_point_cache_context(navigation_map)
	for index in range(points.size()):
		var point := points[index]
		var query_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
		var closest_result := _cached_nav_closest_point(navigation_map, point, cacheable_nav_map)
		var nav_point: Vector3 = closest_result["point"]
		closest_point_request_count += 1
		if bool(closest_result["cache_hit"]):
			closest_point_cache_hit_count += 1
			closest_point_cache_lookup_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
		else:
			closest_point_count += 1
			closest_point_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
		if nav_point.distance_to(point) > 0.8:
			continue
		query_started_usec = Time.get_ticks_usec() if performance_diagnostics_enabled else 0
		var path: PackedVector3Array = NavigationServer3D.map_get_path(navigation_map, player.global_position, nav_point, true)
		path_count += 1
		path_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
		if path.is_empty() and player.global_position.distance_to(nav_point) > 0.45:
			continue
		if not path.is_empty() and path[path.size() - 1].distance_to(nav_point) > 0.8:
			continue
		var query := PhysicsShapeQueryParameters3D.new()
		query.shape = shape
		query.transform = Transform3D(Basis.IDENTITY, point + Vector3.UP * center_y)
		query.collision_mask = 1
		query_started_usec = Time.get_ticks_usec() if performance_diagnostics_enabled else 0
		if space.intersect_shape(query, 1).is_empty():
			candidates.append(index)
		shape_query_count += 1
		shape_query_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
	_record_performance("spawn_nav_closest_point", closest_point_usec, closest_point_count)
	_record_performance("spawn_nav_closest_point_cache_lookup", closest_point_cache_lookup_usec, closest_point_cache_hit_count)
	_record_performance("spawn_nav_closest_point_request", 0, closest_point_request_count)
	_record_performance("spawn_nav_closest_point_cache_hit", 0, closest_point_cache_hit_count)
	_record_performance("nav_closest_point_request", 0, closest_point_request_count)
	_record_performance("nav_closest_point_cache_hit", 0, closest_point_cache_hit_count)
	_record_performance("spawn_nav_path", path_usec, path_count)
	_record_performance("spawn_shape_query", shape_query_usec, shape_query_count)
	return candidates


func _apply_field_lifecycle_events() -> void:
	if core == null or not field_mode:
		return
	for event in core.call("take_field_lifecycle_events"):
		if not event is Dictionary:
			continue
		var actor_id := int(event.get("actor_id", -1))
		if str(event.get("kind", "")) == "spawned":
			if actor_nodes_by_id.has(actor_id):
				continue
			var body := FieldBuilder.create_monster(
				self,
				actor_id,
				str(event.get("appearance_key", "")),
				str(event.get("display_name", "敵")),
				 event.get("position", Vector3.ZERO),
				float(event.get("movement_speed", 3.0))
			)
			actor_nodes_by_id[actor_id] = body
			actor_roles_by_id[actor_id] = "enemy"
			_create_actor_selection_ring(body, actor_id)
		else:
			var old_body := actor_nodes_by_id.get(actor_id) as CharacterBody3D
			var navigation_key := _actor_navigation_key(actor_id, str(actor_roles_by_id.get(actor_id, "enemy")))
			last_follow_targets.erase(navigation_key)
			last_follow_target_frames.erase(navigation_key)
			last_movement_signatures.erase(actor_id)
			force_next_target_update.erase(actor_id)
			hud.clear_world_combat_numbers_for_actor(actor_id, true)
			if is_instance_valid(combat_presentation):
				combat_presentation.clear_actor(actor_id)
			if is_instance_valid(old_body):
				ActorVisualAdapter.clear_transient(old_body)
				old_body.queue_free()
			actor_nodes_by_id.erase(actor_id)
			actor_roles_by_id.erase(actor_id)
			selection_ring_nodes.erase(actor_id)
			if selected_entity_id == actor_id:
				selected_entity_id = int(entity_ids_by_role.get("player", -1))


func _commit_party_positions() -> bool:
	var positions := PackedVector3Array()
	for role in PARTY_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_party_positions", positions):
		return true
	hud.set_feedback("party位置同期に失敗しました: %s" % core.call("last_error"))
	return false


func _commit_demo_positions() -> bool:
	if field_mode:
		var actor_ids := actor_nodes_by_id.keys()
		actor_ids.sort()
		var ids := PackedInt64Array()
		var positions := PackedVector3Array()
		for actor_id_value in actor_ids:
			var actor_id := int(actor_id_value)
			var body := actor_nodes_by_id[actor_id] as CharacterBody3D
			ids.append(actor_id)
			positions.append(body.global_position)
		if core.call("commit_actor_positions", ids, positions):
			return true
		hud.set_feedback("EntityId位置同期に失敗しました: %s" % core.call("last_error"))
		return false
	var positions := PackedVector3Array()
	for role in DEMO_ROLES:
		positions.append((party_nodes[role] as CharacterBody3D).global_position)
	if core.call("commit_demo_positions", positions):
		return true
	hud.set_feedback("demo位置同期に失敗しました: %s" % core.call("last_error"))
	return false


func _collect_combat_los(queries: Array = []) -> PackedInt64Array:
	var started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	var results := PackedInt64Array()
	if core == null:
		_record_performance_since("combat_los", started_usec, 0)
		return results
	if queries.is_empty():
		queries = core.call("npc_spatial_queries")
	var space := get_world_3d().direct_space_state
	var pairs: Dictionary = {}
	if training_fixture_mode:
		var fixture_actor_ids: Array = actor_nodes_by_id.keys()
		fixture_actor_ids.sort()
		for source_id_value in fixture_actor_ids:
			for target_id_value in fixture_actor_ids:
				var source_id := int(source_id_value)
				var target_id := int(target_id_value)
				if source_id != target_id:
					pairs["%d:%d" % [source_id, target_id]] = [source_id, target_id]
	else:
		for query in queries:
			if query is Dictionary:
				var actor_id := int(query.get("actor_id", -1))
				var target_id := int(query.get("target_id", -1))
				if actor_id >= 0 and target_id >= 0 and actor_id != target_id:
					pairs["%d:%d" % [actor_id, target_id]] = [actor_id, target_id]
		var player_id := int(entity_ids_by_role.get("player", -1))
		if player_id >= 0:
			for role in PARTY_ROLES:
				if role == "player":
					continue
				var party_target_id := int(entity_ids_by_role.get(role, -1))
				if party_target_id >= 0:
					pairs["%d:%d" % [player_id, party_target_id]] = [player_id, party_target_id]
			if selected_entity_id >= 0 and selected_entity_id != player_id:
				pairs["%d:%d" % [player_id, selected_entity_id]] = [player_id, selected_entity_id]
	for pair in pairs.values():
		var source_id := int(pair[0])
		var target_id := int(pair[1])
		if not actor_nodes_by_id.has(source_id) or not actor_nodes_by_id.has(target_id):
			continue
		var source := actor_nodes_by_id[source_id] as CharacterBody3D
		var target := actor_nodes_by_id[target_id] as CharacterBody3D
		var ray := PhysicsRayQueryParameters3D.create(
			source.global_position + Vector3(0.0, 1.0, 0.0),
			target.global_position + Vector3(0.0, 1.0, 0.0)
		)
		ray.collision_mask = 1
		ray.exclude = [source.get_rid(), target.get_rid()]
		var hit := space.intersect_ray(ray)
		results.append(source_id)
		results.append(target_id)
		results.append(0 if hit.is_empty() else 1)
	_record_performance_since("combat_los", started_usec, results.size() / 3)
	return results


func _collect_npc_spatial_results(queries: Array = []) -> Dictionary:
	var started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	var packed_ids := PackedInt64Array()
	var packed_values := PackedFloat64Array()
	if core == null or navigation_region == null:
		_record_performance_since("candidate_query", started_usec, 0)
		return {"ids": packed_ids, "values": packed_values}
	if queries.is_empty():
		queries = core.call("npc_spatial_queries")
	var navigation_map: RID = navigation_region.get_navigation_map()
	var space := get_world_3d().direct_space_state
	var closest_point_usec := 0
	var path_usec := 0
	var candidate_los_usec := 0
	var closest_point_count := 0
	var path_count := 0
	var candidate_los_count := 0
	var candidate_count := 0
	var closest_point_request_count := 0
	var closest_point_cache_hit_count := 0
	var closest_point_cache_lookup_usec := 0
	var cacheable_nav_map := _update_nav_closest_point_cache_context(navigation_map)
	for query in queries:
		if not query is Dictionary:
			continue
		if not bool(query.get("requires_spatial", false)):
			continue
		var actor_id := int(query.get("actor_id", -1))
		var target_id := int(query.get("target_id", -1))
		if not actor_nodes_by_id.has(actor_id) or not actor_nodes_by_id.has(target_id):
			continue
		var actor := actor_nodes_by_id[actor_id] as CharacterBody3D
		var target := actor_nodes_by_id[target_id] as CharacterBody3D
		var candidate_positions: PackedVector3Array = query.get("candidates", PackedVector3Array())
		if actor_id != target_id:
			candidate_count += candidate_positions.size()
		if candidate_positions.is_empty():
			packed_ids.append(actor_id)
			packed_ids.append(target_id)
			packed_ids.append(-1)
			packed_ids.append(-1)
			packed_values.append(0.0)
			packed_values.append(0.0)
			packed_values.append(0.0)
			packed_values.append(0.0)
			continue
		for raw_candidate in candidate_positions:
			var query_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
			var closest_result := _cached_nav_closest_point(navigation_map, raw_candidate, cacheable_nav_map)
			var candidate: Vector3 = closest_result["point"]
			closest_point_request_count += 1
			if bool(closest_result["cache_hit"]):
				closest_point_cache_hit_count += 1
				closest_point_cache_lookup_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
			else:
				closest_point_count += 1
				closest_point_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
			var reachable := candidate.distance_to(raw_candidate) <= 0.8
			var route_length := 0.0
			if reachable:
				query_started_usec = Time.get_ticks_usec() if performance_diagnostics_enabled else 0
				var path: PackedVector3Array = NavigationServer3D.map_get_path(navigation_map, actor.global_position, candidate, true)
				path_count += 1
				path_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
				if path.is_empty():
					reachable = actor.global_position.distance_to(candidate) <= 0.45
				else:
					if path[path.size() - 1].distance_to(candidate) > 0.8:
						reachable = false
					for path_index in range(1, path.size()):
						route_length += path[path_index - 1].distance_to(path[path_index])
			var ray := PhysicsRayQueryParameters3D.create(
				candidate + Vector3(0.0, 1.0, 0.0),
				target.global_position + Vector3(0.0, 1.0, 0.0)
			)
			ray.collision_mask = 1
			ray.exclude = [actor.get_rid(), target.get_rid()]
			query_started_usec = Time.get_ticks_usec() if performance_diagnostics_enabled else 0
			var hit := space.intersect_ray(ray)
			candidate_los_count += 1
			candidate_los_usec += Time.get_ticks_usec() - query_started_usec if performance_diagnostics_enabled else 0
			packed_ids.append(actor_id)
			packed_ids.append(target_id)
			packed_ids.append(1 if reachable else 0)
			packed_ids.append(0 if hit.is_empty() else 1)
			packed_values.append(candidate.x)
			packed_values.append(candidate.y)
			packed_values.append(candidate.z)
			packed_values.append(route_length)
	_record_performance_since("candidate_query", started_usec, candidate_count)
	_record_performance("nav_closest_point", closest_point_usec, closest_point_count)
	_record_performance("nav_closest_point_cache_lookup", closest_point_cache_lookup_usec, closest_point_cache_hit_count)
	_record_performance("candidate_nav_closest_point_request", 0, closest_point_request_count)
	_record_performance("candidate_nav_closest_point_cache_hit", 0, closest_point_cache_hit_count)
	_record_performance("nav_closest_point_request", 0, closest_point_request_count)
	_record_performance("nav_closest_point_cache_hit", 0, closest_point_cache_hit_count)
	_record_performance("nav_path", path_usec, path_count)
	_record_performance("candidate_los", candidate_los_usec, candidate_los_count)
	return {"ids": packed_ids, "values": packed_values}


func _clear_nav_closest_point_cache() -> void:
	_nav_closest_point_cache.clear()
	_nav_closest_point_cache_map = RID()
	_nav_closest_point_cache_iteration_id = 0


func _update_nav_closest_point_cache_context(navigation_map: RID) -> bool:
	var iteration_id := NavigationServer3D.map_get_iteration_id(navigation_map)
	if _nav_closest_point_cache_map != navigation_map or _nav_closest_point_cache_iteration_id != iteration_id:
		_nav_closest_point_cache.clear()
		_nav_closest_point_cache_map = navigation_map
		_nav_closest_point_cache_iteration_id = iteration_id
	return iteration_id > 0


func _cached_nav_closest_point(navigation_map: RID, raw_candidate: Vector3, cacheable_nav_map: bool) -> Dictionary:
	if cacheable_nav_map and _nav_closest_point_cache.has(raw_candidate):
		return {"point": _nav_closest_point_cache[raw_candidate], "cache_hit": true}
	var closest_point := NavigationServer3D.map_get_closest_point(navigation_map, raw_candidate)
	if cacheable_nav_map:
		if _nav_closest_point_cache.size() >= NAV_CLOSEST_POINT_CACHE_CAPACITY:
			_nav_closest_point_cache.clear()
		_nav_closest_point_cache[raw_candidate] = closest_point
	return {"point": closest_point, "cache_hit": false}


func _refresh_telegraphs() -> void:
	if core == null:
		_apply_telegraph_specs([])
		return
	_apply_telegraph_specs(core.call("perceived_telegraphs"))


func _apply_telegraph_specs(warnings: Array) -> void:
	var active_ids: Dictionary = {}
	for warning in warnings:
		if not warning is Dictionary:
			continue
		var shape_name := str(warning.get("shape", ""))
		if shape_name not in ["cone", "circle"]:
			continue
		var visual_id := int(warning.get("id", -1))
		if visual_id < 0:
			continue
		var center: Vector3 = warning.get("center", Vector3.ZERO)
		var direction: Vector3 = warning.get("direction", Vector3.FORWARD)
		direction.y = 0.0
		if direction.length_squared() <= 0.0001:
			direction = Vector3.FORWARD
		direction = direction.normalized()
		var range_m := float(warning.get("radius_m", 0.0) if shape_name == "circle" else warning.get("range_m", 0.0))
		var half_angle := 180.0 if shape_name == "circle" else float(warning.get("half_angle_degrees", 0.0))
		if range_m <= 0.0 or (shape_name == "cone" and half_angle <= 0.0):
			continue
		active_ids[visual_id] = true
		var visual := telegraph_nodes.get(visual_id) as MeshInstance3D
		if visual == null or not is_instance_valid(visual):
			visual = _create_telegraph_visual(visual_id, shape_name, range_m, half_angle)
			telegraph_nodes[visual_id] = visual
		else:
			var signature := Vector3(range_m, half_angle, 1.0 if shape_name == "circle" else 0.0)
			var old_shape: Vector3 = visual.get_meta("shape_signature", Vector3(-1.0, -1.0, -1.0))
			if old_shape != signature:
				_build_telegraph_mesh(visual.mesh as ImmediateMesh, shape_name, range_m, half_angle)
				visual.set_meta("shape_signature", signature)
		visual.global_position = center + Vector3.UP * 0.06
		visual.look_at(visual.global_position + direction, Vector3.UP)
		visual.set_meta("remaining_ticks", int(warning.get("remaining_ticks", -1)))
		telegraph_specifications[visual_id] = warning.duplicate(true)
	for visual_id in telegraph_nodes.keys():
		if not active_ids.has(visual_id):
			var old_visual := telegraph_nodes[visual_id] as MeshInstance3D
			if is_instance_valid(old_visual):
				old_visual.queue_free()
			telegraph_nodes.erase(visual_id)
			telegraph_specifications.erase(visual_id)
	hud.apply_telegraphs(warnings)


func _create_telegraph_visual(visual_id: int, shape_name: String, range_m: float, half_angle: float) -> MeshInstance3D:
	var visual := MeshInstance3D.new()
	visual.name = "Telegraph_%d" % visual_id
	var mesh := ImmediateMesh.new()
	visual.mesh = mesh
	visual.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	visual.set_meta("shape_signature", Vector3(range_m, half_angle, 1.0 if shape_name == "circle" else 0.0))
	_build_telegraph_mesh(mesh, shape_name, range_m, half_angle)
	add_child(visual)
	return visual


func _build_telegraph_mesh(mesh: ImmediateMesh, shape_name: String, range_m: float, half_angle: float) -> void:
	mesh.clear_surfaces()
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.albedo_color = Color(0.95, 0.08, 0.05, 0.3)
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES, material)
	var segment_count := 48 if shape_name == "circle" else 24
	for index in segment_count:
		var first_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index) / segment_count)
		var second_angle := deg_to_rad(-half_angle + 2.0 * half_angle * float(index + 1) / segment_count)
		var forward := Vector3(0.0, 0.0, -1.0)
		var first := forward.rotated(Vector3.UP, first_angle) * range_m
		var second := forward.rotated(Vector3.UP, second_angle) * range_m
		mesh.surface_add_vertex(Vector3.ZERO)
		mesh.surface_add_vertex(first)
		mesh.surface_add_vertex(second)
	mesh.surface_end()


func _clear_telegraphs() -> void:
	for visual in telegraph_nodes.values():
		if is_instance_valid(visual):
			(visual as MeshInstance3D).queue_free()
	telegraph_nodes.clear()
	telegraph_specifications.clear()
	if hud != null:
		hud.apply_telegraphs([])


func _advance_core_combat_tick() -> int:
	if performance_diagnostics_enabled:
		last_performance_metrics = {}
	var total_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	if not _refresh_field_spawn_candidates():
		return -2
	_apply_field_lifecycle_events()
	var plan_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	var queries: Array = core.call("npc_spatial_queries")
	_record_performance_since("core_spatial_plan", plan_started_usec, _spatial_query_pair_count(queries))
	var line_of_sight := _collect_combat_los(queries)
	plan_started_usec = Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	queries = core.call("npc_spatial_queries_with_los", line_of_sight)
	_record_performance_since("core_los_replan", plan_started_usec, _spatial_query_pair_count(queries))
	var spatial: Dictionary = _collect_npc_spatial_results(queries)
	_refresh_active_warp_cast_ground_query()
	_collect_player_terrain_attributes()
	var core_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
	var result := -2
	var player_routine_running := _player_routine_auto_enabled and field_mode and not training_fixture_mode and not _load_sync_pending
	if player_routine_running and core.has_method("advance_combat_tick_with_player_routine"):
		var player_id := int(entity_ids_by_role.get("player", -1))
		_collect_ground_position_candidates(player_id)
		var player_status: Dictionary = core.call("combat_status", player_id) if player_id >= 0 else {}
		var cast_value: Variant = player_status.get("cast", {})
		var cast_active: bool = cast_value is Dictionary and not cast_value.is_empty()
		var movement_suppressed := _player_manual_movement_active or _player_routine_manual_suppression_ticks > 0
		var allow_movement: bool = _player_routine_movement_enabled and not movement_suppressed and not cast_active
		result = int(core.call(
			"advance_combat_tick_with_player_routine",
			line_of_sight,
			spatial.get("ids", PackedInt64Array()),
			spatial.get("values", PackedFloat64Array()),
			selected_entity_id,
			allow_movement,
			_player_manual_movement_active or _player_routine_manual_suppression_ticks > 0
		))
		if result >= 0:
			var routine_status: Dictionary = core.call("player_routine_status")
			var routine_error := str(routine_status.get("error", ""))
			if not routine_error.is_empty():
				_player_routine_auto_enabled = false
				_player_routine_movement_enabled = false
				_clear_player_routine_movement()
			elif allow_movement:
				_player_routine_movement_target_id = int(routine_status.get("movement_target_id", -1))
			else:
				_player_routine_movement_target_id = -1
				_player_routine_last_navigation_target_id = -1
	else:
		result = int(core.call(
			"advance_combat_tick_with_space",
			line_of_sight,
			spatial.get("ids", PackedInt64Array()),
			spatial.get("values", PackedFloat64Array())
		))
	if result >= 0 and not _player_manual_movement_active and _player_routine_manual_suppression_ticks > 0:
		_player_routine_manual_suppression_ticks -= 1
	_record_performance_since("core_advance", core_started_usec, 1)
	if result >= 0:
		_clear_finished_warp_cast_ground_position()
		_apply_field_lifecycle_events()
		if not _apply_world_transfers():
			return -2
		_consume_combat_feedback()
		_movement_cadence_combat_active = bool(core.call("combat_session_summary").get("active", false))
		_update_player_routine_ui()
		if not get_tree().paused and not _load_sync_pending:
			var growth_started_usec := Time.get_ticks_usec() if performance_diagnostics_enabled else 0
			var growth_applied := _process_growth_routines()
			_record_performance_since("growth_scheduler", growth_started_usec, growth_applied)
		_update_player_growth_routine_ui()
		if performance_diagnostics_enabled and core.has_method("routine_tick_metrics"):
			var lua_metrics: Dictionary = core.call("routine_tick_metrics")
			_record_performance("lua_runtime", int(lua_metrics.get("lua_elapsed_micros", 0)), int(lua_metrics.get("calls", 0)))
			_record_performance("lua_projection", int(lua_metrics.get("projection_micros", 0)), int(lua_metrics.get("calls", 0)))
			last_performance_metrics["lua_instructions"] = int(lua_metrics.get("instructions", 0))
			last_performance_metrics["party_candidate_rows"] = int(lua_metrics.get("party_candidate_rows", 0))
			last_performance_metrics["party_candidates"] = int(lua_metrics.get("party_candidates", 0))
	_record_performance_since("total_tick", total_started_usec, 1)
	return result


func _apply_world_transfers() -> bool:
	if core == null or not core.has_method("take_world_transfers"):
		return true
	var transfers: Array = core.call("take_world_transfers")
	if transfers.is_empty():
		return true
	var state: Dictionary = core.call("world_transfer_state")
	var map_id := str(state.get("map_id", ""))
	for transfer in transfers:
		if not transfer is Dictionary or str(transfer.get("map_id", "")) != map_id:
			hud.set_feedback("Teleport map identityが現在sceneと一致しません。")
			return false
		var actor_id := int(transfer.get("actor_id", -1))
		var body := actor_nodes_by_id.get(actor_id) as CharacterBody3D
		if not is_instance_valid(body):
			hud.set_feedback("Teleport actorのGodot bodyを同期できません。")
			return false
		var position := Vector3(float(transfer.get("x", 0.0)), float(transfer.get("y", 0.0)), float(transfer.get("z", 0.0)))
		body.global_position = position
		body.velocity = Vector3.ZERO
		var agent := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
		if agent != null:
			agent.target_position = position
		if actor_id == int(entity_ids_by_role.get("player", -1)):
			_clear_player_routine_movement()
			_player_manual_movement_active = false
			_player_routine_manual_suppression_ticks = 0
			if int(transfer.get("ground_unit_id", -1)) >= 0:
				hud.set_feedback("ワープポータルを通過しました。")
		last_follow_targets.clear()
		last_follow_target_frames.clear()
		last_movement_signatures.clear()
		force_next_target_update.clear()
	if not _commit_demo_positions():
		return false
	_sync_camera_to_player()
	return true


func _spatial_query_pair_count(queries: Array) -> int:
	var count := 0
	for query in queries:
		if not query is Dictionary:
			continue
		var actor_id := int(query.get("actor_id", -1))
		var target_id := int(query.get("target_id", -1))
		if actor_id != target_id and actor_nodes_by_id.has(actor_id) and actor_nodes_by_id.has(target_id):
			count += 1
	return count


func _record_performance(name: String, elapsed_usec: int, count: int) -> void:
	if not performance_diagnostics_enabled:
		return
	last_performance_metrics["%s_usec" % name] = int(last_performance_metrics.get("%s_usec" % name, 0)) + elapsed_usec
	last_performance_metrics["%s_count" % name] = int(last_performance_metrics.get("%s_count" % name, 0)) + count


func _record_performance_since(name: String, started_usec: int, count: int) -> void:
	if not performance_diagnostics_enabled:
		return
	_record_performance(name, Time.get_ticks_usec() - started_usec, count)


func _role_for_entity_id(entity_id: int) -> String:
	for role in entity_ids_by_role:
		if int(entity_ids_by_role[role]) == entity_id:
			return str(role)
	return str(actor_roles_by_id.get(entity_id, ""))


func query_line_of_sight(source_role: String, target_role: String, max_distance_m: float) -> Dictionary:
	if core == null or not party_nodes.has(source_role) or not party_nodes.has(target_role):
		return {"error": "entity role is unavailable"}
	if not entity_ids_by_role.has(source_role) or not entity_ids_by_role.has(target_role):
		return {"error": "entity ID mapping is unavailable"}
	if not _commit_demo_positions():
		return {"error": "position commit failed: %s" % core.call("last_error")}
	var source := party_nodes[source_role] as CharacterBody3D
	var target := party_nodes[target_role] as CharacterBody3D
	var ray := PhysicsRayQueryParameters3D.create(
		source.global_position + Vector3(0.0, 1.0, 0.0),
		target.global_position + Vector3(0.0, 1.0, 0.0)
	)
	ray.collision_mask = 1
	ray.exclude = [source.get_rid(), target.get_rid()]
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	return core.call("evaluate_target_space", int(entity_ids_by_role[source_role]), int(entity_ids_by_role[target_role]), max_distance_m, hit.is_empty())


func _adjust_camera_zoom(amount: float) -> void:
	if camera != null:
		camera.size = clampf(camera.size + amount * (_zoom_sensitivity / 2.0), CAMERA_ZOOM_MIN, CAMERA_ZOOM_MAX)


func _load_core() -> bool:
	var extension_path := ProjectSettings.globalize_path(EXTENSION_RESOURCE)
	var loaded_extensions := GDExtensionManager.get_loaded_extensions()
	if not loaded_extensions.has(EXTENSION_RESOURCE) and not loaded_extensions.has(extension_path):
		var result := GDExtensionManager.load_extension(extension_path)
		if result != GDExtensionManager.LOAD_STATUS_OK and result != GDExtensionManager.LOAD_STATUS_ALREADY_LOADED:
			push_error("Could not load HealerDuty GDExtension. Status: %s" % result)
			return false
	core = ClassDB.instantiate(&"HealerCore")
	if core == null:
		push_error("HealerCore class was not registered by the Rust GDExtension.")
		return false
	return true


func _configure_monster_routines(target_core: Object) -> void:
	var explicit_root := OS.get_environment("HEALER_DUTY_ROUTINES_DIR")
	var development_root := ProjectSettings.globalize_path("res://../routines")
	var selected_root := explicit_root if not explicit_root.is_empty() else development_root
	if explicit_root.is_empty() and not FileAccess.file_exists(development_root.path_join("manifest.toml")):
		selected_root = OS.get_executable_path().get_base_dir().path_join("routines")
	var configure_method := "configure_routines_root" if target_core.has_method("configure_routines_root") else "configure_monster_routines_root"
	if not bool(target_core.call(configure_method, selected_root)):
		push_warning("種族別ルーチンを有効化できませんでした。組込AIで通常fieldを続行します。")


func _apply_player_routine_slot(target_core: Object) -> bool:
	if target_core == null or not is_instance_valid(target_core) or not target_core.has_method("select_player_behavior_slot"):
		return false
	var slot_id := str(_active_settings.get("player_behavior_slot_id", ""))
	var selected := bool(target_core.call("select_player_behavior_slot", slot_id))
	if not selected:
		_player_routine_auto_enabled = false
		_player_routine_movement_enabled = false
		_player_routine_movement_target_id = -1
	_player_routine_ui_signature.clear()
	return selected


func _apply_player_growth_slot(target_core: Object) -> bool:
	if target_core == null or not is_instance_valid(target_core) or not target_core.has_method("select_player_growth_slot"):
		return false
	var slot_id := str(_active_settings.get("player_growth_slot_id", ""))
	var selected := bool(target_core.call("select_player_growth_slot", slot_id))
	if not selected:
		if target_core.has_method("set_player_growth_automation"):
			target_core.call("set_player_growth_automation", false, false)
	_player_growth_ui_signature.clear()
	return selected


func _on_player_routine_control_requested(slot_id: String, behavior_enabled: bool, movement_enabled: bool) -> void:
	if core == null or not is_instance_valid(core):
		return
	if not bool(core.call("select_player_behavior_slot", slot_id)):
		_player_routine_auto_enabled = false
		_player_routine_movement_enabled = false
		_clear_player_routine_movement()
		_update_player_routine_ui()
		return
	var player_id := int(entity_ids_by_role.get("player", -1))
	var player_is_ko: bool = bool(knocked_out_roles.get(player_id, false)) or bool(knocked_out_roles.get("player", false))
	var can_enable: bool = field_mode and not training_fixture_mode and not _load_sync_pending and not player_is_ko
	_player_routine_auto_enabled = behavior_enabled and not slot_id.is_empty() and can_enable
	_player_routine_movement_enabled = movement_enabled and _player_routine_auto_enabled
	if not _player_routine_movement_enabled:
		_clear_player_routine_movement()
	else:
		_player_routine_movement_target_id = -1
		_player_routine_last_navigation_target_id = -1
	_update_player_routine_ui()


func _on_player_growth_control_requested(slot_id: String, stats_enabled: bool, skills_enabled: bool) -> void:
	if core == null or not is_instance_valid(core) or not core.has_method("set_player_growth_automation"):
		return
	if not bool(core.call("select_player_growth_slot", slot_id)):
		core.call("set_player_growth_automation", false, false)
		_update_player_growth_routine_ui()
		return
	var can_enable := field_mode and not training_fixture_mode and not _load_sync_pending
	var stats := stats_enabled and can_enable
	var skills := skills_enabled and can_enable
	if not bool(core.call("set_player_growth_automation", stats, skills)):
		core.call("set_player_growth_automation", false, false)
	_player_growth_ui_signature.clear()
	_update_player_growth_routine_ui()


func _stop_player_routine_runtime() -> void:
	_player_routine_auto_enabled = false
	_player_routine_movement_enabled = false
	_player_routine_manual_suppression_ticks = 0
	_player_manual_movement_active = false
	_clear_player_routine_movement()
	_player_routine_ui_signature.clear()
	_update_player_routine_ui()


func _stop_player_growth_runtime() -> void:
	if core != null and is_instance_valid(core) and core.has_method("stop_player_growth_automation"):
		core.call("stop_player_growth_automation")
	_player_growth_ui_signature.clear()
	_update_player_growth_routine_ui()


func _process_growth_routines() -> int:
	if core == null or not is_instance_valid(core) or not core.has_method("process_growth_routines"):
		return 0
	var applied: Array = core.call("process_growth_routines")
	var applied_any := false
	var applied_count := 0
	for item in applied:
		if not item is Dictionary:
			continue
		var actor_id := int(item.get("actor_id", -1))
		var domain := str(item.get("domain", ""))
		var description := ""
		match str(item.get("kind", "")):
			"allocate_stat":
				var stat_name := _growth_stat_name(str(item.get("stat", "")))
				description = "%sを%d point配分" % [stat_name, int(item.get("count", 0))]
			"learn_skill_node":
				var node_id := str(item.get("node_id", ""))
				description = "%sを習得" % str(_node_display_name(node_id))
		if description.is_empty():
			continue
		applied_any = true
		applied_count += 1
		var subject := "自分" if actor_id == int(entity_ids_by_role.get("player", -1)) else _actor_display_name(actor_id)
		hud.append_message("system", "育成", "%sの自動育成: %s (%s)" % [subject, description, "能力" if domain == "stats" else "スキル"])
	if applied_any:
		_player_growth_ui_signature.clear()
	return applied_count


func _reload_routines_from_pause() -> void:
	if core == null or not is_instance_valid(core) or not core.has_method("reload_routines"):
		hud.set_routine_manager_status("ルーチン管理APIを利用できません。手動操作は引き続き利用できます。")
		return
	var reloaded := bool(core.call("reload_routines"))
	if reloaded:
		var behavior_slots: Array = core.call("player_behavior_slots")
		var growth_slots: Array = core.call("player_growth_slots")
		var behavior_present := _routine_slot_exists(behavior_slots, str(_active_settings.get("player_behavior_slot_id", "")))
		var growth_present := _routine_slot_exists(growth_slots, str(_active_settings.get("player_growth_slot_id", "")))
		if not behavior_present:
			_player_routine_auto_enabled = false
			_player_routine_movement_enabled = false
			_clear_player_routine_movement()
		if not growth_present and core.has_method("stop_player_growth_automation"):
			core.call("stop_player_growth_automation")
		_player_routine_ui_signature.clear()
		_player_growth_ui_signature.clear()
		_update_player_routine_ui()
		_update_player_growth_routine_ui()
	_refresh_routine_manager_status()
	if reloaded:
		hud.set_feedback("ルーチンを再読込しました。ゲーム進行・進行中の戦闘状態は維持されています。")
	else:
		hud.set_feedback("再読込に失敗しました。前の正常版を維持し、手動操作を続けられます。")


func _routine_slot_exists(slots: Array, slot_id: String) -> bool:
	if slot_id.is_empty():
		return true
	for slot in slots:
		if slot is Dictionary and str(slot.get("slot_id", "")) == slot_id:
			return true
	return false


func _refresh_routine_manager_status() -> void:
	if core == null or not is_instance_valid(core) or not core.has_method("routine_manager_status"):
		hud.set_routine_manager_status("組込AIで通常プレイできます。外部routine rootは未設定です。")
		return
	var status: Dictionary = core.call("routine_manager_status")
	var root := str(status.get("root", "未設定"))
	var active := str(status.get("active_revision", ""))
	var source := str(status.get("source_revision", ""))
	var source_error := str(status.get("source_error", ""))
	var last_error := str(status.get("last_error", ""))
	var state_text := "有効" if bool(status.get("ready", false)) else "builtin fallback"
	if not source_error.is_empty():
		state_text = "source不正（active版を維持）: %s" % source_error
	elif not last_error.is_empty():
		state_text += " / %s" % last_error
	var routes_by_kind: Dictionary = {"behavior": PackedStringArray(), "growth": PackedStringArray(), "party": PackedStringArray()}
	for route_value in core.call("routine_manager_list"):
		var kind := str(route_value.get("kind", ""))
		if routes_by_kind.has(kind):
			# PackedStringArray is copied when read from Dictionary; store the append back.
			var route_ids: PackedStringArray = routes_by_kind[kind]
			route_ids.append(str(route_value.get("id", "")))
			routes_by_kind[kind] = route_ids
	var route_summary := " / ".join([
		"behavior [%s]" % ", ".join(routes_by_kind["behavior"]),
		"growth [%s]" % ", ".join(routes_by_kind["growth"]),
		"party [%s]" % ", ".join(routes_by_kind["party"]),
	])
	var summary := "%s\nroot: %s\nsource: %s / active: %s\ninstance %s (behavior %s, growth %s, party %s) / calls %s / quarantine %s\nLua time %sµs / projection %sµs / last instructions %s / memory %s bytes" % [
		state_text,
		root,
		"未検証" if source.is_empty() else source.left(12),
		"未稼働" if active.is_empty() else active.left(12),
		str(status.get("runtime_instances", 0)),
		str(status.get("behavior_instances", 0)),
		str(status.get("growth_instances", 0)),
		str(status.get("party_instances", 0)),
		str(status.get("calls", 0)),
		str(status.get("quarantined_instances", 0)),
		str(status.get("lua_elapsed_micros", 0)),
		str(status.get("projection_micros", 0)),
		str(status.get("instructions_last_tick", 0)),
		str(status.get("memory_bytes", 0)),
	]
	summary += "\nroutes: " + (route_summary if bool(status.get("source_valid", false)) else "source route unavailable")
	var diagnostic := str(status.get("last_diagnostic_error", ""))
	if not diagnostic.is_empty():
		summary += "\nlatest: %s / actor %s / tick %s / %s" % [str(status.get("last_diagnostic_routine", "")), str(status.get("last_diagnostic_actor_id", "")), str(status.get("last_diagnostic_tick", "")), diagnostic]
	hud.set_routine_manager_status(summary)


func _growth_stat_name(stat: String) -> String:
	return {
		"str": "力", "vit": "体力", "agi": "敏捷", "int": "知力",
		"dex": "器用", "luk": "運"
	}.get(stat, stat)


func _update_player_growth_routine_ui() -> void:
	if core == null or not is_instance_valid(core) or not is_instance_valid(hud):
		return
	if not core.has_method("player_growth_slots") or not core.has_method("player_growth_status"):
		return
	var slots: Array = core.call("player_growth_slots")
	var status: Dictionary = core.call("player_growth_status")
	var selected_slot := str(status.get("selected_slot_id", ""))
	var stats_enabled := bool(status.get("stats_enabled", false))
	var skills_enabled := bool(status.get("skills_enabled", false))
	var error_message := str(status.get("error", ""))
	var selected_name := ""
	for slot in slots:
		if slot is Dictionary and str(slot.get("slot_id", "")) == selected_slot:
			selected_name = str(slot.get("display_name", selected_slot))
			break
	var status_text := ""
	if _load_sync_pending:
		status_text = "空間同期中は自動育成を停止します。"
	elif not error_message.is_empty():
		status_text = "自動育成を停止しました: %s" % error_message
	elif selected_slot.is_empty():
		status_text = "プレイヤー自動育成はOFFです。仲間は非戦闘時に未使用能力ptを自動配分し、未定義の技能ptは温存します。"
	elif selected_name.is_empty():
		status_text = "選択slotがmanifestにありません。別slotを選んでください。"
	else:
		status_text = "%s: 能力値 %s / スキル %s。手動操作が優先され、適用は非戦闘時だけです。仲間の技能ptは職業別tree未定義のため温存します。" % [
			selected_name,
			"ON" if stats_enabled else "OFF",
			"ON" if skills_enabled else "OFF"
		]
	var next_state := {
		"slots": slots,
		"selected_slot": selected_slot,
		"stats_enabled": stats_enabled,
		"skills_enabled": skills_enabled,
		"status_text": status_text,
	}
	if next_state != _player_growth_ui_signature:
		hud.set_player_growth_routine_state(slots, selected_slot, stats_enabled, skills_enabled, status_text)
		_player_growth_ui_signature = next_state.duplicate(true)


func _update_player_routine_ui() -> void:
	if core == null or not is_instance_valid(core) or not is_instance_valid(hud):
		return
	if not core.has_method("player_behavior_slots") or not core.has_method("player_routine_status"):
		hud.set_player_routine_indicator(false, "行動ルーチン OFF")
		return
	var slots: Array = core.call("player_behavior_slots")
	var routine_status: Dictionary = core.call("player_routine_status")
	var selected_slot := str(routine_status.get("selected_slot_id", ""))
	var error_message := str(routine_status.get("error", ""))
	if not error_message.is_empty() and _player_routine_auto_enabled:
		_player_routine_auto_enabled = false
		_player_routine_movement_enabled = false
		_clear_player_routine_movement()
	var selected_name := ""
	for slot_value in slots:
		if slot_value is Dictionary and str(slot_value.get("slot_id", "")) == selected_slot:
			selected_name = str(slot_value.get("display_name", selected_slot))
			break
	var status_text := ""
	if _load_sync_pending:
		status_text = _load_sync_error if not _load_sync_error.is_empty() else "空間同期中は行動ルーチンを停止します。"
	elif knocked_out_roles.get("player", false):
		status_text = "KO中は行動ルーチンを停止します。"
	elif not error_message.is_empty():
		status_text = "自動実行を停止しました: %s" % error_message
	elif selected_slot.is_empty():
		status_text = "slotを選ぶと行動ルーチンを利用できます。起動・ロード・新規開始時は自動OFFです。"
	elif selected_name.is_empty():
		status_text = "選択slotが現在のmanifestにありません。別slotを選んでください。"
	elif _player_routine_auto_enabled:
		status_text = "%sを実行中です。%s" % [selected_name, "選択中の交戦対象へ移動します。" if _player_routine_movement_enabled else "移動は手動操作のみです。"]
	else:
		status_text = "%sを選択中です。実行はOFFです。" % selected_name
	var indicator_text := "行動ルーチン ON: %s" % selected_name if _player_routine_auto_enabled and not selected_name.is_empty() else ("行動ルーチン ON" if _player_routine_auto_enabled else "行動ルーチン OFF")
	hud.set_player_routine_indicator(_player_routine_auto_enabled, indicator_text)
	var next_ui_state := {
		"slots": slots,
		"selected_slot": selected_slot,
		"behavior_enabled": _player_routine_auto_enabled,
		"movement_enabled": _player_routine_movement_enabled,
		"status_text": status_text,
	}
	if next_ui_state != _player_routine_ui_signature:
		hud.set_player_routine_state(slots, selected_slot, _player_routine_auto_enabled, _player_routine_movement_enabled, status_text)
		_player_routine_ui_signature = next_ui_state.duplicate(true)


func _set_fresh_campaign_id(target_core: Object) -> bool:
	var campaign_id := Crypto.new().generate_random_bytes(16).hex_encode()
	return campaign_id.length() == 32 and bool(target_core.call("set_campaign_id", campaign_id))


func _advance_sense() -> void:
	if core == null:
		return
	var stage: String = core.call("advance_sense_stage")
	if stage.is_empty():
		hud.set_feedback("感知段階を更新できませんでした。")
		return
	hud.set_feedback("感知を%sへ切り替えました。" % _sense_stage_text(stage))
	_refresh_hud()


func _set_perception_axis(axis: String, tier: String) -> void:
	if core == null:
		return
	if not core.call("set_perception_axis", axis, tier):
		hud.set_feedback("%s感知を変更できませんでした。" % _perception_axis_text(axis))
		return
	hud.clear_combat_feedback_preview()
	hud.set_feedback("%s感知を%sにしました。" % [_perception_axis_text(axis), _perception_tier_text(axis, tier)])
	_refresh_hud()


func _advance_perception_axis(axis: String) -> void:
	if core == null:
		return
	var tier := str(core.call("advance_perception_axis", axis))
	if tier.is_empty():
		hud.set_feedback("%s感知を進められませんでした。" % _perception_axis_text(axis))
		return
	hud.set_feedback("%s感知を%sにしました。" % [_perception_axis_text(axis), _perception_tier_text(axis, tier)])
	_refresh_hud()


func _reset_perception_axis(axis: String) -> void:
	if core == null:
		return
	if not core.call("reset_perception_axis", axis):
		hud.set_feedback("%s感知を初期化できませんでした。" % _perception_axis_text(axis))
		return
	hud.clear_combat_feedback_preview()
	hud.set_feedback("%s感知だけを初期化しました。" % _perception_axis_text(axis))
	_refresh_hud()


func _perception_axis_text(axis: String) -> String:
	match axis:
		"hp": return "生命"
		"mana": return "魔力"
		"statuses": return "状態"
		"threat": return "敵意"
		"telegraph": return "予兆"
		_: return axis


func _perception_tier_text(axis: String, tier: String) -> String:
	if tier in ["none", "untrained"]:
		return "未習得"
	if tier == "life_sense":
		return "生命"
	if tier == "basic":
		return "基本"
	return "精密"


func _sense_stage_text(stage: String) -> String:
	match stage:
		"untrained": return "未習得"
		"life_sense": return "生命感知"
		"precise": return "精密感知"
		_: return stage


func _choose_target(role: String) -> void:
	if not entity_ids_by_role.has(role):
		hud.set_feedback("対象を選択できません。")
		return
	_select_entity(int(entity_ids_by_role[role]))


func _cycle_enemy_target() -> void:
	if core == null:
		return
	var enemy_ids: Array[int] = []
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary and str(entity.get("faction", "")) == "enemy":
			enemy_ids.append(int(entity.get("id", -1)))
	if enemy_ids.is_empty():
		hud.set_feedback("現在選択できる敵がいません。")
		return
	var origin := player.global_position
	enemy_ids.sort_custom(func(left_id: int, right_id: int) -> bool:
		var left_body := actor_nodes_by_id.get(left_id) as Node3D
		var right_body := actor_nodes_by_id.get(right_id) as Node3D
		var left_distance := origin.distance_squared_to(left_body.global_position) if left_body != null else INF
		var right_distance := origin.distance_squared_to(right_body.global_position) if right_body != null else INF
		if not is_equal_approx(left_distance, right_distance):
			return left_distance < right_distance
		return left_id < right_id
	)
	var selected_index := enemy_ids.find(selected_entity_id)
	var next_index := 0 if selected_index < 0 else (selected_index + 1) % enemy_ids.size()
	var target_id := enemy_ids[next_index]
	_select_entity(target_id)
	hud.set_feedback("敵を選択: %s" % _actor_display_name(target_id))


func _actor_display_name(entity_id: int) -> String:
	if core != null:
		var display_name := str(core.call("field_actor_display_name", entity_id))
		if not display_name.is_empty():
			return "%s (#%d)" % [display_name, entity_id]
	return "%s (#%d)" % [_role_text(_role_for_entity_id(entity_id)), entity_id]


func _select_entity(entity_id: int) -> void:
	if core == null:
		return
	for entity in core.call("perception_view").get("entities", []):
		if entity is Dictionary and int(entity.get("id", -1)) == entity_id:
			var previous_selection := selected_entity_id
			selected_entity_id = entity_id
			if previous_selection != selected_entity_id and _player_routine_movement_target_id >= 0:
				_clear_player_routine_movement()
			_refresh_hud()
			return
	hud.set_feedback("その対象は現在選択できません。")
	selected_entity_id = int(entity_ids_by_role.get("player", -1))
	_refresh_hud()


func _pick_entity_from_world(screen_position: Vector2) -> bool:
	if camera == null:
		return false
	var ray_origin := camera.project_ray_origin(screen_position)
	var ray_end := ray_origin + camera.project_ray_normal(screen_position) * 300.0
	var query := PhysicsRayQueryParameters3D.create(ray_origin, ray_end)
	query.collision_mask = 3
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return false
	var collider := hit.get("collider") as Node
	while collider != null and collider != self:
		if collider.has_meta("entity_id"):
			_select_entity(int(collider.get_meta("entity_id")))
			return true
		collider = collider.get_parent()
	return false


func _ground_position_query(screen_position: Vector2) -> Dictionary:
	if camera == null or player == null:
		return {}
	var ray_origin := camera.project_ray_origin(screen_position)
	var ray_end := ray_origin + camera.project_ray_normal(screen_position) * 300.0
	var query := PhysicsRayQueryParameters3D.create(ray_origin, ray_end)
	query.collision_mask = 1
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return {}
	var collider := hit.get("collider") as Node3D
	var position: Vector3 = hit.get("position", Vector3.ZERO)
	var valid_ground := collider != null and collider.is_in_group("ground_surface")
	var line_of_sight := 2
	if valid_ground:
		line_of_sight = _ground_line_of_sight(position, collider)
	return {"position": position, "valid_ground": valid_ground, "line_of_sight": line_of_sight}


func _ground_line_of_sight(position: Vector3, ground: Node3D) -> int:
	var los_query := PhysicsRayQueryParameters3D.create(
		player.global_position + Vector3.UP,
		position + Vector3.UP * 0.12
	)
	los_query.collision_mask = 1
	los_query.exclude = [player.get_rid(), ground.get_rid()]
	return 0 if get_world_3d().direct_space_state.intersect_ray(los_query).is_empty() else 1


func _collect_ground_position_candidates(actor_id: int) -> void:
	if player == null or core == null:
		return
	var space := get_world_3d().direct_space_state
	for index in range(12):
		var angle := TAU * float(index) / 12.0
		var horizontal := Vector3(cos(angle), 0.0, sin(angle)) * 5.0
		var probe := player.global_position + horizontal
		var ray := PhysicsRayQueryParameters3D.create(probe + Vector3.UP * 12.0, probe - Vector3.UP * 12.0)
		ray.collision_mask = 1
		var hit := space.intersect_ray(ray)
		if hit.is_empty():
			continue
		var ground := hit.get("collider") as Node3D
		if ground == null or not ground.is_in_group("ground_surface"):
			continue
		var position: Vector3 = hit.get("position", probe)
		core.call(
			"set_ground_position_result",
			actor_id,
			position.x,
			position.y,
			position.z,
			true,
			_ground_line_of_sight(position, ground)
		)


func _collect_player_terrain_attributes() -> void:
	if player == null or core == null or not core.has_method("set_terrain_attributes_result"):
		return
	var player_id := int(entity_ids_by_role.get("player", -1))
	if player_id < 0:
		return
	var position := player.global_position
	var ray := PhysicsRayQueryParameters3D.create(
		position + Vector3.UP * 2.0,
		position - Vector3.UP * 2.0
	)
	ray.collision_mask = 1
	ray.collide_with_areas = true
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	if hit.is_empty():
		return
	var terrain := hit.get("collider") as Node3D
	var water := terrain != null and terrain.is_in_group("water_terrain")
	core.call(
		"set_terrain_attributes_result",
		player_id,
		position.x,
		position.y,
		position.z,
		water
	)


func _submit_ground_target(screen_position: Vector2) -> void:
	var query := _ground_position_query(screen_position)
	if query.is_empty():
		hud.set_feedback("設置できる地面を選んでください。")
		return
	var actor_id := int(entity_ids_by_role.get("player", -1))
	if actor_id < 0:
		hud.set_feedback("プレイヤーactorを取得できません。")
		return
	var position: Vector3 = query["position"]
	var queued := false
	if pending_ground_skill_id == "al_warp":
		var destination_name := "memo" if pending_warp_destination.begins_with("memo_") else "save_point"
		var memo_slot := int(pending_warp_destination.trim_prefix("memo_")) if destination_name == "memo" else -1
		queued = core.call(
			"queue_warp_portal",
			actor_id,
			pending_warp_rank,
			destination_name,
			memo_slot,
			position.x,
			position.y,
			position.z,
			bool(query["valid_ground"]),
			int(query["line_of_sight"])
		)
	elif pending_ground_skill_rank > 0:
		queued = core.call(
			"queue_skill_at_ground_rank",
			actor_id,
			pending_ground_skill_id,
			pending_ground_skill_rank,
			position.x,
			position.y,
			position.z,
			bool(query["valid_ground"]),
			int(query["line_of_sight"])
		)
	else:
		queued = core.call(
			"queue_skill_at_ground",
			actor_id,
			pending_ground_skill_id,
			position.x,
			position.y,
			position.z,
			bool(query["valid_ground"]),
			int(query["line_of_sight"])
		)
	if queued:
		if pending_ground_skill_id == "al_warp":
			active_warp_cast_ground_position = position
			active_warp_cast_ground_position_valid = true
		hud.set_feedback("ワープポータルを設置位置 (%.1f, %.1f) へ要求しました。" % [position.x, position.z] if pending_ground_skill_id == "al_warp" else "ニューマの設置位置を要求しました。")
		_cancel_ground_targeting(false)
	else:
		hud.set_feedback("設置要求を受け付けられません: %s" % str(core.call("last_error")))


func _refresh_active_warp_cast_ground_query() -> void:
	if not active_warp_cast_ground_position_valid or core == null or player == null:
		return
	var player_id := int(entity_ids_by_role.get("player", -1))
	if player_id < 0:
		return
	var cast: Dictionary = core.call("combat_status", player_id).get("cast", {})
	if str(cast.get("skill_id", "")) != "al_warp":
		return
	var position := active_warp_cast_ground_position
	var space := get_world_3d().direct_space_state
	var ray := PhysicsRayQueryParameters3D.create(
		position + Vector3.UP * 12.0,
		position - Vector3.UP * 12.0
	)
	ray.collision_mask = 1
	var hit := space.intersect_ray(ray)
	var ground := hit.get("collider") as Node3D if not hit.is_empty() else null
	var hit_position: Vector3 = hit.get("position", Vector3.ZERO)
	var valid_ground := ground != null and ground.is_in_group("ground_surface") and absf(hit_position.y - position.y) <= 0.25
	var line_of_sight := _ground_line_of_sight(position, ground) if valid_ground else 2
	core.call(
		"set_ground_position_result",
		player_id,
		position.x,
		position.y,
		position.z,
		valid_ground,
		line_of_sight
	)


func _clear_finished_warp_cast_ground_position() -> void:
	if not active_warp_cast_ground_position_valid or core == null:
		return
	var player_id := int(entity_ids_by_role.get("player", -1))
	if player_id < 0:
		active_warp_cast_ground_position_valid = false
		return
	var cast: Dictionary = core.call("combat_status", player_id).get("cast", {})
	if str(cast.get("skill_id", "")) != "al_warp":
		active_warp_cast_ground_position_valid = false


func _cancel_ground_targeting(show_feedback := true) -> void:
	pending_ground_skill_id = ""
	pending_ground_skill_rank = 0
	pending_warp_rank = 0
	pending_warp_destination = ""
	if is_instance_valid(ground_range_preview):
		ground_range_preview.visible = false
	if is_instance_valid(ground_footprint_preview):
		ground_footprint_preview.visible = false
	if show_feedback:
		hud.set_feedback("地面指定をキャンセルしました。")


func _update_ground_target_preview(screen_position: Vector2) -> void:
	if not is_instance_valid(ground_range_preview):
		var range_mesh := CylinderMesh.new()
		range_mesh.top_radius = 9.0
		range_mesh.bottom_radius = 9.0
		range_mesh.height = 0.025
		range_mesh.radial_segments = 64
		ground_range_preview = MeshInstance3D.new()
		ground_range_preview.name = "GroundRangePreview"
		ground_range_preview.mesh = range_mesh
		ground_range_preview.material_override = _ground_preview_material(Color(0.2, 0.85, 1.0, 0.11))
		add_child(ground_range_preview)
	var player_id := int(entity_ids_by_role.get("player", -1))
	if player_id >= 0 and actor_nodes_by_id.has(player_id):
		var owner := actor_nodes_by_id[player_id] as Node3D
		ground_range_preview.global_position = owner.global_position + Vector3.UP * 0.05
	ground_range_preview.visible = true
	if not is_instance_valid(ground_footprint_preview):
		var footprint_mesh := BoxMesh.new()
		footprint_mesh.size = Vector3(3.0, 0.03, 3.0)
		ground_footprint_preview = MeshInstance3D.new()
		ground_footprint_preview.name = "GroundFootprintPreview"
		ground_footprint_preview.mesh = footprint_mesh
		ground_footprint_preview.material_override = _ground_preview_material(Color(0.18, 0.78, 1.0, 0.3))
		add_child(ground_footprint_preview)
	var query := _ground_position_query(screen_position)
	if query.is_empty():
		ground_footprint_preview.visible = false
		return
	var position: Vector3 = query["position"]
	ground_footprint_preview.global_position = position + Vector3.UP * 0.035
	ground_footprint_preview.visible = true
	(ground_footprint_preview.material_override as StandardMaterial3D).albedo_color = Color(0.18, 0.78, 1.0, 0.3) if bool(query["valid_ground"]) and int(query["line_of_sight"]) == 0 else Color(1.0, 0.25, 0.2, 0.32)


func _ground_preview_material(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.no_depth_test = true
	return material


func _sync_ground_units() -> void:
	if core == null:
		return
	var live_ids: Dictionary = {}
	for unit in core.call("ground_unit_projections"):
		if not unit is Dictionary:
			continue
		var unit_id := int(unit.get("id", -1))
		if unit_id < 0:
			continue
		live_ids[unit_id] = true
		var node := ground_unit_nodes.get(unit_id) as MeshInstance3D
		if not is_instance_valid(node):
			var box := BoxMesh.new()
			box.size = Vector3((int(unit.get("layout", 1)) * 2 + 1), 0.025, (int(unit.get("layout", 1)) * 2 + 1))
			node = MeshInstance3D.new()
			node.name = "GroundUnit_%d" % unit_id
			node.mesh = box
			node.material_override = _ground_preview_material(Color(0.12, 0.72, 1.0, 0.22))
			add_child(node)
			ground_unit_nodes[unit_id] = node
		node.global_position = Vector3(float(unit.get("x", 0.0)), float(unit.get("y", 0.0)) + 0.045, float(unit.get("z", 0.0)))
		var portal: Dictionary = unit.get("warp_portal", {})
		var state_label := node.get_node_or_null("PortalState") as Label3D
		if not portal.is_empty():
			if state_label == null:
				state_label = Label3D.new()
				state_label.name = "PortalState"
				state_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
				state_label.no_depth_test = true
				state_label.font_size = 28
				state_label.outline_size = 5
				node.add_child(state_label)
			state_label.visible = true
			state_label.text = ("PORTAL OPEN · %d" % int(portal.get("remaining_entries", 0))) if bool(portal.get("active", false)) else "PORTAL WAIT"
			state_label.position = Vector3.UP * 0.42
			var material := node.material_override as StandardMaterial3D
			material.albedo_color = Color(0.15, 0.9, 0.72, 0.42) if bool(portal.get("active", false)) else Color(1.0, 0.68, 0.12, 0.38)
		else:
			if state_label != null:
				state_label.visible = false
			(node.material_override as StandardMaterial3D).albedo_color = Color(0.12, 0.72, 1.0, 0.22)
	for unit_id in ground_unit_nodes.keys():
		if not live_ids.has(unit_id):
			var stale := ground_unit_nodes[unit_id] as Node
			if is_instance_valid(stale):
				stale.queue_free()
			ground_unit_nodes.erase(unit_id)


func _heal_selected() -> void: _submit_skill("al_heal", 1)


func _submit_skill(skill_id: String, requested_rank: int = 0) -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	var presentation: Dictionary = hud.skill_presentation(skill_id)
	if presentation.is_empty():
		hud.set_feedback("このスキルは現在のcontentにありません。")
		return
	var transfer: Dictionary = presentation.get("world_transfer", {})
	if str(transfer.get("kind", "")) == "teleport":
		_open_teleport_menu(presentation, requested_rank)
		return
	if str(transfer.get("kind", "")) == "warp_portal":
		if requested_rank > 0:
			_open_warp_destination_menu(presentation, requested_rank)
		else:
			_open_warp_rank_menu(presentation)
		return
	if str(presentation.get("target_rule", "")) == "ground_position":
		pending_ground_skill_id = skill_id
		pending_ground_skill_rank = requested_rank
		hud.set_feedback("設置位置をクリックしてください（Escでキャンセル）。")
		_update_ground_target_preview(get_viewport().get_mouse_position())
		return
	var player_id := int(entity_ids_by_role["player"])
	var target_id := player_id if str(presentation.get("target_rule", "")) == "self_only" else selected_entity_id
	if target_id < 0:
		hud.set_feedback("対象を選択してください。")
		return
	var queued: bool = core.call("queue_skill_at_rank", player_id, target_id, skill_id, requested_rank) if requested_rank > 0 else core.call("queue_skill", player_id, target_id, skill_id)
	if queued:
		hud.set_feedback("%sへ%sを要求しました。" % [
			"自分" if target_id == player_id else _actor_display_name(target_id),
			str(presentation.get("display_name", skill_id)),
		])
	else:
		hud.set_feedback("スキル要求を受け付けられませんでした。")


func _create_teleport_menu() -> void:
	teleport_menu = PopupMenu.new()
	teleport_menu.name = "TeleportDestinationMenu"
	teleport_menu.id_pressed.connect(_on_teleport_destination_selected)
	add_child(teleport_menu)


func _create_warp_menus() -> void:
	warp_rank_menu = PopupMenu.new()
	warp_rank_menu.name = "WarpPortalRankMenu"
	warp_rank_menu.id_pressed.connect(_on_warp_rank_selected)
	add_child(warp_rank_menu)
	warp_destination_menu = PopupMenu.new()
	warp_destination_menu.name = "WarpPortalDestinationMenu"
	warp_destination_menu.id_pressed.connect(_on_warp_destination_selected)
	add_child(warp_destination_menu)


func _open_warp_rank_menu(presentation: Dictionary) -> void:
	var state: Dictionary = core.call("world_transfer_state")
	if bool(state.get("no_warp", false)):
		hud.set_feedback("このmapではワープポータルを使えません。")
		return
	var learned_rank := int(presentation.get("learned_rank", 0))
	var maximum_rank := int(presentation.get("max_rank", 0))
	var available_rank := maximum_rank if bool(presentation.get("practice_fixture", false)) else learned_rank
	if available_rank < 1 or maximum_rank < 1:
		hud.set_feedback("ワープポータルの習得ランクがありません。")
		return
	warp_rank_menu.clear()
	for rank in range(1, mini(available_rank, maximum_rank) + 1):
		var parameters: Dictionary = presentation.get("rank_parameters", [])[rank - 1]
		var duration_seconds := float(parameters.get("effect_duration_ticks", 0)) / 20.0
		warp_rank_menu.add_item("rank %d / SP %d / %.0f秒" % [rank, int(parameters.get("mana_cost", 0)), duration_seconds], rank)
	var mouse_position := Vector2i(get_viewport().get_mouse_position())
	warp_rank_menu.popup(Rect2i(mouse_position, Vector2i.ONE))


func _on_warp_rank_selected(rank: int) -> void:
	var presentation: Dictionary = hud.skill_presentation("al_warp")
	_open_warp_destination_menu(presentation, rank)


func _open_warp_destination_menu(presentation: Dictionary, rank: int) -> void:
	var state: Dictionary = core.call("world_transfer_state")
	if bool(state.get("no_warp", false)):
		hud.set_feedback("このmapではワープポータルを使えません。")
		return
	var available_rank := int(presentation.get("max_rank", 0)) if bool(presentation.get("practice_fixture", false)) else int(presentation.get("learned_rank", 0))
	if rank < 1 or rank > available_rank:
		hud.set_feedback("ワープポータルrankが習得範囲外です。")
		return
	var map_id := str(state.get("map_id", ""))
	var transfer: Dictionary = presentation.get("world_transfer", {})
	var options: PackedStringArray = transfer.get("rank_%d_destinations" % rank, PackedStringArray())
	var save_point: Dictionary = state.get("save_point", {})
	var memos: Array = state.get("memo_points", [])
	warp_destination_menu.clear()
	pending_warp_rank = rank
	for option in options:
		var label := ""
		if option == "save_point":
			if save_point.is_empty() or str(save_point.get("map_id", "")) != map_id:
				continue
			label = "savepointへ"
		else:
			var slot := int(str(option).trim_prefix("memo_"))
			var memo: Dictionary = {}
			for candidate in memos:
				if candidate is Dictionary and int(candidate.get("slot", -1)) == slot:
					memo = candidate
					break
			if memo.is_empty() or str(memo.get("map_id", "")) != map_id:
				continue
			label = "memo %dへ" % (slot + 1)
		warp_destination_menu.add_item(label)
		warp_destination_menu.set_item_metadata(warp_destination_menu.item_count - 1, option)
	if warp_destination_menu.item_count == 0:
		hud.set_feedback("このsceneで使えるsavepoint/memoがありません。")
		return
	var mouse_position := Vector2i(get_viewport().get_mouse_position())
	warp_destination_menu.popup(Rect2i(mouse_position, Vector2i.ONE))


func _on_warp_destination_selected(item_id: int) -> void:
	if item_id < 0 or item_id >= warp_destination_menu.item_count:
		return
	pending_warp_destination = str(warp_destination_menu.get_item_metadata(item_id))
	pending_ground_skill_id = "al_warp"
	pending_ground_skill_rank = pending_warp_rank
	hud.set_feedback("転送先を選択しました。次に地面をクリックしてください（Escでキャンセル）。")
	_update_ground_target_preview(get_viewport().get_mouse_position())


func _register_warp_memo() -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	if bool(core.call("queue_register_warp_memo", int(entity_ids_by_role["player"]))):
		hud.set_feedback("現在位置のワープmemo登録を要求しました。")
	else:
		hud.set_feedback(_core_feedback("ワープmemo登録を受け付けられませんでした。"))


func _open_teleport_menu(presentation: Dictionary, requested_rank: int) -> void:
	var state: Dictionary = core.call("world_transfer_state")
	if bool(state.get("no_teleport", false)):
		hud.set_feedback("このmapではTeleportを使えません。")
		return
	var rank := requested_rank if requested_rank > 0 else int(presentation.get("selected_rank", 1))
	var transfer: Dictionary = presentation.get("world_transfer", {})
	var options: PackedStringArray = transfer.get("rank_1_destinations", PackedStringArray())
	if rank >= 2:
		options = transfer.get("rank_2_destinations", options)
	if rank < 1 or rank > int(presentation.get("max_rank", 1)):
		hud.set_feedback("Teleport rankが不正です。")
		return
	teleport_menu.clear()
	pending_teleport_rank = rank
	var save_point: Dictionary = state.get("save_point", {})
	for option in options:
		if option == "save_point" and save_point.is_empty():
			continue
		teleport_menu.add_item("ランダム移動" if option == "random" else "savepointへ戻る")
		teleport_menu.set_item_metadata(teleport_menu.item_count - 1, option)
	if teleport_menu.item_count == 0:
		hud.set_feedback("利用できる転送先がありません。")
		return
	var mouse_position := Vector2i(get_viewport().get_mouse_position())
	teleport_menu.popup(Rect2i(mouse_position, Vector2i.ONE))


func _on_teleport_destination_selected(item_id: int) -> void:
	if core == null or item_id < 0 or item_id >= teleport_menu.item_count:
		return
	var destination := str(teleport_menu.get_item_metadata(item_id))
	var state: Dictionary = core.call("world_transfer_state")
	var map_id := str(state.get("map_id", ""))
	if map_id.is_empty() or not entity_ids_by_role.has("player"):
		hud.set_feedback("現在mapを確認できません。")
		return
	var candidates := _teleport_random_candidates(player) if destination == "random" else PackedVector3Array()
	var save_point_clear := false
	if destination == "save_point":
		var save_point: Dictionary = state.get("save_point", {})
		if not save_point.is_empty() and str(save_point.get("map_id", "")) == map_id:
			var position := Vector3(float(save_point.get("x", 0.0)), float(save_point.get("y", 0.0)), float(save_point.get("z", 0.0)))
			save_point_clear = _teleport_position_is_clear(player, position)
	var queued: bool = core.call(
		"queue_teleport",
		int(entity_ids_by_role["player"]),
		pending_teleport_rank,
		destination,
		map_id,
		candidates,
		save_point_clear
	)
	if queued:
		hud.set_feedback("Teleport rank%dの%sを要求しました。" % [pending_teleport_rank, "ランダム移動" if destination == "random" else "savepoint移動"])
	else:
		hud.set_feedback(_core_feedback("Teleport要求を受け付けられませんでした。"))


func _teleport_random_candidates(body: CharacterBody3D) -> PackedVector3Array:
	var candidates := PackedVector3Array()
	if not is_instance_valid(navigation_region) or not is_instance_valid(body):
		return candidates
	var navigation_map := get_world_3d().navigation_map
	if not navigation_map.is_valid():
		return candidates
	for _attempt in 48:
		var position := NavigationServer3D.map_get_random_point(navigation_map, navigation_region.navigation_layers, true)
		if _teleport_position_is_clear(body, position):
			candidates.append(position)
	return candidates


func _teleport_position_is_clear(body: CharacterBody3D, position: Vector3) -> bool:
	var collision := body.get_node_or_null("CollisionShape3D") as CollisionShape3D
	if collision == null or collision.shape == null:
		return false
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = collision.shape
	var offset := collision.global_position - body.global_position
	query.transform = Transform3D(collision.global_basis, position + offset + Vector3.UP * 0.04)
	query.collision_mask = body.collision_mask
	query.exclude = [body.get_rid()]
	query.margin = 0.02
	return get_world_3d().direct_space_state.intersect_shape(query, 1).is_empty()


func _select_skill_rank(skill_id: String, rank: int) -> void:
	if core == null:
		return
	if core.call("select_skill_rank", skill_id, rank):
		hud.set_feedback("%sの使用ランクを%dにしました。" % [skill_id, rank])
	else:
		hud.set_feedback(_core_feedback("使用ランクを変更できませんでした。"))
	_refresh_hud()


func _cancel_cast() -> void:
	if core == null or not entity_ids_by_role.has("player"):
		return
	if core.call("queue_cancel_cast", int(entity_ids_by_role["player"])):
		hud.set_feedback("詠唱中断を要求しました。")


func _damage_ally() -> void:
	if core != null and core.call("queue_practice_damage"):
		hud.set_feedback("訓練ダメージを要求しました。")


func _poison_ally() -> void:
	if core != null and core.call("queue_practice_poison"):
		hud.set_feedback("Tankへ訓練用の毒を要求しました。")


func _reset_training() -> void:
	if core == null:
		return
	if not core.call("reset_training"):
		hud.set_feedback(_core_feedback("森林フィールドでは練習リセットを使えません。"))
		return
	_movement_cadence_combat_active = false
	_clear_combat_presentations()
	hud.clear_combat_log()
	hud.clear_messages()
	hud.clear_combat_feedback_preview()
	_clear_floating_numbers()
	_clear_telegraphs()
	last_perception_tiers = core.call("perception_tiers")
	for role in DEMO_ROLES:
		var body := party_nodes[role] as CharacterBody3D
		body.global_position = DEMO_SPAWN_POSITIONS[role]
		body.velocity = Vector3.ZERO
		var agent := body.get_node_or_null("NavigationAgent3D") as NavigationAgent3D
		if agent != null:
			agent.target_position = body.global_position
	last_follow_targets.clear()
	last_follow_target_frames.clear()
	last_movement_signatures.clear()
	force_next_target_update.clear()
	target_update_counts = {"tank": 0, "melee_dps": 0, "magic_dps": 0, "training_enemy": 0}
	follower_status = {"tank": "waiting", "melee_dps": "waiting", "magic_dps": "waiting", "training_enemy": "idle"}
	knocked_out_roles.clear()
	combat_frame_accumulator = 0
	if not _commit_demo_positions():
		return
	_refresh_telegraphs()
	selected_entity_id = int(entity_ids_by_role.get("tank", -1))
	hud.set_feedback("練習状態を初期化しました。")
	_refresh_hud()


func _start_combat_session() -> void:
	if core == null:
		return
	if training_fixture_mode:
		var selected_is_knocked_out_ally := false
		for entity in core.call("perception_view").get("entities", []):
			if entity is Dictionary and int(entity.get("id", -1)) == selected_entity_id:
				selected_is_knocked_out_ally = str(entity.get("faction", "")) == "ally" and not bool(entity.get("alive", true))
				break
		if not selected_is_knocked_out_ally:
			selected_entity_id = int(entity_ids_by_role.get("training_enemy", -1))
	if selected_entity_id < 0:
		hud.set_feedback("敵を選択してください。Eで近い敵から順に選択できます。")
		return
	if core.call("attack_selected_enemy", selected_entity_id):
		_movement_cadence_combat_active = bool(core.call("combat_session_summary").get("active", false))
		hud.set_feedback("戦闘を開始しました。")
	else:
		hud.set_feedback(_core_feedback("戦闘を開始できませんでした。"))
	_refresh_hud()


func _rechallenge_boss() -> void:
	if core == null:
		return
	if not _refresh_field_spawn_candidates(true):
		return
	var actor_id := int(core.call("rechallenge_boss", "forest_guardian"))
	if actor_id < 0:
		hud.set_feedback(_core_feedback("守護者を再配置できませんでした。"))
		return
	_apply_field_lifecycle_events()
	selected_entity_id = actor_id
	_refresh_hud()
	hud.set_feedback("守護者を初期状態で再配置しました。F5で交戦を始めます。")


func _allocate_progression_stat(stat: String, count: int) -> void:
	if core == null:
		return
	if core.call("allocate_progression_stat", stat, count):
		hud.set_feedback("能力値を配分しました。")
	else:
		hud.set_feedback(_core_feedback("能力値を配分できませんでした。"))
	_refresh_hud()


func _change_player_job_to_priest() -> void:
	if core == null:
		return
	if core.call("change_player_job_to_priest"):
		hud.set_feedback("プリーストに転職しました。")
	else:
		hud.set_feedback(_core_feedback("転職できませんでした。"))
	_refresh_hud()


func _learn_skill_node(node_id: String) -> void:
	if core == null:
		return
	if core.call("learn_skill_node", node_id):
		hud.set_feedback("%sを習得しました。" % str(_node_display_name(node_id)))
	else:
		hud.set_feedback(_core_feedback("スキルを習得できませんでした。"))
	_refresh_hud()


func _node_display_name(node_id: String) -> String:
	var tree: Dictionary = core.call("player_skill_tree")
	for branch in tree.get("branches", []):
		if not branch is Dictionary:
			continue
		for node in branch.get("nodes", []):
			if node is Dictionary and str(node.get("id", "")) == node_id:
				return str(node.get("display_name", node_id))
	return node_id


func _use_item(item_id: String) -> void:
	if core == null:
		return
	if core.call("queue_item", item_id):
		hud.set_feedback("%sの使用を要求しました。" % _item_display_name(item_id))
	else:
		hud.set_feedback(_core_feedback("アイテムを使用できませんでした。"))


func _buy_shop_item(shop_id: String, item_id: String, quantity: int) -> void:
	if core == null:
		return
	if core.call("buy_item", shop_id, item_id, quantity):
		hud.set_feedback("%sを購入しました。" % _item_display_name(item_id))
	else:
		hud.set_feedback(_core_feedback("購入できませんでした。"))
	_refresh_hud()


func _sell_stack_item(shop_id: String, item_id: String, quantity: int) -> void:
	if core == null:
		return
	if core.call("sell_stack_item", shop_id, item_id, quantity):
		hud.set_feedback("%sを%d個売却しました。" % [_item_display_name(item_id), quantity])
	else:
		hud.set_feedback(_core_feedback("素材・薬を売却できませんでした。"))
	_refresh_hud()


func _sell_equipment_instance(shop_id: String, item_id: String, instance_id: int) -> void:
	if core == null:
		return
	if core.call("sell_equipment_instance", shop_id, item_id, instance_id):
		hud.set_feedback("%sを売却しました。" % _item_display_name(item_id))
	else:
		hud.set_feedback(_core_feedback("装備を売却できませんでした。"))
	_refresh_hud()


func _equip_item(instance_id: int) -> void:
	if core == null:
		return
	if core.call("equip_item", instance_id):
		hud.set_feedback("装備しました。感知と能力の投影を更新しました。")
	else:
		hud.set_feedback(_core_feedback("装備できませんでした。"))
	_refresh_hud()


func _unequip_item(slot: String) -> void:
	if core == null:
		return
	if core.call("unequip_item", slot):
		hud.set_feedback("装備を外しました。感知と能力の投影を更新しました。")
	else:
		hud.set_feedback(_core_feedback("装備を外せませんでした。"))
	_refresh_hud()


func _item_display_name(item_id: String) -> String:
	for item in core.call("player_progression").get("items", []):
		if item is Dictionary and str(item.get("id", "")) == item_id:
			return str(item.get("display_name", item_id))
	for shop in core.call("shop_view"):
		if not shop is Dictionary:
			continue
		for item in shop.get("listings", []):
			if item is Dictionary and str(item.get("id", "")) == item_id:
				return str(item.get("display_name", item_id))
	return item_id


func _retreat_combat_session() -> void:
	if core == null:
		return
	if core.call("request_combat_retreat"):
		hud.set_feedback("撤退を要求しました。")
		_refresh_telegraphs()
	else:
		hud.set_feedback(_core_feedback("撤退を受け付けられませんでした。"))
	_refresh_hud()


func _core_feedback(fallback: String) -> String:
	var reason := str(core.call("last_error"))
	return reason if not reason.is_empty() else fallback


func _refresh_hud() -> void:
	if core == null:
		return
	var view: Dictionary = core.call("perception_view")
	var current_tiers: Dictionary = view.get("perception_tiers", {})
	if not last_perception_tiers.is_empty() and _perception_tiers_were_lowered(last_perception_tiers, current_tiers):
		_clear_combat_presentations()
		hud.clear_combat_log()
		hud.clear_messages()
		hud.clear_combat_feedback_preview()
		_clear_floating_numbers()
		_refresh_telegraphs()
	last_perception_tiers = current_tiers.duplicate(true)
	var entities: Array = view.get("entities", [])
	knocked_out_roles.clear()
	var entity_ids: Dictionary = {}
	for value in entities:
		if not value is Dictionary:
			continue
		var entity_id := int(value.get("id", -1))
		entity_ids[entity_id] = true
		var role: String = value.get("role", "")
		var is_alive: bool = value.get("alive", true)
		if not is_alive:
			knocked_out_roles[entity_id] = true
			if entity_ids_by_role.get(role, -1) == entity_id:
				knocked_out_roles[role] = true
		_update_knockout_actor_visual(entity_id, not is_alive)
	if not entity_ids.has(selected_entity_id):
		selected_entity_id = int(entity_ids_by_role.get("player", -1))
	if not entity_ids.has(selected_entity_id):
		selected_entity_id = -1
	for ring_id in selection_ring_nodes:
		(selection_ring_nodes[ring_id] as MeshInstance3D).visible = int(ring_id) == selected_entity_id
	var session: Dictionary = core.call("combat_session_summary")
	var report: Dictionary = core.call("combat_report")
	var party: Dictionary = core.call("party_state")
	var player_id := int(entity_ids_by_role.get("player", -1))
	var combat_status: Dictionary = core.call("combat_status", player_id) if player_id >= 0 else {}
	hud.apply_view(view, selected_entity_id, session, report, party, combat_status, int(core.call("current_tick")))
	var progression: Dictionary = core.call("player_progression")
	progression["job_change_status"] = core.call("player_job_change_status")
	hud.apply_progression_view(progression)
	hud.sync_skill_presentations(core.call("skill_presentations"))
	hud.apply_skill_tree_view(core.call("player_skill_tree"), current_tiers)
	hud.apply_shop_view(core.call("shop_view"))
	hud.set_boss_rechallenge_available(bool(core.call("can_rechallenge_boss", "forest_guardian")))
	_refresh_camp_recovery_state()
	_update_save_controls()
	_refresh_npc_ai()
	_update_player_routine_ui()


func _refresh_camp_recovery_state() -> void:
	if core == null or not is_instance_valid(hud):
		return
	var available := not _load_sync_pending and bool(core.call("camp_recovery_available"))
	var reason := ""
	if _load_sync_pending:
		reason = _load_sync_error if not _load_sync_error.is_empty() else "空間同期中は救援帰還を利用できません。"
	else:
		reason = str(core.call("camp_recovery_reason"))
	hud.set_camp_recovery_state(available, reason)


func _perception_tiers_were_lowered(previous: Dictionary, current: Dictionary) -> bool:
	for axis in ["hp", "mana", "statuses", "threat", "telegraph"]:
		var old_tier := str(previous.get(axis, "untrained" if axis == "hp" else "none"))
		var new_tier := str(current.get(axis, "untrained" if axis == "hp" else "none"))
		if _perception_tier_rank(axis, new_tier) < _perception_tier_rank(axis, old_tier):
			return true
	return false


func _perception_tier_rank(axis: String, tier: String) -> int:
	match tier:
		"life_sense", "basic": return 1
		"precise": return 2
		_: return 0


func _refresh_npc_ai() -> void:
	if core == null or not hud.is_practice_open():
		return
	var actions: Array = core.call("npc_actions")
	hud.apply_diagnostics(actions, int(core.call("current_tick")))


func _apply_party_order(order: String) -> void:
	if core == null:
		return
	var previous_party_state: Dictionary = core.call("party_state")
	var target_id := selected_entity_id if order == "attack" else -1
	if order == "attack" and (target_id < 0 or _role_for_entity_id(target_id) != "enemy" and not training_fixture_mode):
		hud.set_feedback("攻撃指示には選択中の敵が必要です。")
		return
	if not core.call("set_party_order", order, target_id):
		hud.set_feedback(_core_feedback("その指示は現在受け付けられません。"))
	else:
		var current_party_state: Dictionary = core.call("party_state")
		_movement_cadence_combat_active = bool(core.call("combat_session_summary").get("active", false))
		if str(previous_party_state.get("order", "")) != str(current_party_state.get("order", "")) \
			or int(previous_party_state.get("target_id", -1)) != int(current_party_state.get("target_id", -1)):
			_queue_party_route_refresh()
		hud.set_feedback("指示を%sにしました。" % _order_name(order))
	_refresh_hud()


func _queue_party_route_refresh() -> void:
	for role in PARTY_ROLES:
		if role == "player":
			continue
		var actor_id := int(entity_ids_by_role.get(role, -1))
		if actor_id >= 0:
			force_next_target_update[actor_id] = true


func _order_follow() -> void: _apply_party_order("follow")
func _order_wait() -> void: _apply_party_order("wait")
func _order_gather() -> void: _apply_party_order("gather")
func _order_rest() -> void: _apply_party_order("rest")


func _return_party_to_camp() -> void:
	if core == null:
		return
	if _load_sync_pending:
		hud.set_feedback("空間同期の復旧中です。保存済みfieldの読込または新規開始から復旧してください。")
		_update_save_controls()
		return
	var recovery: Dictionary = core.call("return_party_to_camp")
	if recovery.is_empty():
		hud.set_feedback(_core_feedback("camp救援を受け付けられませんでした。"))
		_refresh_hud()
		return
	_stop_player_routine_runtime()
	_stop_player_growth_runtime()
	_clear_combat_presentations()
	_clear_floating_numbers()
	if not _sync_core_roster(true):
		_load_sync_pending = true
		_load_sync_error = "camp救援後のactor同期に失敗しました。読込または新規開始で復旧できます。"
		hud.set_feedback("camp救援後の空間同期に失敗したため停止中です。")
		_update_save_controls()
		_refresh_camp_recovery_state()
		return
	_sync_camera_to_player()
	_clear_telegraphs()
	hud.clear_combat_feedback_preview()
	hud.set_feedback(
		"安全なcampへ帰還しました。KO %d人をHP1/MP0で復帰し、所持品と成長を保持しました。Rest Bで回復できます。"
		% int(recovery.get("revived_members", 0))
	)
	_refresh_hud()


func _set_camp_mode() -> void:
	_apply_hunting_mode("camp")


func _set_mobile_mode() -> void:
	_apply_hunting_mode("move_with_player")


func _apply_hunting_mode(mode: String) -> void:
	if core == null:
		return
	var previous_mode := str(core.call("party_state").get("hunting_mode", ""))
	if core.call("set_party_hunting_mode", mode):
		if previous_mode != mode:
			_queue_party_route_refresh()
		hud.set_feedback("狩りモードを%sにしました。" % ("定点" if mode == "camp" else "移動"))
	else:
		hud.set_feedback(_core_feedback("狩りモードを変更できませんでした。"))
	_refresh_hud()


func _toggle_autonomous_hunting() -> void:
	if core == null:
		return
	var party: Dictionary = core.call("party_state")
	var enabled := not bool(party.get("autonomous_hunting", false))
	if core.call("set_autonomous_hunting", enabled):
		hud.set_feedback("自律狩りを%sにしました。" % ("開始" if enabled else "停止"))
	else:
		hud.set_feedback(_core_feedback("自律狩りを変更できませんでした。"))
	_refresh_hud()


func _order_name(order: String) -> String:
	match order:
		"follow": return "Follow"
		"wait": return "Wait"
		"gather": return "Gather"
		"attack": return "Attack"
		"retreat": return "Retreat"
		"rest": return "Rest"
		_: return order


func _outcome_text(outcome: String) -> String:
	match outcome:
		"victory": return "勝利"
		"defeat": return "全滅"
		"retreat": return "撤退"
		"interrupted": return "中断"
		_: return outcome


func _update_knockout_visual(role: String, knocked_out: bool) -> void:
	var actor_id := int(entity_ids_by_role.get(role, -1))
	if actor_id >= 0:
		_update_knockout_actor_visual(actor_id, knocked_out)


func _update_knockout_actor_visual(actor_id: int, knocked_out: bool) -> void:
	if not actor_nodes_by_id.has(actor_id):
		return
	var body := actor_nodes_by_id[actor_id] as CharacterBody3D
	ActorVisualAdapter.set_knocked_out(body, knocked_out)
	var role_label := body.get_node_or_null("RoleLabel") as Label3D
	if role_label != null:
		role_label.visible = false


func _consume_combat_feedback() -> void:
	if core == null:
		return
	var events: Array = core.call("consume_combat_feedback")
	for event in events:
		if not event is Dictionary:
			continue
		_route_combat_feedback_event(event)


func _route_combat_feedback_event(event: Dictionary) -> void:
	if _load_sync_pending:
		return
	var message: String = str(hud.append_combat_feedback(event))
	var kind := str(event.get("kind", ""))
	var source_id := int(event.get("source_id", -1))
	var player_id := int(entity_ids_by_role.get("player", -2))
	var is_player_cast := kind in ["cast_started", "cast_completed", "cast_cancelled"] and source_id == player_id
	var is_player_rejection := kind == "request_rejected" and source_id == player_id
	if not message.is_empty() and (is_player_cast or is_player_rejection or kind == "boss_phase_changed"):
		hud.show_combat_feedback_preview(message)
	if is_instance_valid(combat_presentation):
		combat_presentation.route_projected_event(event, actor_nodes_by_id)
	_show_combat_event_visual(event)


func _advance_actor_visuals(delta: float) -> void:
	if get_tree().paused:
		return
	for body_value in actor_nodes_by_id.values():
		var body := body_value as CharacterBody3D
		if body == null or not is_instance_valid(body):
			continue
		ActorVisualAdapter.advance(body, delta)
		ActorVisualAdapter.face_velocity(body)


func _update_actor_visual_yaw(body: CharacterBody3D) -> void:
	ActorVisualAdapter.face_velocity(body)


func _show_combat_event_visual(event: Dictionary) -> void:
	var kind := str(event.get("kind", ""))
	var actor_id := int(event.get("target_id", -1))
	if actor_id < 0:
		actor_id = int(event.get("source_id", -1))
	if actor_id < 0 and training_fixture_mode:
		var fixture_role := str(event.get("target_role", event.get("source_role", "")))
		actor_id = int(entity_ids_by_role.get(fixture_role, -1))
	var tint := Color(1.0, 0.3, 0.22, 1.0)
	match kind:
		"heal", "revived": tint = Color(0.25, 1.0, 0.52, 1.0)
		"shield_absorbed": tint = Color(0.3, 0.86, 1.0, 1.0)
		"status_applied", "status_removed", "cleansed": tint = Color(0.76, 0.55, 1.0, 1.0)
		"knocked_out": tint = Color(1.0, 0.45, 0.25, 1.0)
		"damage": tint = Color(1.0, 0.32, 0.22, 1.0)
		_: return
	if actor_id >= 0:
		_flash_actor(actor_id, tint)
	if kind == "knocked_out" and actor_id >= 0:
		hud.mark_world_combat_numbers_final_hit(actor_id)
	var number_amount := -1
	if kind in ["damage", "heal", "revived"] and event.has("effective_hp_amount"):
		number_amount = int(event["effective_hp_amount"])
	elif kind == "shield_absorbed" and event.has("amount"):
		number_amount = int(event["amount"])
	if number_amount > 0:
		var number := str(number_amount)
		if kind == "damage":
			number = "−" + number
		elif kind in ["heal", "revived"]:
			number = "+" + number
		else:
			number = "盾 " + number
		var target_id := int(event.get("target_id", -1))
		if target_id >= 0:
			_spawn_floating_number(target_id, number, tint, int(event.get("sequence", 0)))


func _flash_actor(actor_id: int, tint: Color) -> void:
	if not actor_nodes_by_id.has(actor_id):
		return
	var body := actor_nodes_by_id[actor_id] as CharacterBody3D
	ActorVisualAdapter.flash(body, tint)


func _spawn_floating_number(actor_id: int, text: String, color: Color, sequence: int) -> void:
	hud.spawn_world_combat_number(actor_id, text, color, sequence)


func _clear_floating_numbers() -> void:
	if is_instance_valid(hud):
		hud.clear_world_combat_numbers()


func _clear_combat_presentations() -> void:
	if is_instance_valid(combat_presentation):
		combat_presentation.clear_all()
	for body_value in actor_nodes_by_id.values():
		var body := body_value as CharacterBody3D
		if is_instance_valid(body):
			ActorVisualAdapter.clear_transient(body)


func _role_text(role: String) -> String:
	match role:
		"player": return "ヒーラー"
		"tank": return "Tank"
		"melee", "melee_dps": return "Melee"
		"mage", "magic_dps": return "Mage"
		"enemy", "training_enemy": return "訓練敵"
		_: return role
