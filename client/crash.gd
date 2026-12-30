extends Node3D
## The crash scene. Sends the start speed and angle; the simulation decides the rest.

const House := preload("res://crash_house.gd")
const Car := preload("res://crash_car.gd")
const Models := preload("res://models.gd")
const PACES := [1, 4, 8, 25]
const VIEWS := {
	"Follow": {turn = -35.0, tilt = 14.0, away = 11.0},
	"House": {turn = -48.0, tilt = 17.0, away = 23.0, look = Vector3(9.5, 3.0, 0)},
	"Curb": {turn = -24.0, tilt = 10.0, away = 8.0, look = Vector3(0.5, 0.8, 0)},
	"Behind": {turn = 125.0, tilt = 22.0, away = 25.0, look = Vector3(13, 3.0, 0)},
}
const EVENTS := {"hits_the_curb": "hits the curb", "leaves_the_ground": "takes off",
	"reaches_the_house": "reaches the house", "loses_a_wheel": "loses a wheel",
	"a_big_piece_comes_down": "a big part of the house comes down",
	"the_car_lies_still": "the car lies still", "everything_is_still": "everything is still"}

@onready var link: Node = $Link

var _house: Node3D = House.new()
var _car: Node3D = Car.new()
var _camera := Camera3D.new()
var _sun := DirectionalLight3D.new()
var _dust := CPUParticles3D.new()
var _view := "Follow"
var _turn := 0.0
var _tilt := 0.0
var _away := 10.0
var _look := Vector3.ZERO
var _pace := 4
var _stale := false
var _erased := 0.0
var _clock := {}
var _story: Array[String] = []
var _status := Label.new()
var _events := Label.new()
var _sliders := {}
var _pause: Button
var _inside: Button
## Recording: every drawn frame waits for the simulation.
var _step := "--step" in OS.get_cmdline_user_args()
var _asked := false
var _test := "--selftest" in OS.get_cmdline_user_args()


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color("b9cbd6"))
	add_child(_house)
	add_child(_car)
	_build_world()
	_build_controls()
	_choose_view(_view)
	for option in OS.get_cmdline_user_args():
		# For recordings: "--view=House" and "--pace=4".
		if option.begins_with("--view="):
			_choose_view(option.trim_prefix("--view="))
		if option.begins_with("--pace="):
			_pace = int(option.trim_prefix("--pace="))
	link.connected.connect(_start)
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(90).timeout.connect(func(): _finish_test("too slow", 1))


func _start() -> void:
	_pause.button_pressed = false
	link.send("pace %d" % _pace)
	link.send("crash %.3f %.4f %.3f %d" % [_sliders.speed.value / 3.6, deg_to_rad(_sliders.skid.value),
		_sliders.spin.value, int(_sliders.heavy.button_pressed)])


func _on_failed(reason: String) -> void:
	_status.text = reason
	if _test:
		_finish_test(reason, 1)


static func _floats(word: String) -> PackedFloat32Array:
	return Marshalls.base64_to_raw(word).to_float32_array()


static func _ids(word: String) -> PackedInt32Array:
	return Marshalls.base64_to_raw(word).to_int32_array()


func _on_line(w: PackedStringArray) -> void:
	match w[0]:
		"stuff":
			_house.name_stuff(int(w[1]), w[2])
		"piece":
			_house.add_piece(int(w[1]), int(w[2]), int(w[3]), _floats(w[4]))
		"car_shape":
			_car.shape(_floats(w[1]), _ids(w[2]), _floats(w[3]))
		"ready":
			_house.keep_first()
		"restart":
			_house.restart()
			_car.restart()
			_story.clear()
			_erased = 0.0
		"gone":
			_house.remove_pieces(_ids(w[1]))
		"body":
			_house.break_off(int(w[1]), _ids(w[2]))
		"places":
			_house.move(_floats(w[1]))
		"car":
			_car.update(_floats(w[1]), _floats(w[2]))
		"panel_lost":
			_car.lose_panel(int(w[1]))
		"crash_event":
			_story.append("%5.2f s   %s, %d km/h" % [float(w[2]), EVENTS.get(w[1], w[1]), roundi(float(w[3]) * 3.6)])
			if _test and w[1] == "everything_is_still":
				_house.refresh()
				_finish_test("the crash played to the end with %d pieces on screen" % _house.pieces.size(), 0)
		"crash_clock":
			_asked = false
			_clock = {time = float(w[1]), awake = w[2] == "1", slow = w[3] == "1", speed = float(w[4]),
				turns = float(w[5]), damage = float(w[6]), erased = float(w[7]), standing = float(w[8])}
		"problem":
			_on_failed(w[1].replace("_", " "))
	_stale = true


func _finish_test(text: String, code: int) -> void:
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


func _process(delta: float) -> void:
	if _step and not _clock.is_empty() and _clock.awake:
		_asked = true
		link.send("tick 0.0333333")
		while _asked and link.is_processing():
			OS.delay_msec(1)
			link._process(0.0)
	if _stale and not _clock.is_empty():
		_stale = false
		_house.refresh()
		_car.refresh()
		_status.text = "%.2f s%s\n%d km/h     %.1f turns     car %d%% bent\nhouse: %.1f t erased, %d%% still standing" % [
			_clock.time, "     slow motion" if _clock.slow else "", roundi(_clock.speed * 3.6), _clock.turns,
			roundi(_clock.damage * 100), _clock.erased / 1000, roundi(_clock.standing * 100)]
		_events.text = "\n".join(_story.slice(-7))
		_dust.emitting = _clock.erased > _erased + 1.0
		_erased = _clock.erased
		_dust.position = _car.middle()
		_dust.speed_scale = 1.0 / _pace if _clock.slow else 1.0
	if _view == "Follow" and not _car.joints.is_empty():
		_look = _look.lerp(_car.middle() + Vector3(1.0, 0.4, 0), minf(1.0, delta * 8.0))
	_place_camera()


# --- camera ---

func _choose_view(view: String) -> void:
	_view = view
	var v: Dictionary = VIEWS[view]
	_turn = v.turn
	_tilt = v.tilt
	_away = v.away
	_look = v.get("look", _car.middle() if not _car.joints.is_empty() else Vector3(-8, 1, 0))


func _place_camera() -> void:
	var back := Vector3(0, 0, _away).rotated(Vector3.RIGHT, -deg_to_rad(_tilt)).rotated(Vector3.UP, deg_to_rad(_turn))
	var at := _look + back
	at.y = maxf(at.y, 0.3)
	_camera.look_at_from_position(at, _look)
	_house.see_inside(_inside.button_pressed, at, _car.middle())


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		if event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			_turn -= event.relative.x * 0.3
			_tilt = clampf(_tilt + event.relative.y * 0.3, -5, 88)
		elif event.button_mask & MOUSE_BUTTON_MASK_RIGHT:
			var side := _camera.global_basis
			_look += (-side.x * event.relative.x + side.y * event.relative.y) * _away * 0.0015
			_view = ""
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			_away = maxf(_away * 0.9, 2.0)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			_away = minf(_away * 1.1, 80.0)
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_SPACE:
				_start()
			KEY_P:
				_pause.button_pressed = not _pause.button_pressed
			KEY_ESCAPE:
				get_tree().change_scene_to_file("res://menu.tscn")


# --- things that never move ---

func _build_world() -> void:
	_camera.fov = 50
	_camera.near = 0.1
	_camera.far = 400
	add_child(_camera)
	var sky := Environment.new()
	sky.background_mode = Environment.BG_COLOR
	sky.background_color = Color("b9cbd6")
	sky.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	sky.ambient_light_color = Color("cfdde8")
	sky.ambient_light_energy = 0.42
	sky.fog_enabled = true
	sky.fog_light_color = Color("b9cbd6")
	sky.fog_density = 0.0015
	var world := WorldEnvironment.new()
	world.environment = sky
	add_child(world)
	_sun.rotation_degrees = Vector3(-48, -58, 0)
	_sun.light_energy = 0.85
	_sun.shadow_enabled = true
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	_sun.directional_shadow_max_distance = 60
	add_child(_sun)
	_ground(Vector3(300, 0.02, 300), Vector3(0, -0.03, 0), Color("5d7349"))
	_ground(Vector3(9, 0.02, 300), Vector3(-4.5, -0.015, 0), Color("4a4d50"))
	_ground(Vector3(7.2, 0.02, 9.2), Vector3(13.4, -0.012, 0), Color("80776a"))
	for z in range(-60, 60, 6):
		_ground(Vector3(0.14, 0.02, 2.6), Vector3(-4.5, -0.008, z), Color("dcdcd4"))
	_dust.emitting = false
	_dust.amount = 70
	_dust.lifetime = 1.3
	_dust.local_coords = false
	_dust.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	_dust.emission_sphere_radius = 1.6
	_dust.direction = Vector3(1, 0.7, 0)
	_dust.spread = 80
	_dust.initial_velocity_min = 1.0
	_dust.initial_velocity_max = 7.0
	_dust.scale_amount_min = 0.5
	_dust.scale_amount_max = 1.6
	var crumb := BoxMesh.new()
	crumb.size = Vector3(0.05, 0.04, 0.06)
	crumb.material = Models.paint(Color("a4583c"), 1.0)
	_dust.mesh = crumb
	add_child(_dust)


func _ground(size: Vector3, at: Vector3, colour: Color) -> void:
	var box := BoxMesh.new()
	box.size = size
	var part := MeshInstance3D.new()
	part.mesh = box
	part.position = at
	part.material_override = Models.paint(colour, 1.0)
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(part)


# --- buttons ---

func _build_controls() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var back := ColorRect.new()
	back.color = Color(0.93, 0.96, 0.97, 0.72)
	back.size = Vector2(430, 258)
	back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(back)
	for item in [[_status, Vector2(20, 14), 19], [_events, Vector2(20, 104), 15]]:
		var label: Label = item[0]
		label.position = item[1]
		label.add_theme_font_size_override("font_size", item[2])
		label.add_theme_color_override("font_color", Color("16212a"))
		label.add_theme_color_override("font_outline_color", Color(1, 1, 1, 0.75))
		label.add_theme_constant_override("outline_size", 5)
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		layer.add_child(label)
	var panel := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color("233038")
	style.content_margin_left = 14
	style.content_margin_right = 14
	style.content_margin_top = 6
	style.content_margin_bottom = 8
	panel.add_theme_stylebox_override("panel", style)
	layer.add_child(panel)
	panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	panel.add_child(row)

	var go := _button("Crash", 84)
	go.pressed.connect(_start)
	row.add_child(go)
	_pause = _button("Pause", 76)
	_pause.toggle_mode = true
	_pause.toggled.connect(func(on: bool): link.send("pause %d" % int(on)))
	row.add_child(_pause)
	_sliders.speed = _slider(row, "Speed", 30, 200, 5, 130, "%d km/h")
	_sliders.skid = _slider(row, "Skid", 0, 180, 5, 90, "%d°")
	_sliders.spin = _slider(row, "Spin", -4, 4, 0.5, 0, "%.1f")
	_sliders.heavy = _button("House\nslows car", 92)
	_sliders.heavy.add_theme_font_size_override("font_size", 13)
	_sliders.heavy.toggle_mode = true
	row.add_child(_sliders.heavy)
	_choice(row, "Slow motion", PACES.map(func(p): return "Off" if p == 1 else "%d×" % p), PACES.find(_pace), 42,
		func(n: int):
			_pace = PACES[n]
			link.send("pace %d" % _pace))
	_choice(row, "Camera", VIEWS.keys(), 0, 64, func(n: int): _choose_view(VIEWS.keys()[n]))
	_inside = _button("See\ninside", 64)
	_inside.add_theme_font_size_override("font_size", 13)
	_inside.toggle_mode = true
	_inside.button_pressed = "--walls" not in OS.get_cmdline_user_args()
	row.add_child(_inside)
	var shade := _button("Shadows", 78)
	shade.add_theme_font_size_override("font_size", 14)
	shade.toggle_mode = true
	shade.button_pressed = true
	shade.toggled.connect(func(on: bool): _sun.shadow_enabled = on)
	row.add_child(shade)


func _button(text: String, width: int) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(width, 44)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 17)
	return b


func _column(row: Control, title: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var label := Label.new()
	label.name = "Title"
	label.text = title
	label.add_theme_font_size_override("font_size", 14)
	box.add_child(label)
	row.add_child(box)
	return box


func _choice(row: Control, title: String, names: Array, start: int, width: int, act: Callable) -> void:
	var box := HBoxContainer.new()
	_column(row, title).add_child(box)
	var group := ButtonGroup.new()
	for i in names.size():
		var b := _button(names[i], width)
		b.custom_minimum_size.y = 30
		b.add_theme_font_size_override("font_size", 14)
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == start
		b.pressed.connect(act.bind(i))
		box.add_child(b)


func _slider(row: Control, title: String, low: float, high: float, step: float, start: float, form: String) -> HSlider:
	var box := _column(row, title)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var label: Label = box.get_node("Title")
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.custom_minimum_size = Vector2(80, 28)
	s.focus_mode = Control.FOCUS_NONE
	var show_value := func(v: float): label.text = title + ": " + form % v
	s.value_changed.connect(show_value)
	s.value = start
	show_value.call(start)
	box.add_child(s)
	return s
