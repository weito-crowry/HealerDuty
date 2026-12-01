extends Node3D

const EXTENSION_RESOURCE := "res://healer_duty.gdextension"
const MOVE_SPEED := 4.0

@onready var player: Node3D = $Player
@onready var camera: Camera3D = $Camera3D
@onready var ally_hp_label: Label = $HUD/Panel/Rows/AllyHP
@onready var tick_label: Label = $HUD/Panel/Rows/Tick
@onready var sense_button: Button = $HUD/Panel/Rows/Buttons/SenseButton
@onready var heal_button: Button = $HUD/Panel/Rows/Buttons/HealButton
@onready var damage_button: Button = $HUD/Panel/Rows/Buttons/DamageButton
@onready var status_label: Label = $HUD/Panel/Rows/Status

var core: Object
var pending_hud_refresh := false


func _ready() -> void:
	camera.look_at(Vector3.ZERO)
	sense_button.pressed.connect(_advance_sense)
	heal_button.pressed.connect(_heal_ally)
	damage_button.pressed.connect(_damage_ally)
	heal_button.disabled = false
	damage_button.visible = true
	if _load_core():
		if not core.call("initialize_demo"):
			status_label.text = "デモ初期化に失敗しました: %s" % core.call("last_error")
			return
		_refresh_hud()
	else:
		status_label.text = "Rust GDExtensionを読み込めません。先に build-godot.ps1 を実行してください。"


func _physics_process(delta: float) -> void:
	if core == null:
		return

	var movement := Vector3.ZERO
	if Input.is_key_pressed(KEY_W):
		movement.z -= 1.0
	if Input.is_key_pressed(KEY_S):
		movement.z += 1.0
	if Input.is_key_pressed(KEY_A):
		movement.x -= 1.0
	if Input.is_key_pressed(KEY_D):
		movement.x += 1.0
	if movement.length_squared() > 1.0:
		movement = movement.normalized()
	player.position += movement * MOVE_SPEED * delta

	var tick_result: int = core.call("advance_fixed_tick")
	if tick_result < 0:
		status_label.text = "core tickに失敗しました: %s" % core.call("last_error")
		return
	if pending_hud_refresh:
		pending_hud_refresh = false
		_refresh_hud()
	elif Engine.get_physics_frames() % 12 == 0:
		_refresh_hud()


func _unhandled_input(event: InputEvent) -> void:
	if not event is InputEventKey or not event.pressed or event.echo:
		return
	if event.keycode == KEY_F:
		_advance_sense()
	elif event.keycode == KEY_Q:
		_heal_ally()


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


func _advance_sense() -> void:
	if core == null:
		return
	var stage: String = core.call("advance_sense_stage")
	if stage.is_empty():
		status_label.text = "感知段階を更新できませんでした。"
		return
	sense_button.text = "感知: %s (F)" % _sense_stage_text(stage)
	status_label.text = "観測Viewを更新しました。"
	_refresh_hud()


func _sense_stage_text(stage: String) -> String:
	match stage:
		"untrained":
			return "未習得"
		"life_sense":
			return "生命感知"
		"precise":
			return "精密感知"
		_:
			return stage


func _heal_ally() -> void:
	if core == null:
		return
	if core.call("queue_heal"):
		status_label.text = "content定義の回復commandを次のfixed tickへqueueしました。"
		pending_hud_refresh = true
	else:
		status_label.text = "回復commandをqueueできませんでした: %s" % core.call("last_error")


func _damage_ally() -> void:
	if core == null:
		return
	if core.call("queue_damage"):
		status_label.text = "検証用damageを次のfixed tickへqueueしました。"
		pending_hud_refresh = true
	else:
		status_label.text = "検証用damageをqueueできませんでした: %s" % core.call("last_error")


func _refresh_hud() -> void:
	if core == null:
		return
	var view: Dictionary = core.call("perception_view")
	var entities: Array = view.get("entities", [])
	for value in entities:
		if not value is Dictionary or value.get("role") != "ally":
			continue
		ally_hp_label.text = _health_text(value)
		break
	tick_label.text = "Rust fixed tick: %d" % core.call("current_tick")


func _health_text(entity: Dictionary) -> String:
	match entity.get("health_mode", ""):
		"qualitative":
			return "味方HP: %s" % _condition_text(entity.get("condition", "unknown"))
		"percentage":
			return "味方HP: 約%d%%" % entity.get("rounded_percent", 0)
		"exact":
			return "味方HP: %d / %d" % [entity.get("current_hp", 0), entity.get("maximum_hp", 0)]
		_:
			return "味方HP: 観測不能"


func _condition_text(condition: String) -> String:
	match condition:
		"healthy":
			return "健康"
		"wounded":
			return "負傷"
		"critical":
			return "危険"
		_:
			return "不明"
