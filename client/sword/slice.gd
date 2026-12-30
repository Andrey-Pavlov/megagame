extends Node3D
## A car meets a sword. Sends how the car stands and how the blade is held; the
## simulation decides the cut and everything after it.

const Sliced := preload("res://sword/sliced.gd")
const Sword := preload("res://sword/sword.gd")
const Liquid := preload("res://sword/liquid.gd")
const Models := preload("res://models.gd")
const PACES := [1, 4, 10, 30]
const VIEWS := {
	"Follow": {turn = 38.0, tilt = 16.0, away = 7.5},
	"Blade": {turn = 52.0, tilt = 20.0, away = 5.0, look = Vector3(0.3, 0.8, 0)},
	"Side": {turn = 0.0, tilt = 6.0, away = 9.0, look = Vector3(0.5, 0.9, 0)},
	"Top": {turn = 0.0, tilt = 88.0, away = 12.0, look = Vector3(-2.0, 0, 0)},
	"Behind": {turn = 90.0, tilt = 14.0, away = 9.0, look = Vector3(1.0, 0.6, 0)},
}
const EVENTS := {touched = "the edge touches the car", divided = "cut apart: %d pieces", glass = "a window falls into crumbs", cracked = "the windscreen cracks",
	axle = "a wheel comes off its axle", stuck = "the car is stuck on the blade", still = "everything lies still"}

@onready var link: Node = $Link

var _car: Node3D = Sliced.new()
var _sword: Node3D = Sword.new()
var _liquid: Node3D = Liquid.new()
var _camera := Camera3D.new()
var _sun := DirectionalLight3D.new()
var _sparks := CPUParticles3D.new()
var _guide: MeshInstance3D
var _view := "Follow"
var _turn := 0.0
var _tilt := 0.0
var _away := 8.0
var _look := Vector3(-5, 0.6, 0)
var _pace := 10
var _gone := false
var _stale := false
var _clock := {}
var _pieces := PackedFloat32Array()
var _story: Array[String] = []
var _status := Label.new()
var _events := Label.new()
var _back := ColorRect.new()
var _sliders := {}
var _lying := false
var _go: Button
var _pause: Button
var _aim: Button
var _hint := Label.new()
## The stroke being drawn, on the screen.
var _stroke := Line2D.new()
var _drawing := false
var _flash := MeshInstance3D.new()
var _flash_left := 0.0
## For recordings: strokes at fixed moments, as frame, then two screen points.
var _script := []
var _frame := 0
## Recording: every drawn frame waits for the simulation.
var _step := "--step" in OS.get_cmdline_user_args()
var _asked := false
var _test := "--selftest" in OS.get_cmdline_user_args()


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color("b9cbd6"))
	add_child(_car)
	add_child(_sword)
	add_child(_liquid)
	_build_world()
	_build_controls()
	_choose_view(_view)
	# For recordings: "--view=Top", "--pace=10", "--speed=100", "--angle=90", "--lying".
	for option in OS.get_cmdline_user_args():
		var pair := option.trim_prefix("--").split("=")
		if pair[0] == "view":
			_choose_view(pair[1])
		elif pair[0] == "pace":
			_pace = int(pair[1])
		elif pair[0] == "lying":
			_lying = true
		elif pair.size() == 2 and _sliders.has(pair[0]):
			_sliders[pair[0]].value = float(pair[1])
	if "--strokes" in OS.get_cmdline_user_args():
		_script = [[42, 0.58, 0.12, 0.46, 0.80], [66, 0.25, 0.36, 0.80, 0.52], [90, 0.30, 0.75, 0.70, 0.20], [114, 0.34, 0.15, 0.43, 0.80], [138, 0.25, 0.52, 0.80, 0.68]]
	link.connected.connect(_place)
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(90).timeout.connect(func(): _finish_test("too slow", 1))


## The car waits where the sliders put it.
func _place() -> void:
	_gone = false
	_go.text = "Go"
	_pause.button_pressed = false
	_story.clear()
	_aim.button_pressed = false
	link.send("pace %d" % _pace)
	link.send("slice_ready %.3f %.4f %.3f %.4f %d %.3f %.2f" % [_sliders.speed.value / 3.6, deg_to_rad(_sliders.angle.value),
		_sliders.position.value, deg_to_rad(_sliders.tilt.value), int(_lying), _sliders.height.value, _sliders.sharp.value / 100.0])
	_guide.visible = not _lying
	if _view == "Follow":
		_look = Vector3(-6, 0.6, 0)
	if _step or _test:
		_let_go()


func _let_go() -> void:
	if _gone:
		_place()
		if not _gone:
			_let_go()
		return
	_gone = true
	_go.text = "Again"
	_guide.visible = false
	link.send("slice_go")


func _set_aim(on: bool) -> void:
	link.send("slice_aim %d" % int(on))
	_hint.visible = on
	_drawing = false
	_stroke.clear_points()


## Turns a line on the screen into a stroke through the world.
func _slash(from: Vector2, to: Vector2) -> void:
	if from.distance_to(to) < 12.0:
		return
	var eye := _camera.global_position
	var a := eye + _camera.project_ray_normal(from) * 10.0
	var b := eye + _camera.project_ray_normal(to) * 10.0
	link.send("slice_slash %.4f %.4f %.4f %.4f %.4f %.4f %.4f %.4f %.4f" % [eye.x, eye.y, eye.z, a.x, a.y, a.z, b.x, b.y, b.z])
	_gone = true
	_go.text = "Again"
	_guide.visible = false
	# A short glint where the stroke went.
	var way := (a - b).normalized() * 0.02
	var up := (a - eye).cross(b - eye).normalized() * 0.012
	var near_a := eye.lerp(a, 0.35)
	var near_b := eye.lerp(b, 0.35)
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = PackedVector3Array([near_a + way, near_a.lerp(near_b, 0.5) + up, near_b - way, near_a + way, near_b - way, near_a.lerp(near_b, 0.5) - up])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	_flash.mesh = mesh
	_flash_left = 0.22


func _on_failed(reason: String) -> void:
	_status.text = reason
	if _test:
		_finish_test(reason, 1)


static func _raw(word: String) -> PackedByteArray:
	return PackedByteArray() if word == "-" else Marshalls.base64_to_raw(word)


func _on_line(w: PackedStringArray) -> void:
	match w[0]:
		"slice_stuff":
			_car.name_stuff(int(w[1]), Color(float(w[3]), float(w[4]), float(w[5]), float(w[6])), float(w[7]), w[8] == "1", w[9] == "1", Color(float(w[10]), float(w[11]), float(w[12])))
			_liquid.name_stuff(int(w[1]), Color(float(w[3]), float(w[4]), float(w[5]), float(w[6])))
		"slice_drops":
			_liquid.show_drops(_raw(w[1]).to_float32_array())
		"slice_crumbs":
			_liquid.show_crumbs(int(w[1]), _raw(w[2]).to_float32_array())
		"slice_puddles":
			_liquid.show_puddles(_raw(w[1]).to_float32_array())
		"slice_clear":
			_car.clear()
		"slice_blade":
			var ends := _raw(w[1]).to_float32_array()
			var size := _raw(w[2]).to_float32_array()
			_sword.build(Vector3(ends[0], ends[1], ends[2]), Vector3(ends[3], ends[4], ends[5]), size[0], size[1])
		"slice_shape":
			_car.shape(int(w[1]), int(w[2]), _raw(w[3]), _raw(w[4]), _raw(w[5]))
		"slice_place":
			_car.place(int(w[1]), _raw(w[2]))
		"slice_pieces":
			_pieces = _raw(w[1]).to_float32_array()
		"slice_event":
			var text: String = EVENTS.get(w[1], w[1])
			if "%d" in text:
				text = text % int(w[4])
			_story.append("%5.2f s   %s, %d km/h" % [float(w[2]), text, roundi(float(w[3]) * 3.6)])
			if _test and w[1] == "still":
				_finish_test("the car was cut to the end, %d pieces" % int(w[4]), 0)
		"slice_clock":
			_asked = false
			_clock = {time = float(w[1]), running = w[2] == "1", slow = w[3] == "1", energy = float(w[4]), power = float(w[5]),
				at = Vector3(float(w[6]), float(w[7]), float(w[8])), bent = float(w[9]), keeps_up = float(w[10])}
			if _test and _clock.time > 8.0:
				_finish_test("the car was cut and ran for 8 seconds, %d pieces" % (_pieces.size() / 5), 0)
		"problem":
			_on_failed(w[1].replace("_", " "))
	_stale = true


func _finish_test(text: String, code: int) -> void:
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


func _middle() -> Vector3:
	var sum := Vector3.ZERO
	var weight := 0.0
	for i in range(0, mini(_pieces.size(), 10), 5):
		sum += Vector3(_pieces[i + 1], _pieces[i + 2], _pieces[i + 3]) * _pieces[i]
		weight += _pieces[i]
	return sum / maxf(weight, 1.0)


func _process(delta: float) -> void:
	_frame += 1
	for s in _script:
		var size := get_viewport().get_visible_rect().size
		if s[0] - 12 == _frame:
			_aim.button_pressed = true
			_stroke.points = PackedVector2Array([Vector2(s[1], s[2]) * size, Vector2(s[1], s[2]) * size])
		elif _frame > s[0] - 12 and _frame < s[0]:
			_stroke.set_point_position(1, (Vector2(s[1], s[2]) * size).lerp(Vector2(s[3], s[4]) * size, (_frame - s[0] + 12) / 12.0))
		elif s[0] == _frame:
			_stroke.clear_points()
			_slash(Vector2(s[1], s[2]) * size, Vector2(s[3], s[4]) * size)
		if s == _script.back() and _frame == s[0] + 30:
			_aim.button_pressed = false
	if _flash_left > 0.0:
		_flash_left -= delta
		(_flash.material_override as StandardMaterial3D).albedo_color.a = clampf(_flash_left / 0.22, 0.0, 1.0)
		if _flash_left <= 0.0:
			_flash.mesh = null
	if _step and _gone and not _clock.is_empty() and _clock.running:
		_asked = true
		link.send("tick 0.0333333")
		while _asked and link.is_processing():
			OS.delay_msec(1)
			link._process(0.0)
	if _stale and not _clock.is_empty():
		_stale = false
		var behind := "" if _clock.keeps_up > 0.9 or _step else "     time runs at %d%%" % roundi(_clock.keeps_up * 100)
		var lines := "%d fps%s\n%.2f s%s\ncutting took %d kJ" % [Engine.get_frames_per_second(), behind, _clock.time, "     slow motion" if _clock.slow else "", roundi(_clock.energy / 1000)]
		var count := _pieces.size() / 5
		for i in range(0, mini(_pieces.size(), 20 if count > 5 else 25), 5):
			lines += "\n%4d kg    %3d km/h" % [roundi(_pieces[i]), roundi(_pieces[i + 4] * 3.6)]
		if count > 5:
			lines += "\nand %d smaller pieces" % (count - 4)
		_status.text = lines
		_events.position.y = _status.position.y + _status.get_combined_minimum_size().y + 8
		_back.size.y = maxf(_events.position.y + _events.get_combined_minimum_size().y + 8, 200)
		_events.text = "\n".join(_story.slice(-6))
		_sparks.emitting = _clock.running and _clock.power > 40000.0
		_sparks.position = _clock.at
		var pace := 1.0 / _pace if _clock.slow else 1.0
		_sparks.speed_scale = pace
	if _view == "Follow" and not _pieces.is_empty():
		_look = _look.lerp(_middle() + Vector3(0.6, 0.1, 0), minf(1.0, delta * 8.0))
	_place_camera()


# --- camera ---

func _choose_view(view: String) -> void:
	_view = view
	var v: Dictionary = VIEWS[view]
	_turn = v.turn
	_tilt = v.tilt
	_away = v.away
	_look = v.get("look", _middle() if not _pieces.is_empty() else Vector3(-6, 0.6, 0))


func _place_camera() -> void:
	var back := Vector3(0, 0, _away).rotated(Vector3.RIGHT, -deg_to_rad(_tilt)).rotated(Vector3.UP, deg_to_rad(_turn))
	var at := _look + back
	at.y = maxf(at.y, 0.15)
	_camera.look_at_from_position(at, _look)


func _unhandled_input(event: InputEvent) -> void:
	if _aim.button_pressed and event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_drawing = true
			_stroke.points = PackedVector2Array([event.position, event.position])
		elif _drawing:
			_drawing = false
			_slash(_stroke.points[0], event.position)
			_stroke.clear_points()
		return
	if event is InputEventMouseMotion:
		if _aim.button_pressed:
			if _drawing:
				_stroke.set_point_position(1, event.position)
			elif event.button_mask & MOUSE_BUTTON_MASK_RIGHT:
				_turn -= event.relative.x * 0.3
				_tilt = clampf(_tilt + event.relative.y * 0.3, -5, 88)
		elif event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			_turn -= event.relative.x * 0.3
			_tilt = clampf(_tilt + event.relative.y * 0.3, -5, 88)
		elif event.button_mask & MOUSE_BUTTON_MASK_RIGHT:
			var side := _camera.global_basis
			_look += (-side.x * event.relative.x + side.y * event.relative.y) * _away * 0.0015
			_view = ""
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			_away = maxf(_away * 0.9, 1.0)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			_away = minf(_away * 1.1, 60.0)
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_SPACE:
				_let_go()
			KEY_B:
				_aim.button_pressed = not _aim.button_pressed
			KEY_R:
				_place()
			KEY_P:
				_pause.button_pressed = not _pause.button_pressed
			KEY_ESCAPE:
				get_tree().change_scene_to_file("res://menu.tscn")


# --- things that never move ---

func _build_world() -> void:
	_camera.fov = 50
	_camera.near = 0.05
	_camera.far = 300
	add_child(_camera)
	var sky := Environment.new()
	# A plain sky with a horizon, so that glass and metal have something to mirror.
	var above := ProceduralSkyMaterial.new()
	above.sky_top_color = Color("6d93b8")
	above.sky_horizon_color = Color("c9d6dd")
	above.ground_bottom_color = Color("6f7a72")
	above.ground_horizon_color = Color("a9b4b0")
	above.sun_angle_max = 6.0
	sky.sky = Sky.new()
	sky.sky.sky_material = above
	sky.sky.radiance_size = Sky.RADIANCE_SIZE_64
	sky.sky.process_mode = Sky.PROCESS_MODE_QUALITY
	sky.background_mode = Environment.BG_SKY
	sky.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	sky.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	sky.ambient_light_color = Color("cfdde8")
	sky.ambient_light_energy = 0.5
	sky.fog_enabled = true
	sky.fog_light_color = Color("b9cbd6")
	sky.fog_density = 0.0015
	var world := WorldEnvironment.new()
	world.environment = sky
	add_child(world)
	_sun.rotation_degrees = Vector3(-50, 35, 0)
	_sun.light_energy = 0.95
	_sun.shadow_enabled = true
	_sun.shadow_bias = 0.4
	# Half the usual size: plenty for one car, and much lighter.
	RenderingServer.directional_shadow_atlas_set_size(2048, true)
	_sun.shadow_normal_bias = 0.0
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	_sun.directional_shadow_max_distance = 25
	add_child(_sun)
	_ground(Vector3(400, 0.02, 400), Vector3(0, -0.03, 0), Color("5d7349"))
	_ground(Vector3(400, 0.02, 9), Vector3(0, -0.012, 0), Color("4a4d50"))
	for x in range(-60, 180, 6):
		for z in [-4.2, 4.2]:
			_ground(Vector3(3, 0.02, 0.12), Vector3(x, -0.008, z), Color("dcdcd4"))
	_guide = _ground(Vector3(9.5, 0.02, 0.03), Vector3(-4.8, -0.004, 0), Color("ffcf3a"))
	var glint := StandardMaterial3D.new()
	glint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glint.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glint.cull_mode = BaseMaterial3D.CULL_DISABLED
	glint.no_depth_test = true
	glint.albedo_color = Color(0.75, 0.95, 1.0)
	_flash.material_override = glint
	add_child(_flash)
	_particles(_sparks, 90, 0.5, Color("ffd27a"), Vector3(0.05, 0.008, 0.008))
	_sparks.direction = Vector3(-0.6, 0.6, 0)
	_sparks.spread = 60
	_sparks.initial_velocity_min = 3.0
	_sparks.initial_velocity_max = 10.0
	_sparks.particle_flag_align_y = false
	(_sparks.mesh.material as StandardMaterial3D).shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED


func _particles(p: CPUParticles3D, amount: int, life: float, colour: Color, size: Vector3) -> void:
	p.emitting = false
	p.amount = amount
	p.lifetime = life
	p.local_coords = false
	p.scale_amount_min = 0.6
	p.scale_amount_max = 1.5
	var crumb := BoxMesh.new()
	crumb.size = size
	crumb.material = Models.paint(colour, 0.3)
	p.mesh = crumb
	p.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(p)


func _ground(size: Vector3, at: Vector3, colour: Color) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = size
	var part := MeshInstance3D.new()
	part.mesh = box
	part.position = at
	part.material_override = Models.paint(colour, 1.0)
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(part)
	return part


# --- buttons ---

func _build_controls() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var back := _back
	back.color = Color(0.93, 0.96, 0.97, 0.72)
	back.size = Vector2(330, 284)
	back.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(back)
	for item in [[_status, Vector2(14, 8), 16], [_events, Vector2(14, 172), 13]]:
		var label: Label = item[0]
		label.position = item[1]
		label.add_theme_font_size_override("font_size", item[2])
		label.add_theme_color_override("font_color", Color("16212a"))
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		layer.add_child(label)
	_stroke.width = 3.0
	_stroke.default_color = Color(0.55, 0.92, 1.0, 0.95)
	layer.add_child(_stroke)
	_hint.text = "BLADE MODE   left mouse button: drag a stroke across the car   right button: look around   B: back to normal time"
	_hint.visible = false
	_hint.add_theme_font_size_override("font_size", 16)
	_hint.add_theme_color_override("font_color", Color("0d3a52"))
	_hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(_hint)
	_hint.position = Vector2(350, 10)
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
	var rows := VBoxContainer.new()
	panel.add_child(rows)
	var row := HBoxContainer.new()
	var second := HBoxContainer.new()
	for r in [row, second]:
		r.add_theme_constant_override("separation", 14)
		rows.add_child(r)
	_go = _button("Go", 84)
	_go.pressed.connect(_let_go)
	row.add_child(_go)
	_aim = _button("Blade mode", 118)
	_aim.toggle_mode = true
	_aim.toggled.connect(_set_aim)
	row.add_child(_aim)
	_slider(row, "speed", "Speed", 0, 200, 5, 100, "%d km/h")
	_slider(row, "angle", "Car angle", -180, 180, 5, 0, "%d°")
	_slider(row, "position", "Car position", -1.2, 1.2, 0.05, 0.0, "%.2f m")
	_slider(row, "tilt", "Blade tilt", -45, 45, 5, 0, "%d°")
	_slider(row, "sharp", "Sharpness", 0, 100, 5, 85, "%d%%")
	_pause = _button("Pause", 84)
	_pause.toggle_mode = true
	_pause.toggled.connect(func(on: bool): link.send("pause %d" % int(on)))
	second.add_child(_pause)
	_choice(second, "Blade", ["Vertical", "Horizontal"], int("--lying" in OS.get_cmdline_user_args()), 92, func(n: int):
		_lying = n == 1
		_sliders.height.editable = _lying
		_place())
	_slider(second, "height", "Horizontal blade height", 0.3, 1.4, 0.05, 0.8, "%.2f m")
	_sliders.height.editable = _lying
	_choice(second, "Slow motion", PACES.map(func(p): return "Off" if p == 1 else "%d×" % p), PACES.find(_pace), 46,
		func(n: int):
			_pace = PACES[n]
			link.send("pace %d" % _pace))
	_choice(second, "Camera", VIEWS.keys(), 0, 66, func(n: int): _choose_view(VIEWS.keys()[n]))
	var shade := _button("Shadows", 84)
	shade.add_theme_font_size_override("font_size", 14)
	shade.toggle_mode = true
	shade.button_pressed = true
	shade.toggled.connect(func(on: bool): _sun.shadow_enabled = on)
	second.add_child(shade)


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


func _slider(row: Control, key: String, title: String, low: float, high: float, step: float, start: float, form: String) -> void:
	var box := _column(row, title)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var label: Label = box.get_node("Title")
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.custom_minimum_size = Vector2(80, 26)
	s.focus_mode = Control.FOCUS_NONE
	var show_value := func(v: float): label.text = title + ": " + form % v
	s.value = start
	show_value.call(start)
	s.value_changed.connect(func(v: float):
		show_value.call(v)
		_place())
	box.add_child(s)
	_sliders[key] = s
