extends Control
## Buttons and sliders. Sends commands; the simulation decides what happens.

const SPEEDS := [250, 1000, 4000]

@onready var link: Node = $Link
@onready var view: Control = $View

var _wobble: HSlider
var _thickness: HSlider
var _pause: Button
var _test := "--selftest" in OS.get_cmdline_user_args()


func _ready() -> void:
	RenderingServer.set_default_clear_color(Color("dfe5e4"))
	_build_controls()
	link.connected.connect(_on_connected)
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(40).timeout.connect(func(): _finish_test("too slow", 1))


func _on_connected() -> void:
	if _test:
		link.send("pace 250")
	_fire()


func _on_failed(reason: String) -> void:
	view.show_problem(reason)
	if _test:
		_finish_test(reason, 1)


func _on_line(words: PackedStringArray) -> void:
	view.receive(words)
	if _test and words[0] == "event" and words[1] == "block_settled":
		var ok: bool = view.exit_speed() > 0.0
		_finish_test("bullet left the gel at %.0f m/s" % view.exit_speed(), 0 if ok else 1)


func _finish_test(text: String, code: int) -> void:
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


func _fire() -> void:
	_pause.button_pressed = false
	link.send("new_block %.3f" % (_thickness.value / 100.0))
	link.send("fire %.5f" % deg_to_rad(_wobble.value))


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
	row.add_theme_constant_override("separation", 28)
	panel.add_child(row)

	var shoot := _button("Fire", 120)
	shoot.pressed.connect(_fire)
	row.add_child(shoot)

	_pause = _button("Pause", 100)
	_pause.toggle_mode = true
	_pause.toggled.connect(func(on: bool): link.send("pause %d" % int(on)))
	row.add_child(_pause)

	_wobble = _slider(row, "Wobble on arrival", 0.0, 4.0, 0.1, 0.2, "%.1f°")
	_thickness = _slider(row, "Gel thickness", 10, 100, 5, 50, "%d cm")

	var box := _column(row, "Slow motion")
	var speeds := HBoxContainer.new()
	var group := ButtonGroup.new()
	for s in SPEEDS:
		var b := _button("%d×" % s, 66)
		b.custom_minimum_size.y = 34
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = s == 1000
		b.pressed.connect(func(): link.send("pace %d" % s))
		speeds.add_child(b)
	box.add_child(speeds)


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
