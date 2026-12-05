extends Node


func _process(delta: float) -> void:
	var game_demo := get_parent()
	if is_instance_valid(game_demo):
		game_demo.call("_process", delta)


func _physics_process(delta: float) -> void:
	var game_demo := get_parent()
	if is_instance_valid(game_demo):
		game_demo.call("_physics_process", delta)


func _unhandled_input(event: InputEvent) -> void:
	var game_demo := get_parent()
	if is_instance_valid(game_demo):
		game_demo.call("_unhandled_input", event)
