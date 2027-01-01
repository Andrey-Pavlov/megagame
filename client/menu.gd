extends Control
## Start menu: one button for each test scene.

const SCENES := {
	"City battle, 10 against 10": "res://street/battle.tscn",
	"Car crash": "res://crash.tscn",
	"Save the ship": "res://ships/ships.tscn",
	"Sword slices a car": "res://sword/slice.tscn",
	"AK shooting demo": "res://street/street.tscn",
	"Gel test": "res://main.tscn",
}


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color("233038"))
	# Start options for tests and recordings.
	var options := OS.get_cmdline_user_args()
	if "--crash" in options:
		_open.call_deferred(SCENES["Car crash"])
		return
	if "--ships" in options:
		_open.call_deferred(SCENES["Save the ship"])
		return
	if "--battle" in options:
		_open.call_deferred(SCENES["City battle, 10 against 10"])
		return
	if "--slice" in options:
		_open.call_deferred(SCENES["Sword slices a car"])
		return
	if not options.is_empty() and "--menu" not in options:
		_open.call_deferred(SCENES["AK shooting demo" if OS.has_feature("ak_demo") else "Gel test"])
		return
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 14)
	add_child(box)
	var title := Label.new()
	title.text = "Choose a demo"
	title.add_theme_font_size_override("font_size", 34)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	box.add_child(title)
	for scene in SCENES:
		var b := Button.new()
		b.text = scene
		b.custom_minimum_size = Vector2(320, 64)
		b.add_theme_font_size_override("font_size", 22)
		b.pressed.connect(_open.bind(SCENES[scene]))
		box.add_child(b)
		if "--menu" in options and scene.begins_with("City"):
			b.pressed.emit.call_deferred()
	box.set_anchors_and_offsets_preset(Control.PRESET_CENTER)


func _open(path: String) -> void:
	# The shooting demo and the ships draw every frame anew.
	OS.low_processor_usage_mode = not (path.contains("street") or path.contains("ships"))
	get_tree().change_scene_to_file(path)
