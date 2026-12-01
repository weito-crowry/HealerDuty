extends SceneTree


func _initialize() -> void:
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
	if core.call("current_hp") != 70 or core.call("maximum_hp") != 100:
		_fail("unexpected initial HP")
		return
	if core.call("heal", 80) != 30 or core.call("heal", 10) != 0:
		_fail("heal amount or maximum HP clamp is incorrect")
		return
	if core.call("apply_damage", 110) != 100 or core.call("current_hp") != 0:
		_fail("damage amount or zero HP clamp is incorrect")
		return
	if core.call("heal", -1) != 0:
		_fail("negative healing must be ignored")
		return
	if core.call("advance_fixed_tick") != 1 or core.call("current_tick") != 1:
		_fail("fixed tick did not advance once")
		return
	if core.call("status_text") != "HP 0/100 | tick 1":
		_fail("status text does not reflect the core state")
		return

	print("GODOT_EXTENSION_OK hp=0/100 tick=1 heal_cap=30")
	quit(0)


func _fail(message: String) -> void:
	push_error("GODOT_EXTENSION_FAILED: " + message)
	quit(1)
