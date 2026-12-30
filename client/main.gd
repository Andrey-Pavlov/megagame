extends Control
## Buttons and sliders. Sends commands; the simulation decides what happens.

const SPEEDS := [1, 250, 1000, 4000]
const DISTANCES := [1000, 500, 250, 100, 10, 1]
const ONE_SHOT_DISTANCE := 0.5

@onready var link: Node = $Link
@onready var state: Node = $State
@onready var flat: Control = $View
@onready var overlay: Control = $Overlay
@onready var range_3d: Node3D = $Range3D

var _wobble: HSlider
var _thickness: HSlider
var _pause: Button
var _six := true
var _in_3d := true
var _stale := false
var _close_up := "--close" in OS.get_cmdline_user_args()
var _speed_buttons := {}
var _mode_buttons: Array[Button] = []
var _view_buttons: Array[Button] = []
## Remembered for each view: [one shot, six distances].
var _pace := [1000, 1]
var _test := "--selftest" in OS.get_cmdline_user_args()


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color("dfe5e4"))
	flat.state = state
	overlay.state = state
	overlay.range_3d = range_3d
	range_3d.state = state
	state.changed.connect(func(): _stale = true)
	_build_controls()
	_show_3d("--flat" not in OS.get_cmdline_user_args())
	link.connected.connect(_on_connected)
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(40).timeout.connect(func(): _finish_test("too slow", 1))


## The 3D view costs nothing while the flat view is shown.
func _show_3d(on: bool) -> void:
	_in_3d = on
	get_viewport().disable_3d = not on
	range_3d.visible = on
	overlay.visible = on
	flat.visible = not on
	_view_buttons[int(on)].button_pressed = true
	_stale = true


func _process(_delta: float) -> void:
	if _stale:
		_stale = false
		if _in_3d:
			range_3d.refresh()
			if _close_up and state.blocks.size() == DISTANCES.size():
				_close_up = false
				overlay.select(3)
			overlay.queue_redraw()
		else:
			flat.queue_redraw()


func _on_connected() -> void:
	# Start options for recording clips: "-- --slow" and "-- --one".
	var options := OS.get_cmdline_user_args()
	if "--slow" in options:
		_pace[1] = 250
	_mode_buttons[int("--one" not in options)].button_pressed = true
	_show_mode("--one" not in options)


func _on_failed(reason: String) -> void:
	state.show_problem(reason)
	if _test:
		_finish_test(reason, 1)


func _on_line(words: PackedStringArray) -> void:
	state.receive(words)
	if _test and words[0] == "event" and words[1] == "block_settled":
		if not state.all_went_through():
			_finish_test("a bullet did not go through", 1)
		elif not range_3d.matches_state():
			_finish_test("the 3D picture differs from the simulation", 1)
		elif _six:
			_pace[0] = 250
			_show_mode(false)
		else:
			_finish_test("six distances and one shot went through, and the 3D picture matches", 0)


func _finish_test(text: String, code: int) -> void:
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


func _fire() -> void:
	_pause.button_pressed = false
	link.send("clear")
	var distances := DISTANCES if _six else [ONE_SHOT_DISTANCE]
	for i in distances.size():
		link.send("add_block %.3f %.3f" % [distances[i], _thickness.value / 100.0])
		link.send("fire %d %.5f %d" % [i, deg_to_rad(_wobble.value), i])


func _show_mode(six: bool) -> void:
	if six != _six:
		overlay.select(-1)
	_six = six
	_set_pace(_pace[int(six)])
	_fire()


func _set_pace(slower: int) -> void:
	_pace[int(_six)] = slower
	_speed_buttons[slower].button_pressed = true
	link.send("pace %d" % slower)


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_pressed() and not event.is_echo():
		if event.keycode == KEY_SPACE:
			_fire()
		elif event.keycode == KEY_P:
			_pause.button_pressed = not _pause.button_pressed


func _build_controls() -> void:
	var panel := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color("233038")
	style.content_margin_left = 24
	style.content_margin_right = 24
	panel.add_theme_stylebox_override("panel", style)
	add_child(panel)
	panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	panel.offset_top = -92

	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 18)
	panel.add_child(row)

	var shoot := _button("Fire", 100)
	shoot.pressed.connect(_fire)
	row.add_child(shoot)

	_pause = _button("Pause", 90)
	_pause.toggle_mode = true
	_pause.toggled.connect(func(on: bool): link.send("pause %d" % int(on)))
	row.add_child(_pause)

	var modes := _choice(_column(row, "Test"))
	var six := _toggle(modes, "Six distances", 118)
	var one := _toggle(modes, "One shot", 88)
	six.pressed.connect(_show_mode.bind(true))
	one.pressed.connect(_show_mode.bind(false))
	_mode_buttons = [one, six]

	var views := _choice(_column(row, "View"))
	_view_buttons = [_toggle(views, "2D", 40), _toggle(views, "3D", 40)]
	_view_buttons[0].pressed.connect(_show_3d.bind(false))
	_view_buttons[1].pressed.connect(_show_3d.bind(true))

	_wobble = _slider(row, "Wobble", 0.0, 5.0, 0.1, 0.3, "%.1f°")
	_thickness = _slider(row, "Gel", 10, 100, 5, 50, "%d cm")

	var speeds := _choice(_column(row, "Slow motion at gel"))
	for slower in SPEEDS:
		var b := _toggle(speeds, "Off" if slower == 1 else "%d×" % slower, 56)
		b.pressed.connect(_set_pace.bind(slower))
		_speed_buttons[slower] = b


## A row of buttons of which one is always on.
func _choice(box: Control) -> HBoxContainer:
	var choice := HBoxContainer.new()
	choice.set_meta("group", ButtonGroup.new())
	box.add_child(choice)
	return choice


func _toggle(choice: Control, text: String, width: int) -> Button:
	var b := _button(text, width)
	b.custom_minimum_size.y = 34
	b.add_theme_font_size_override("font_size", 16)
	b.toggle_mode = true
	b.button_group = choice.get_meta("group")
	choice.add_child(b)
	return b


func _button(text: String, width: int) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(width, 48)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 18)
	return b


func _column(row: Control, title: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var label := Label.new()
	label.text = title
	label.name = "Title"
	box.add_child(label)
	row.add_child(box)
	return box


func _slider(row: Control, title: String, low: float, high: float, step: float, start: float, form: String) -> HSlider:
	var box := _column(row, title)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var label: Label = box.get_node("Title")
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.custom_minimum_size.y = 34
	s.focus_mode = Control.FOCUS_NONE
	var show_value := func(v: float): label.text = title + ": " + form % v
	s.value_changed.connect(show_value)
	s.value = start
	show_value.call(start)
	box.add_child(s)
	return s
