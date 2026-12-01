extends Node3D

const EXTENSION_RESOURCE := "res://healer_duty.gdextension"
const MOVE_SPEED := 4.0
const HEAL_AMOUNT := 25
const DAMAGE_AMOUNT := 15

@onready var player: Node3D = $Player
@onready var camera: Camera3D = $Camera3D
@onready var ally_hp_label: Label = $HUD/Panel/Rows/AllyHP
@onready var tick_label: Label = $HUD/Panel/Rows/Tick
@onready var sense_button: Button = $HUD/Panel/Rows/Buttons/SenseButton
@onready var heal_button: Button = $HUD/Panel/Rows/Buttons/HealButton
@onready var damage_button: Button = $HUD/Panel/Rows/Buttons/DamageButton
@onready var status_label: Label = $HUD/Panel/Rows/Status

var core: Object
var sense_unlocked := false


func _ready() -> void:
	camera.look_at(Vector3.ZERO)
	sense_button.pressed.connect(_unlock_sense)
	heal_button.pressed.connect(_heal_ally)
	damage_button.pressed.connect(_damage_ally)
	if _load_core():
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

	core.call("advance_fixed_tick")
	if Engine.get_physics_frames() % 12 == 0:
		_refresh_hud()


func _unhandled_input(event: InputEvent) -> void:
	if not event is InputEventKey or not event.pressed or event.echo:
		return
	if event.keycode == KEY_F:
		_unlock_sense()
	elif event.keycode == KEY_Q and sense_unlocked:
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


func _unlock_sense() -> void:
	if core == null or sense_unlocked:
		return
	sense_unlocked = true
	heal_button.disabled = false
	damage_button.visible = true
	sense_button.disabled = true
	sense_button.text = "感知済み"
	status_label.text = "味方の状態を感知しました。回復はRust game-coreに適用されます。"
	_refresh_hud()


func _heal_ally() -> void:
	if core == null or not sense_unlocked:
		return
	var restored: int = core.call("heal", HEAL_AMOUNT)
	status_label.text = "回復: 実回復量 %d" % restored
	_refresh_hud()


func _damage_ally() -> void:
	if core == null or not sense_unlocked:
		return
	var lost: int = core.call("apply_damage", DAMAGE_AMOUNT)
	status_label.text = "検証用damage: 実減少量 %d" % lost
	_refresh_hud()


func _refresh_hud() -> void:
	if core == null:
		return
	if sense_unlocked:
		ally_hp_label.text = "味方HP: %d / %d" % [core.call("current_hp"), core.call("maximum_hp")]
	else:
		ally_hp_label.text = "味方HP: 感知スキルで開示"
	tick_label.text = "Rust fixed tick: %d" % core.call("current_tick")
