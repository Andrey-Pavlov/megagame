extends Control
## Everything one reads and clicks in "Save the ship": the goal at the top, the
## problems on the left, the chosen room and its orders on the right, time at the
## bottom, and the guide for the first game. It only shows and asks; the
## simulation decides.

signal order(what: int, which: int)
signal answer(call: int, which: int)
signal picked(room: int)
signal hold(on: bool)
signal hurry(on: bool)
signal play(hit: int, level: int, watch: bool)
signal again(other_captain: bool)
signal menu
signal free_play
signal outside(on: bool)
signal leave

const Calls := preload("res://ships/calls.gd")
const Report := preload("res://ships/report.gd")
const Marks := preload("res://ships/marks.gd")
const Helm := preload("res://ships/helm.gd")

const BACK := Color(0.035, 0.06, 0.085, 0.9)
const LINE := Color("2c4657")
const TEXT := Color("e9f1f5")
const SOFT := Color("9fb3bf")
const GOOD := Color("73ff99")
const WARN := Color("ffb347")
const BAD := Color("ff5d6c")
const BLUE := Color("58b7e8")
const PODS := Color("ff9a50")
const SIDE := 292

const HITS := [
	["Another ship", ["Slow", "Medium", "Fast"]],
	["Meteor", ["4 m", "9 m", "20 m"]],
	["Shells", ["4", "12", "30"]],
	["Rail shots", ["3", "8", "20"]],
	["Explosive shells", ["3", "8", "20"]],
	["Cannon shells", ["25", "70", "160"]],
	["Giant rock ahead", ["30 m", "50 m", "80 m"]],
]
const LEGEND := [
	[["room", "3f9ccc", "air"], ["room", "c2455a", "air leaving"], ["room", "2a1218", "no air"], ["room", "ff7a1a", "fire"],
		["stripes", "", "does not obey"], ["person", "fff3c4", "person"], ["person", "ff3b3b", "suffocating"]],
	[["!", "ffd21f", "calls you"], ["?", "7d8894", "no signal"], ["P", "ff9a50", "escape pods"], ["S", "dfe8ee", "spacesuits"],
		["C", "4dffb0", "you live here"], ["wall", "", "shuts a bulkhead"]],
]
const HARD := ["Light", "Medium", "Heavy"]

var marks: Control
var rooms := PackedFloat32Array()
var sensed := PackedFloat32Array()
var bulkheads := PackedFloat32Array()
var inside: Node3D
var ship: Node3D
var chosen := -1
var guided := true
var advice := [-1, 0]
var paused := false
## How much higher the decks are drawn when one looks inside, to see between them.
var pulled := 1.7
## Solid shells near the fuel: without orders everybody dies, with good ones nearly all live.
var hit := 2
var level := 0
var calls := Calls.new()
var report := Report.new()
var adviser := false
var helm := Helm.new()
## The player has read who steers.
var _met := false

var _score := Label.new()
var _bar := Control.new()
var _shares := [1.0, 0.0, 0.0, 0.0]
var _left := Label.new()
var _computer := Label.new()
## The one thing to do next.
var _now := Label.new()
var _legend := Control.new()
var _game := Control.new()
var _alerts := VBoxContainer.new()
var _alert_rows: Array[Button] = []
var _alert_rooms := []
var _problem_rooms := []
var _alert_wait := 0.0
var _quiet := Label.new()
var _more := Label.new()
## The room of the problem under the mouse.
var pointed := -1
var _call_title: Label
var _card := PanelContainer.new()
var _card_name := Label.new()
var _card_state := RichTextLabel.new()
var _card_acts := {}
var _ship_acts := {}
var _advice := PanelContainer.new()
var _advice_text := Label.new()
var _advice_seen := 0.0
var _advice_on := true
var _pause: Button
var _slow: Button
var _fast: Button
var _pace := Label.new()
var _toast := Label.new()
var _toast_left := 0.0
var _net_buttons := {}
var _net_about := Label.new()
var _outside: Button
var _tip := PanelContainer.new()
var _tip_title := Label.new()
var _tip_text := Label.new()
var _start := PanelContainer.new()
var _hit_buttons: Array[Button] = []
var _hit_abouts: Array[Label] = []
var _level_buttons: Array[Button] = []
var _guide_button: CheckBox
var _end := PanelContainer.new()
var _end_title := Label.new()
var _end_lines := VBoxContainer.new()
var _end_hint := Label.new()
var _end_more: Button
var _end_captain: Button
var _pages := PanelContainer.new()

var _guide := PanelContainer.new()
var _guide_title := Label.new()
var _guide_text := Label.new()
var _guide_next: Button
var _guide_count := Label.new()
var _arrow := Control.new()
var _step := -1
var _waiting_for := ""
var _told := {}
var _turned := 0.0


static func box(paint: Color, edge := Color.TRANSPARENT, pad := 10) -> StyleBoxFlat:
	var b := StyleBoxFlat.new()
	b.bg_color = paint
	b.set_corner_radius_all(6)
	b.set_content_margin_all(pad)
	if edge.a > 0.0:
		b.border_color = edge
		b.set_border_width_all(1)
	return b


static func look() -> Theme:
	var t := Theme.new()
	t.default_font_size = 15
	t.set_color("font_color", "Label", TEXT)
	for kind in ["Button", "OptionButton"]:
		t.set_stylebox("normal", kind, box(Color("17303f"), LINE, 8))
		t.set_stylebox("hover", kind, box(Color("24495e"), BLUE, 8))
		t.set_stylebox("pressed", kind, box(Color("2f6f93"), BLUE, 8))
		t.set_stylebox("hover_pressed", kind, box(Color("3a82ab"), BLUE, 8))
		t.set_stylebox("disabled", kind, box(Color("10181e"), Color("1c2830"), 8))
		t.set_stylebox("focus", kind, StyleBoxEmpty.new())
		for c in ["font_color", "font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
			t.set_color(c, kind, TEXT)
		t.set_color("font_disabled_color", kind, Color("5d6c76"))
	for kind in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		t.set_stylebox(kind, "CheckBox", StyleBoxEmpty.new())
	t.set_stylebox("panel", "PanelContainer", box(BACK, LINE, 12))
	t.set_stylebox("panel", "TooltipPanel", box(Color("0a1218"), BLUE, 8))
	return t


func _label(into: Control, text: String, big := 15, paint := TEXT, wide := 0) -> Label:
	var l := Label.new()
	return _dress(l, into, text, big, paint, wide)


func _dress(l: Label, into: Control, text: String, big := 15, paint := TEXT, wide := 0) -> Label:
	l.text = text
	l.add_theme_font_size_override("font_size", big)
	l.add_theme_color_override("font_color", paint)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if wide > 0:
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size.x = wide
	into.add_child(l)
	return l


func _plain(into: Control, text: String, wide: int, act: Callable, toggle := false) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(wide, 36)
	b.focus_mode = Control.FOCUS_NONE
	b.toggle_mode = toggle
	if toggle:
		b.toggled.connect(act)
	else:
		b.pressed.connect(act)
	into.add_child(b)
	return b


## A button that says what it does in a second line.
func _act(into: Control, key: String, act: Callable) -> Dictionary:
	var b := Button.new()
	b.focus_mode = Control.FOCUS_NONE
	b.custom_minimum_size = Vector2(0, 52)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.pressed.connect(act)
	into.add_child(b)
	var row := HBoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 7)
	row.add_theme_constant_override("separation", 9)
	b.add_child(row)
	var number := _label(row, key, 14, BLUE)
	number.visible = key != ""
	var rows := VBoxContainer.new()
	rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", -2)
	row.add_child(rows)
	return {button = b, title = _label(rows, "", 15), about = _label(rows, "", 12, SOFT), key = number, text = ""}


func _say(a: Dictionary, title: String, about: String, can: bool, on := false, paint := TEXT, hint := false) -> void:
	var b: Button = a.button
	b.disabled = not can
	a.title.text = title + ("   suggested" if hint and can else "")
	a.about.text = about
	a.title.add_theme_color_override("font_color", (GOOD if hint else paint) if can else Color("6d7c86"))
	a.about.add_theme_color_override("font_color", SOFT if can else Color("586670"))
	var look_now := "%s%s" % [on, hint and can]
	if a.text != look_now:
		a.text = look_now
		b.add_theme_stylebox_override("normal", box(Color("23506a") if on else Color("17303f"), GOOD if hint and can else (BLUE if on else LINE), 8))


func _init() -> void:
	theme = look()
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_game.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_game.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_game)
	_build_top()
	_build_left()
	_build_right()
	_build_bottom()
	_build_tip()
	_build_end()
	_build_start()
	_build_guide()
	_build_pages()
	show_game(false)


func _pin(c: Control, preset: int, offset: Vector2) -> void:
	c.set_anchors_and_offsets_preset(preset, Control.PRESET_MODE_MINSIZE)
	c.grow_horizontal = [Control.GROW_DIRECTION_END, Control.GROW_DIRECTION_BEGIN, Control.GROW_DIRECTION_BOTH][0 if c.anchor_left == 0.0 else (1 if c.anchor_left == 1.0 else 2)]
	c.grow_vertical = [Control.GROW_DIRECTION_END, Control.GROW_DIRECTION_BEGIN, Control.GROW_DIRECTION_BOTH][0 if c.anchor_top == 0.0 else (1 if c.anchor_top == 1.0 else 2)]
	c.position += offset


# --- top: the goal ---

func _build_top() -> void:
	var panel := PanelContainer.new()
	_game.add_child(panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 5)
	panel.add_child(rows)
	var row := HBoxContainer.new()
	rows.add_child(row)
	_dress(_score, row, "", 20)
	_score.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_dress(_left, row, "", 20, WARN)
	_bar.custom_minimum_size = Vector2(560, 12)
	_bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_bar.draw.connect(_draw_bar)
	rows.add_child(_bar)
	_dress(_now, rows, "", 16, GOOD)
	_dress(_computer, rows, "", 13, SOFT)
	_pin(panel, Control.PRESET_CENTER_TOP, Vector2(0, 10))
	_dress(_toast, _game, "", 16, WARN)
	_toast.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.9))
	_toast.add_theme_constant_override("outline_size", 6)
	_toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_toast.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	_toast.offset_top = 134
	var corner := HBoxContainer.new()
	corner.add_theme_constant_override("separation", 6)
	_game.add_child(corner)
	_plain(corner, "Help", 60, func(): show_pages(true)).tooltip_text = "How everything works, on one page"
	_plain(corner, "Menu", 60, func(): menu.emit()).tooltip_text = "Choose another attack (Esc)"
	_pin(corner, Control.PRESET_TOP_RIGHT, Vector2(-12, 12))


func _draw_bar() -> void:
	var x := 0.0
	var wide := _bar.size.x
	_bar.draw_rect(Rect2(0, 0, wide, _bar.size.y), Color("10181e"))
	for n in 4:
		var w: float = _shares[n] * wide
		_bar.draw_rect(Rect2(x, 0, maxf(w - 1.0, 0.0), _bar.size.y), [GOOD, PODS, BAD, Color("4a525a")][n])
		x += w


# --- left: what is wrong ---

func _build_left() -> void:
	var rows := VBoxContainer.new()
	rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	rows.add_theme_constant_override("separation", 6)
	rows.custom_minimum_size.x = SIDE
	_game.add_child(rows)
	rows.position = Vector2(12, 12)
	rows.add_child(helm)
	helm.forget()
	_label(rows, "PROBLEMS, worst first", 13, SOFT)
	_alerts.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_alerts.add_theme_constant_override("separation", 4)
	rows.add_child(_alerts)
	for n in 3:
		var b := Button.new()
		b.focus_mode = Control.FOCUS_NONE
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.custom_minimum_size = Vector2(SIDE, 46)
		b.add_theme_font_size_override("font_size", 14)
		b.pressed.connect(func(): if n < _alert_rooms.size(): picked.emit(_alert_rooms[n]))
		b.mouse_entered.connect(func(): pointed = _alert_rooms[n] if n < _alert_rooms.size() else -1)
		b.mouse_exited.connect(func(): pointed = -1)
		_alerts.add_child(b)
		_alert_rows.append(b)
	_dress(_more, _alerts, "", 13, SOFT)
	_dress(_quiet, _alerts, "Nothing wrong yet.", 15, GOOD)
	_call_title = _label(rows, "RADIO, people ask for help", 13, SOFT)
	rows.add_child(calls)
	calls.answer.connect(func(call: int, which: int):
		answer.emit(call, which)
		_did("answer"))


## Fills the list of problems from what the sensors say.
func _find_problems() -> void:
	var list := []
	for r in ship.boxes:
		if ship.tanks[r] or not inside.has(r):
			continue
		var s: Array = inside.state(r)
		if s[3]:
			list.append([20, r, "NO SIGNAL", "its sensors are broken", SOFT])
			continue
		var people: int = inside.people(r)
		var without := int(rooms[r * 3 + 1]) if rooms.size() > r * 3 + 1 else 0
		var who := "nobody inside" if people == 0 else Calls.people(people) + " inside"
		if s[2] > 0.5:
			list.append([100 + people * 6 + minf(s[2], 40.0), r, "FIRE", who, Marks.FIRE])
		elif without > 0:
			list.append([130 + without * 8, r, "NO AIR", "%s suffocating" % Calls.people(without), BAD])
		elif s[0] < 0.75 and people > 0:
			list.append([90 + people * 6, r, "AIR LEAVING", "%d%% left, %s" % [roundi(s[0] * 100), who], BAD])
		elif s[0] < 0.75:
			list.append([40, r, "EMPTY OF AIR" if s[0] < 0.1 else "AIR LEAVING", "nobody inside. Keep its doors shut", BLUE])
	list.sort_custom(func(a, b): return a[0] > b[0])
	_problem_rooms = list.map(func(p): return p[1])
	_alert_rooms = list.slice(0, 3).map(func(p): return p[1])
	var shown := 2 if helm.visible else 3
	for n in _alert_rows.size():
		var b := _alert_rows[n]
		b.visible = n < mini(list.size(), shown)
		if b.visible:
			var p: Array = list[n]
			b.text = "%s: %s\n%s" % [p[2], ship.place_name(p[1]), p[3]]
			if b.get_meta("paint", Color.BLACK) != p[4] or b.get_meta("on", false) != (p[1] == chosen):
				b.set_meta("paint", p[4])
				b.set_meta("on", p[1] == chosen)
				var style := box(Color("2a3f4c") if p[1] == chosen else BACK, Color.TRANSPARENT, 7)
				style.border_color = p[4]
				style.border_width_left = 5
				b.add_theme_stylebox_override("normal", style)
	_quiet.visible = list.is_empty()
	_more.visible = list.size() > shown
	_more.text = "and %d more" % (list.size() - shown)


# --- right: the chosen room, and orders for the whole ship ---

func _build_right() -> void:
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 8)
	rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_game.add_child(rows)
	rows.custom_minimum_size.x = SIDE
	rows.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE)
	rows.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	rows.offset_right = -12
	rows.offset_left = -12 - SIDE
	rows.offset_top = 60
	rows.add_child(_card)
	var inner := VBoxContainer.new()
	inner.add_theme_constant_override("separation", 6)
	_card.add_child(inner)
	_dress(_card_name, inner, "", 18)
	_card_state.bbcode_enabled = true
	_card_state.fit_content = true
	_card_state.scroll_active = false
	_card_state.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_card_state.custom_minimum_size.x = SIDE - 24
	_card_state.add_theme_font_size_override("normal_font_size", 14)
	inner.add_child(_card_state)
	var keys := 1
	for what in ["doors", "section", "water", "air", "hatch"]:
		_card_acts[what] = _act(inner, str(keys), func(): do(what))
		keys += 1
	var whole := PanelContainer.new()
	rows.add_child(whole)
	inner = VBoxContainer.new()
	inner.add_theme_constant_override("separation", 6)
	whole.add_child(inner)
	_label(inner, "WHOLE SHIP", 13, SOFT)
	for what in ["fans", "valve", "abandon"]:
		_ship_acts[what] = _act(inner, "", func(): do(what))


func _walls_of(r: int) -> Array:
	var b: Array = ship.boxes[r]
	var out := []
	var before := -1
	var after := -1
	for n in bulkheads.size() / 3:
		if bulkheads[n * 3] <= b[0].x - b[1].x * 0.5 + 0.6:
			before = n
		elif after < 0 and bulkheads[n * 3] >= b[0].x + b[1].x * 0.5 - 0.6:
			after = n
	for n in [before, after]:
		if n >= 0:
			out.append(n)
	return out


## Gives one of the orders of the card or of the whole ship.
func do(what: String) -> void:
	var can: Dictionary = _card_acts.get(what, _ship_acts.get(what, {}))
	if can.is_empty() or can.button.disabled:
		return
	match what:
		"doors": order.emit(1, chosen)
		"hatch": order.emit(2, chosen)
		"air": order.emit(7, chosen)
		"water": order.emit(8, chosen)
		"section":
			var walls := _walls_of(chosen)
			var shut := not _all_shut(walls)
			for n in walls:
				if (bulkheads[n * 3 + 1] > 0.2) != shut:
					order.emit(0, n)
		"valve": order.emit(3, 0)
		"abandon": order.emit(4, 0)
		"fans": order.emit(9, 0)
	_did("order")


func _all_shut(walls: Array) -> bool:
	return walls.all(func(n): return bulkheads[n * 3 + 1] > 0.2)


func choose(r: int) -> void:
	chosen = r
	_alert_wait = 0.0
	if r >= 0:
		_did("pick")
	write_card()


func write_card() -> void:
	var some: bool = chosen >= 0 and ship != null and ship.names.has(chosen)
	for a in _card_acts.values():
		a.button.visible = some and not ship.tanks[chosen]
	if not some:
		_card_name.text = "No room chosen"
		_card_state.text = "[color=#9fb3bf]Click a room in the ship, or a problem on the left.[/color]"
		return
	var r := chosen
	_card_name.text = ship.place_name(r)
	if ship.tanks[r]:
		var full: float = ship.values[r * 8 + 6] if ship.values.size() > r * 8 + 6 else 0.0
		_card_state.text = ("%d%% full. " % roundi(full * 100) if ship.kinds[r] != "oxygen" else "") + {
			"fuel": "If it leaks it burns. Shut the fuel valve below to stop the flow; the engine stops too.",
			"water": "Feeds the sprinklers and cools the reactor.", "oxygen": "Air for the rooms you send oxygen to."}.get(ship.kinds[r], "")
		return
	var s: Array = inside.state(r)
	var f: int = inside.flags(r)
	var people: int = inside.people(r)
	var dark: bool = inside.dark(r)
	var text := ""
	if s[3]:
		text = "[color=#ffb347]Its sensors are silent. Nobody knows what goes on here.[/color]"
	else:
		text = "Air [color=%s]%d%%[/color]     %d °C     %s" % ["#73ff99" if s[0] > 0.75 else "#ff5d6c", roundi(s[0] * 100), roundi(s[1] - 273), Calls.people(people)]
		if s[2] > 0.5:
			text += "\n[color=#ff7a1a]On fire[/color]"
	if dark:
		text += "\n[color=#ffb347]No cable or no power: it does not obey.[/color]"
	_card_state.text = text
	var hints := {1: "doors", 2: "hatch", 7: "air", 8: "water"}
	var hint: String = hints.get(advice[0], "") if advice[1] == r and _advice_on else ""
	var shut := f & 1 != 0
	_say(_card_acts.doors, "Open the doors" if shut else "Shut the doors", "Lets people through again" if shut else "Keeps the air in, and the people too", f & 5 != 0 and not dark, shut, TEXT, hint == "doors")
	var walls := _walls_of(r)
	var all := not walls.is_empty() and _all_shut(walls)
	var can := walls.any(func(n): return bulkheads[n * 3 + 2] > 0.5)
	var wall_hint: bool = advice[0] == 0 and advice[1] in walls and not all and _advice_on
	_say(_card_acts.section, "Open this section" if all else "Seal this section", "Through the bulkheads on both sides", can, all, TEXT, wall_hint)
	_say(_card_acts.water, "Stop the sprinklers" if f & 128 else "Sprinklers", "Put out fire. Water carries current", not dark, f & 128 != 0, TEXT, hint == "water")
	_say(_card_acts.air, "Stop the oxygen" if f & 64 else "Send oxygen", "Air for people, but it feeds a fire", not dark, f & 64 != 0, TEXT, hint == "air")
	_say(_card_acts.hatch, "Shut the hatch" if f & 2 else "Open hatch to space", ("Kills fire. Kills the %d inside too!" % people if people > 0 else "No air, no fire. Nobody is inside") if f & 2 == 0 else "Air can come back",
		f & 10 != 0 and not dark, f & 2 != 0, BAD if people > 0 and f & 2 == 0 else TEXT, hint == "hatch")
	if f & 10 == 0 and not dark:
		_card_acts.hatch.about.text = "This room has no hatch that works"


# --- bottom: time, advice, pipes ---

func _build_bottom() -> void:
	var middle := VBoxContainer.new()
	middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
	middle.alignment = BoxContainer.ALIGNMENT_END
	middle.add_theme_constant_override("separation", 8)
	_game.add_child(middle)
	_advice.add_theme_stylebox_override("panel", box(Color(0.04, 0.13, 0.09, 0.94), GOOD, 8))
	_advice.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	middle.add_child(_advice)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	_advice.add_child(row)
	_dress(_advice_text, row, "", 15)
	_plain(row, "Do it  (Enter)", 110, take_advice)
	_legend.custom_minimum_size = Vector2(640, 42)
	_legend.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_legend.draw.connect(_draw_legend)
	_legend.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	middle.add_child(_legend)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", box(BACK, LINE, 8))
	panel.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	middle.add_child(panel)
	row = HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	panel.add_child(row)
	_pause = _plain(row, "Pause", 90, func(on: bool): set_paused(on), true)
	_pause.tooltip_text = "Stop time and think. You can still give orders. (Space)"
	_slow = _plain(row, "Slow", 70, func(): set_hurry(false))
	_slow.tooltip_text = "Time slows down by itself when much happens"
	_fast = _plain(row, "Fast", 70, func(): set_hurry(true))
	_fast.tooltip_text = "Less slow motion (F)"
	_slow.toggle_mode = true
	_fast.toggle_mode = true
	_slow.button_pressed = true
	_dress(_pace, row, "", 14, SOFT)
	_pace.custom_minimum_size.x = 118
	_pace.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_outside = _plain(row, "Outside", 76, func(on: bool): outside.emit(on), true)
	_outside.tooltip_text = "The real ship with its skin on (Tab)"
	var apart := HSlider.new()
	apart.min_value = 0.0
	apart.max_value = 4.0
	apart.step = 0.1
	apart.value = 1.7
	apart.focus_mode = Control.FOCUS_NONE
	apart.custom_minimum_size.x = 90
	apart.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	apart.tooltip_text = "Pulls the decks apart, to see every room"
	apart.value_changed.connect(func(v: float): pulled = v)
	_label(row, "Decks apart", 14, SOFT).size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(apart)
	_pin(middle, Control.PRESET_CENTER_BOTTOM, Vector2(0, -12))
	var corner := VBoxContainer.new()
	corner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	corner.add_theme_constant_override("separation", 5)
	_game.add_child(corner)
	_dress(_net_about, corner, "SHOW PIPES AND CABLES", 13, SOFT, SIDE)
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 5)
	grid.add_theme_constant_override("v_separation", 5)
	corner.add_child(grid)
	for what in Marks.NETS:
		var b := _plain(grid, what, 94, func(on: bool): show_net(what if on else ""), true)
		b.custom_minimum_size.y = 32
		b.add_theme_font_size_override("font_size", 14)
		_net_buttons[what] = b
	_pin(corner, Control.PRESET_BOTTOM_LEFT, Vector2(12, -12))


## What every colour and sign in the ship means, drawn just as it looks there.
func _draw_legend() -> void:
	var font := get_theme_default_font()
	_legend.draw_style_box(box(Color(BACK, 0.75), LINE, 0), Rect2(Vector2.ZERO, _legend.size))
	for line in 2:
		var x := 10.0
		var y := 12.0 + 19.0 * line
		for item in LEGEND[line]:
			var at := Vector2(x + 6, y)
			match item[0]:
				"room":
					_legend.draw_rect(Rect2(at - Vector2(6, 5), Vector2(12, 10)), Color(item[1]))
					_legend.draw_rect(Rect2(at - Vector2(6, 5), Vector2(12, 10)), Color(1, 1, 1, 0.5), false, 1.0)
				"person":
					_legend.draw_line(at - Vector2(0, 3), at + Vector2(0, 3), Color(item[1]), 5.0)
				"stripes":
					_legend.draw_rect(Rect2(at - Vector2(6, 5), Vector2(12, 10)), Color("23566e"))
					for n in 3:
						_legend.draw_line(at + Vector2(-5 + n * 4, 5), at + Vector2(-2 + n * 4, -5), Color(0, 0, 0, 0.8), 2.0)
				"wall":
					_legend.draw_rect(Rect2(at - Vector2(6, 6), Vector2(12, 12)), Color("7fb6d6"), false, 1.5)
					_legend.draw_rect(Rect2(at + Vector2(-4, -3), Vector2(2, 7)), Color.WHITE)
					_legend.draw_rect(Rect2(at + Vector2(2, -3), Vector2(2, 7)), Color.WHITE)
				_:
					_legend.draw_circle(at, 7.0, Color(item[1]))
					var wide := font.get_string_size(item[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 11).x
					_legend.draw_string(font, at + Vector2(-wide * 0.5, 4), item[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 11, Color.BLACK)
			_legend.draw_string(font, Vector2(x + 17, y + 5), item[2], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, TEXT)
			x += 17 + font.get_string_size(item[2], HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x + 13


func show_net(what: String) -> void:
	marks.shown = what
	for n in _net_buttons:
		_net_buttons[n].set_pressed_no_signal(n == what)
	_net_about.text = marks.about("system", what) + " Red cross: cut." if what != "" else "SHOW PIPES AND CABLES"


func set_paused(on: bool) -> void:
	paused = on
	_pause.set_pressed_no_signal(on)
	_pause.text = "Go on" if on else "Pause"
	_send_hold()


func set_hurry(on: bool) -> void:
	_slow.set_pressed_no_signal(not on)
	_fast.set_pressed_no_signal(on)
	hurry.emit(on)


func is_fast() -> bool:
	return _fast.button_pressed


func set_outside(on: bool) -> void:
	_outside.set_pressed_no_signal(on)


## Time stands still while one reads.
func _send_hold() -> void:
	hold.emit(paused or _waiting_for != "" or _start.visible or _pages.visible)


func take_advice() -> void:
	if advice[0] >= 0 and _advice.visible:
		order.emit(advice[0], advice[1])
		advice = [-1, 0]
		_advice.visible = false
		_did("order")


func advised(what: int, which: int) -> void:
	if what >= 0:
		_advice_seen = 0.35
		advice = [what, which]
		var text := Calls.words(PackedFloat32Array([what, which, 1]), ship.names)
		_advice_text.text = "The computer suggests: " + text
	elif _advice_seen <= 0.0:
		advice = [-1, 0]
	_advice.visible = _advice_on and advice[0] >= 0 and not adviser and (_waiting_for == "" or _guide.get_meta("at", "") == "advice")


func toast(text: String) -> void:
	_toast.text = text
	_toast_left = 3.5


# --- under the mouse ---

func _build_tip() -> void:
	_tip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tip.add_theme_stylebox_override("panel", box(Color(0.02, 0.04, 0.06, 0.93), BLUE, 7))
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 1)
	_tip.add_child(rows)
	_dress(_tip_title, rows, "", 15, BLUE)
	_dress(_tip_text, rows, "", 14, TEXT, 290)
	_game.add_child(_tip)


func tip(what: Dictionary, at: Vector2) -> void:
	_tip.visible = not what.is_empty()
	if not _tip.visible:
		return
	_tip_title.text = what.title
	_tip_text.text = what.text
	_tip_text.visible = what.text != ""
	_tip.reset_size()
	var to := at + Vector2(18, 18)
	if to.x + _tip.size.x > size.x - 8:
		to.x = at.x - _tip.size.x - 14
	if to.y + _tip.size.y > size.y - 8:
		to.y = at.y - _tip.size.y - 14
	_tip.position = to


# --- start and end ---

func _build_start() -> void:
	add_child(_start)
	_start.add_theme_stylebox_override("panel", box(Color(BACK, 0.94), LINE, 16))
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_start.add_child(rows)
	_label(rows, "Save the ship", 36)
	_label(rows, "You are the ship's computer. Something is about to hit you. Keep as many of the 138 people alive as you can: in rooms with air, or in escape pods.", 17, SOFT, 740)
	_label(rows, "What hits you", 15, BLUE)
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 8)
	grid.add_theme_constant_override("v_separation", 8)
	rows.add_child(grid)
	var one := ButtonGroup.new()
	for i in HITS.size():
		var a := _act(grid, "", func(): _set_hit(i, level))
		a.title.text = HITS[i][0]
		_hit_abouts.append(a.about)
		var b: Button = a.button
		b.custom_minimum_size = Vector2(242, 56)
		b.toggle_mode = true
		b.button_group = one
		_hit_buttons.append(b)
	_label(rows, "How hard", 15, BLUE)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	rows.add_child(row)
	var two := ButtonGroup.new()
	for i in 3:
		var b := _plain(row, "", 242, func(): _set_hit(hit, i))
		b.toggle_mode = true
		b.button_group = two
		_level_buttons.append(b)
	_guide_button = CheckBox.new()
	_guide_button.text = "Guide me through my first game"
	_guide_button.button_pressed = true
	_guide_button.focus_mode = Control.FOCUS_NONE
	_guide_button.add_theme_font_size_override("font_size", 16)
	rows.add_child(_guide_button)
	row = HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	rows.add_child(row)
	var go := _plain(row, "PLAY", 242, func(): _begin(false))
	go.custom_minimum_size.y = 52
	go.add_theme_font_size_override("font_size", 22)
	go.add_theme_stylebox_override("normal", box(Color("1f7a45"), GOOD, 8))
	go.add_theme_stylebox_override("hover", box(Color("28a05a"), GOOD, 8))
	for item in [["Watch the computer play", func(): _begin(true)], ["Crash test, no game", func(): free_play.emit()]]:
		_plain(row, item[0], 242, item[1]).custom_minimum_size.y = 52
	_pin(_start, Control.PRESET_CENTER, Vector2.ZERO)
	_set_hit(hit, level)


## The words have come from the simulation program.
func explain() -> void:
	for n in _net_buttons:
		_net_buttons[n].tooltip_text = marks.about("system", n)
	for i in _hit_abouts.size():
		_hit_abouts[i].text = marks.about("attack", str(i))
	helm.tooltip_text = marks.about("bridge", "captain") + "\n" + marks.about("bridge", "radar") + "\n" + marks.about("bridge", "engine")


func _set_hit(which: int, hard: int) -> void:
	hit = which
	level = hard
	for i in _hit_buttons.size():
		_hit_buttons[i].set_pressed_no_signal(i == hit)
	for i in 3:
		_level_buttons[i].text = "%s: %s" % [HARD[i], HITS[hit][1][i]]
		_level_buttons[i].set_pressed_no_signal(i == level)


func _begin(watch: bool) -> void:
	guided = _guide_button.button_pressed and not watch
	_guide_button.button_pressed = false
	adviser = watch
	play.emit(hit, level, watch)


func show_start(on: bool) -> void:
	_start.visible = on
	_game.visible = not on
	_end.visible = false
	_stop_guide()
	_send_hold()


func starting() -> bool:
	return _start.visible


func show_game(on: bool) -> void:
	_game.visible = on
	_start.visible = false
	_end.visible = false
	_pages.visible = false
	_guide.visible = false
	_arrow.visible = false
	_tip.visible = false


func _build_end() -> void:
	add_child(_end)
	_end.add_theme_stylebox_override("panel", box(Color(BACK, 0.97), LINE, 16))
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_end.add_child(rows)
	_dress(_end_title, rows, "", 30)
	_end_lines.add_theme_constant_override("separation", 6)
	rows.add_child(_end_lines)
	_dress(_end_hint, rows, "", 15, SOFT, 900)
	report.visible = false
	rows.add_child(report)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	rows.add_child(row)
	_plain(row, "Try again", 200, func(): again.emit(false)).add_theme_stylebox_override("normal", box(Color("1f7a45"), GOOD, 8))
	_end_captain = _plain(row, "Another captain", 170, func(): again.emit(true))
	_plain(row, "Another attack", 170, func(): menu.emit())
	_end_more = _plain(row, "What could I have done better?", 260, func(on: bool): report.visible = on; _place_end.call_deferred(), true)
	_plain(row, "Look at the wreck", 200, func(): _end.visible = false)
	_pin(_end, Control.PRESET_CENTER, Vector2.ZERO)


func _place_end() -> void:
	_end.reset_size()
	_end.set_anchors_and_offsets_preset(Control.PRESET_CENTER)


func ending() -> bool:
	return _end.visible


## who: 0 the player, 1 nobody, 2 the built-in computer.
## The ship got away without a scratch.
var missed := false


func ended(who: int, people: int, air: int, lost: int, score: int, pods: int) -> void:
	if who == 0:
		_stop_guide()
		for c in _end_lines.get_children():
			_end_lines.remove_child(c)
			c.queue_free()
		_end_title.text = ("It went past! " if missed else "") + "%d of %d people saved" % [air + pods, people]
		_end_captain.visible = helm.visible
		_end_hint.text = "Working out how it would have gone without you, and with the built-in computer..."
		_end_more.set_pressed_no_signal(false)
		report.visible = false
		calls.visible = false
		_end.visible = true
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	_end_lines.add_child(row)
	_label(row, [("Computer" if adviser else "You"), "Without orders", "Built-in computer"][who], 17, TEXT if who == 0 else SOFT).custom_minimum_size.x = 170
	var bar := Control.new()
	bar.custom_minimum_size = Vector2(430, 22)
	var share := float(air + pods) / maxf(people, 1.0)
	bar.draw.connect(func():
		bar.draw_rect(Rect2(0, 0, 430, 22), Color("10181e"))
		bar.draw_rect(Rect2(0, 0, 430 * share, 22), GOOD if who == 0 else BLUE))
	row.add_child(bar)
	_label(row, "%d saved, %d lost      %d points" % [air + pods, lost, score], 16)
	if who == 2:
		_end_hint.text = "Points: people 60, air left in the ship 20, engine running 20."
	_place_end.call_deferred()


# --- help ---

const PAGE := """[b]Goal[/b]   Keep people in rooms with air until the time at the top is over, or get them into escape pods.

[b]1[/b]  Look at the list on the left: the worst problem is on top. Click it.
[b]2[/b]  The card on the right shows that room and every order you can give it. Click one.
[b]3[/b]  Square handles above the ship shut a whole bulkhead: nothing passes it any more.

[b]Colours[/b]   [color=#3f9ccc]Blue[/color]: good air.   [color=#c2455a]Red[/color]: air is leaving.   Black: no air.   [color=#ff7a1a]Flames[/color]: fire.   Grey with ?: no signal.
[b]People[/b]   [color=#fff3c4]Light[/color]: they have air.   [color=#ff5d6c]Red[/color]: they do not.
[b]Signs[/b]   P escape pods.   S spacesuits.   C computer, you live there.   ! somebody calls.

[b]Good to know[/b]
Doors need 0.8 seconds. Striped floors have no cable or power and do not obey.
The captain steers and can be wrong. Dodging needs the engine, so think before you shut the fuel valve. If the captain dies, the next officer takes over.
Ventilation links all rooms: with one hole, stop it. People walk 20 to 60 seconds to the pods.
The crew also acts by itself, sometimes badly. Callers and sensors can be wrong.

[b]Mouse[/b]   Drag: turn.   Wheel: closer.   Right button: move.
[b]Keys[/b]   Space: pause.   1 to 5: orders for the room.   Enter: do what the computer suggests.   Tab: outside view.   F: fast."""


func _build_pages() -> void:
	add_child(_pages)
	_pages.add_theme_stylebox_override("panel", box(Color(BACK, 0.97), LINE, 16))
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_pages.add_child(rows)
	_label(rows, "How to play", 28)
	var text := RichTextLabel.new()
	text.bbcode_enabled = true
	text.fit_content = true
	text.scroll_active = false
	text.custom_minimum_size.x = 860
	text.text = PAGE
	rows.add_child(text)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	rows.add_child(row)
	_plain(row, "Back to the game", 200, func(): show_pages(false))
	var box_of := CheckBox.new()
	box_of.text = "Show what the computer suggests"
	box_of.button_pressed = true
	box_of.focus_mode = Control.FOCUS_NONE
	box_of.toggled.connect(func(on: bool): _advice_on = on)
	row.add_child(box_of)
	_pages.visible = false
	_pin(_pages, Control.PRESET_CENTER, Vector2.ZERO)


func show_pages(on: bool) -> void:
	_pages.visible = on
	_send_hold()


func reading() -> bool:
	return _pages.visible


# --- the guide: one thing at a time, and time stands still meanwhile ---

const GUIDE := [
	{title = "You have been hit", text = "This is your ship, seen through its walls. Every glass box is a room, every light figure a person. This legend says what the colours and signs mean. Point at anything to read more.", wait = "next", at = "legend"},
	{title = "Look around", text = "Hold the left mouse button and drag to turn the ship. The wheel brings you closer.", wait = "turn"},
	{title = "Find the worst problem", text = "Everything that goes wrong is listed here, the worst on top. Click the first one.", wait = "pick", at = "alerts"},
	{title = "Give an order", text = "This card shows the room and what you can do there. Each button says what it does. Choose one. Green means: the computer suggests it.", wait = "order", at = "card"},
	{title = "Time runs again", text = "Time is slowed down so that you can keep up. Press Space whenever you want to stop and think. Go through the problems one by one.", wait = "next", at = "time"},
]
const LATER := {
	"captain": {title = "This is your captain", text = "The captain steers, not you. Captains notice things late, misjudge, or lose their nerve. The small radar shows what comes: red will hit, green goes past. You decide whether the engine has fuel, the bridge has air and cables, and which bulkheads are shut when it hits.", wait = "next", at = "helm"},
	"call": {title = "Somebody calls you", text = "People ask for help by radio. They only know their own room, and what they ask may put others in danger. Answer, or leave it.", wait = "next", at = "calls"},
	"advice": {title = "Not sure what to do?", text = "The computer suggests an order here. Press Enter to do it. You may well know better.", wait = "next", at = "advice"},
	"abandon": {title = "Is the ship still worth saving?", text = "Many people are without air. \"Abandon ship\" sends everybody to the escape pods, but the walk takes 20 to 60 seconds and leads through open doors.", wait = "next", at = "ship"},
}


func _build_guide() -> void:
	_arrow.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_arrow.set_anchors_preset(Control.PRESET_FULL_RECT)
	_arrow.draw.connect(_draw_arrow)
	add_child(_arrow)
	_guide.add_theme_stylebox_override("panel", box(Color(0.05, 0.1, 0.14, 0.97), WARN, 16))
	add_child(_guide)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 8)
	_guide.add_child(rows)
	_dress(_guide_title, rows, "", 21, WARN)
	_dress(_guide_text, rows, "", 16, TEXT, 430)
	var row := HBoxContainer.new()
	rows.add_child(row)
	_dress(_guide_count, row, "", 13, SOFT)
	_guide_count.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_plain(row, "Skip the guide", 120, func(): guided = false; _stop_guide(); _send_hold())
	_guide_next = _plain(row, "Next", 100, func(): _did("next"))


func _spot(at: String) -> Rect2:
	match at:
		"alerts": return _alert_rows[0].get_global_rect() if _alert_rows[0].visible else _quiet.get_global_rect()
		"card": return _card.get_global_rect()
		"legend": return _legend.get_global_rect()
		"time": return _pause.get_global_rect()
		"calls": return calls.get_global_rect()
		"advice": return _advice.get_global_rect()
		"helm": return helm.get_global_rect()
		"ship": return _ship_acts.abandon.button.get_global_rect()
	return Rect2()


func _tell(step: Dictionary) -> void:
	_guide_title.text = step.title
	_guide_text.text = step.text
	_guide_next.visible = step.wait == "next"
	_guide_count.text = "%d of %d" % [_step + 1, GUIDE.size()] if _step >= 0 and _step < GUIDE.size() else ""
	_waiting_for = step.wait
	_guide.set_meta("at", step.get("at", ""))
	_guide.visible = true
	_arrow.visible = true
	_turned = 0.0
	_guide.reset_size()
	_send_hold()


func _did(what: String) -> void:
	if _waiting_for == "" or what != _waiting_for:
		# Whoever is already ahead need not be told.
		if _step == 2 and what == "order":
			_waiting_for = ""
			_step = 3
			_next_step()
		return
	_waiting_for = ""
	_guide.visible = false
	_arrow.visible = false
	if _step >= 0 and _step < GUIDE.size():
		_next_step()
	else:
		_send_hold()


func _next_step() -> void:
	_step += 1
	if _step < GUIDE.size():
		_tell(GUIDE[_step])
	else:
		_send_hold()


func _stop_guide() -> void:
	_waiting_for = ""
	_step = GUIDE.size()
	_guide.visible = false
	_arrow.visible = false


## The player turned the ship by so many pixels.
func turned(far: float) -> void:
	_turned += far
	if _turned > 60.0:
		_did("turn")


func guide_step() -> int:
	return _step


# For the self-test, which plays with the mouse like a person.

func first_problem() -> Control:
	return _alert_rows[0]


func room_button(what: String) -> Control:
	return _card_acts[what].button


func next() -> void:
	if _guide.visible and _guide_next.visible:
		_did("next")


## No panel lies over this place of the screen.
func free_at(at: Vector2) -> bool:
	return at.x > SIDE + 20 and at.x < size.x - SIDE - 20 and at.y > 130 and at.y < size.y - 160 and not (_guide.visible and _guide.get_global_rect().has_point(at))


func _place_guide() -> void:
	if not _guide.visible:
		return
	var at: String = _guide.get_meta("at")
	var target := _spot(at)
	var mine := _guide.size
	var to := Vector2((size.x - mine.x) * 0.5, size.y - mine.y - 128)
	match at:
		"alerts", "calls", "helm": to = Vector2(target.end.x + 70, target.position.y)
		"card", "ship": to = Vector2(target.position.x - mine.x - 70, target.position.y + 20)
		"time", "advice", "legend": to = Vector2((size.x - mine.x) * 0.5, target.position.y - mine.y - 34)
	_guide.position = to.clamp(Vector2(8, 8), size - mine - Vector2(8, 8))
	_arrow.queue_redraw()


func _draw_arrow() -> void:
	var at: String = _guide.get_meta("at", "")
	if at == "":
		return
	var target := _spot(at).grow(5)
	var beat := 0.65 + 0.35 * sin(Time.get_ticks_msec() * 0.006)
	_arrow.draw_rect(target, Color(WARN, beat), false, 3.0)
	var mine := _guide.get_global_rect()
	var from := mine.get_center().clamp(mine.position, mine.end)
	var a := Vector2(mine.position.x if target.end.x < mine.position.x else mine.end.x, mine.position.y + 30)
	var b := Vector2(target.end.x if target.end.x < mine.position.x else target.position.x, clampf(a.y, target.position.y + 8, target.end.y - 8))
	if at in ["time", "advice", "legend"]:
		a = Vector2(from.x, mine.end.y)
		b = Vector2(clampf(from.x, target.position.x, target.end.x), target.position.y)
	var way := (b - a).normalized()
	_arrow.draw_line(a, b - way * 8.0, WARN, 4.0)
	var side := way.orthogonal() * 9.0
	_arrow.draw_colored_polygon(PackedVector2Array([b, b - way * 18.0 + side, b - way * 18.0 - side]), WARN)


# --- all the time ---

func forget() -> void:
	chosen = -1
	rooms = PackedFloat32Array()
	sensed = PackedFloat32Array()
	bulkheads = PackedFloat32Array()
	advice = [-1, 0]
	_told.clear()
	_step = -1
	_waiting_for = ""
	_toast.text = ""
	_advice.visible = false
	calls.forget()
	helm.forget()
	report.forget()
	paused = false
	_pause.set_pressed_no_signal(false)
	_pause.text = "Pause"


func state(c: Dictionary, since_hit: float) -> void:
	var people := maxf(c.people, 1.0)
	_shares = [c.with_air / people, (c.escaped + c.aboard) / people, 0.0, c.lost / people]
	_shares[2] = clampf(1.0 - _shares[0] - _shares[1] - _shares[3], 0.0, 1.0)
	_bar.queue_redraw()
	_score.text = "%d of %d safe" % [c.with_air + c.escaped, c.people]
	var far := helm.visible and since_hit < 0.0
	_left.text = ("%d s" % ceili(helm.soonest) if helm.soonest >= 0.0 else "Going past") if far else "Hit in a moment" if since_hit < 0.0 else "Hold out %d s" % ceili(c.left)
	var parts := PackedStringArray()
	if c.lost > 0:
		parts.append("%d lost" % c.lost)
	if c.aboard + c.escaped > 0:
		parts.append("%d in pods" % (c.aboard + c.escaped))
	if c.outside > 0:
		parts.append("%d outside in suits" % c.outside)
	for n in c.computers.size() / 3:
		var name_of := "Main computer" if n == 0 else "Backup computer"
		var left: float = c.computers[n * 3 + 2]
		if c.computers[n * 3 + 1] < 0.5:
			parts.append(name_of + " GONE")
		elif left < 19.9:
			parts.append("%s: battery %d s" % [name_of, ceili(left)])
	_computer.text = "     ".join(parts) if not parts.is_empty() else "Everybody is well"
	if helm.visible and since_hit < 0.0 and helm.soonest > 3.0:
		_now.text = "The captain tries to dodge. Shut bulkheads where it may hit"
	elif helm.visible and since_hit > 3.0 and helm.soonest > 3.0 and c.valve:
		_now.text = "More is coming in %d s. Without fuel the captain cannot dodge it" % ceili(helm.soonest)
	elif since_hit < 0.0:
		_now.text = "Get ready: the hit comes in a moment"
	elif adviser:
		_now.text = "The computer plays. Watch what it does"
	elif _alert_rooms.is_empty():
		_now.text = "All quiet. Watch the list of problems on the left"
	elif _shares[0] + _shares[1] < 0.5 and not c.alarm:
		_now.text = "Many have no air. Maybe it is time to abandon ship"
	elif chosen in _problem_rooms and not inside.dark(chosen):
		_now.text = "Now: give this room an order, on the right"
	else:
		_now.text = "Now: click the worst problem, top left"
	_say(_ship_acts.fans, "Start the ventilation" if c.fans else "Stop the ventilation", "Air moves between the rooms again" if c.fans else "So one hole does not empty every room", true, c.fans, TEXT, advice[0] == 9 and _advice_on)
	_say(_ship_acts.valve, "Open the fuel valve" if c.valve else "Shut the fuel valve", ("The captain needs the engine!" if helm.visible and helm.soonest >= 0.0 else "The engine can run again") if c.valve else ("Then the captain cannot dodge" if helm.visible and helm.soonest >= 0.0 else "Less to burn, but the engine stops"), true, c.valve, TEXT, advice[0] == 3 and _advice_on)
	_say(_ship_acts.abandon, "Everybody goes to the pods" if c.alarm else "Abandon ship", "This cannot be undone" if c.alarm else "All walk to the pods, 20 to 60 seconds", not c.alarm, c.alarm, PODS, advice[0] == 4 and _advice_on)


func pace(slower: float, limited: bool) -> void:
	_pace.text = "Time stands still" if paused or _waiting_for != "" else ("Real time" if slower < 1.1 else "%.0f× slowed%s" % [slower, " (PC)" if limited else ""])


## Called every picture. `since_hit` in seconds, negative before the hit.
func run(delta: float, since_hit: float, safe: float) -> void:
	if not _game.visible or ship == null:
		return
	_alert_wait -= delta
	if _alert_wait <= 0.0 and rooms.size() > 0:
		_alert_wait = 0.4
		if not _alerts.get_global_rect().has_point(get_global_mouse_position()) or _waiting_for == "pick":
			_find_problems()
		write_card()
	_advice_seen -= delta
	_toast_left -= delta
	_toast.modulate.a = clampf(_toast_left, 0.0, 1.0)
	_call_title.visible = calls.get_child_count() > 0
	_call_title.text = "RADIO" + (", %d more: click a ! on the ship" % calls.others if calls.others > 0 else ", people ask for help")
	if helm.visible and not _met and _waiting_for == "" and not adviser and not _end.visible and since_hit < 0.0:
		_met = true
		_step = GUIDE.size()
		_tell(LATER["captain"])
	if guided and not adviser and not _end.visible:
		_guide_on(since_hit, safe)
	_place_guide()


func _guide_on(since_hit: float, safe: float) -> void:
	if _waiting_for != "":
		return
	if _step < 0:
		if since_hit > 0.35 and not _alert_rooms.is_empty():
			_next_step()
	elif _step >= GUIDE.size():
		var now := ""
		if calls.get_child_count() > 0:
			now = "call"
		elif _advice.visible and since_hit > 0.6:
			now = "advice"
		elif safe < 0.6:
			now = "abandon"
		if now != "" and not _told.has(now):
			_told[now] = true
			_tell(LATER[now])
