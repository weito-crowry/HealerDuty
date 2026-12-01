extends SceneTree


func _init() -> void:
	print("GODOT_EXTENSION_VERIFY_BEGIN")
	const extension_resource := "res://healer_duty.gdextension"
	var extension_path := ProjectSettings.globalize_path(extension_resource)
	var loaded_extensions := GDExtensionManager.get_loaded_extensions()
	var status := GDExtensionManager.LOAD_STATUS_ALREADY_LOADED
	if not loaded_extensions.has(extension_resource) and not loaded_extensions.has(extension_path):
		status = GDExtensionManager.load_extension(extension_path)
	print("GODOT_EXTENSION_LOAD_STATUS=%s" % status)
	if status != GDExtensionManager.LOAD_STATUS_OK and status != GDExtensionManager.LOAD_STATUS_ALREADY_LOADED:
		_fail("load_extension returned %s" % status)
		return

	var core: Object = ClassDB.instantiate(&"HealerCore")
	if core == null:
		_fail("ClassDB could not instantiate HealerCore")
		return
	if not core.call("initialize_demo"):
		_fail("demo entity could not be initialized")
		return
	if core.call("current_hp") != 70 or core.call("maximum_hp") != 100:
		_fail("unexpected initial HP")
		return
	if not core.call("queue_heal", 80):
		_fail("valid healing command was not queued")
		return
	if core.call("current_hp") != 70 or core.call("current_tick") != 0:
		_fail("queued healing changed state before the fixed tick")
		return
	if core.call("queue_heal", 0) or core.call("queue_heal", -1):
		_fail("zero and negative healing amounts must be rejected")
		return
	if core.call("queue_damage", 4294967296):
		_fail("amounts outside the core command range must be rejected")
		return
	if core.call("advance_fixed_tick") != 1 or core.call("current_tick") != 1:
		_fail("fixed tick did not advance once")
		return
	if core.call("current_hp") != 100:
		_fail("queued healing was not applied at the fixed tick boundary")
		return
	if not core.call("queue_damage", 110):
		_fail("valid damage command was not queued")
		return
	if core.call("current_hp") != 100:
		_fail("queued damage changed state before the fixed tick")
		return
	if core.call("advance_fixed_tick") != 2 or core.call("current_hp") != 0:
		_fail("queued damage or zero HP clamp is incorrect")
		return
	if core.call("status_text") != "HP 0/100 | tick 2":
		_fail("status text does not reflect the core state")
		return

	print("GODOT_EXTENSION_OK hp=0/100 tick=2 queued_commands=true")
	quit(0)


func _fail(message: String) -> void:
	push_error("GODOT_EXTENSION_FAILED: " + message)
	quit(1)
