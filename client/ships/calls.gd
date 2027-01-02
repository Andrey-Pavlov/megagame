extends VBoxContainer
## Radio calls, as small lines in the corner. Every one can be answered, and
## none of them stops the game. The simulation decides who calls and what helps.

signal answer(call: int, which: int)

const SHOWN := 1

## What the sensors say, right or wrong. Six numbers per room.
var sensed := PackedFloat32Array()
var _calls := {}
var _names := {}
## The call the player asked to see.
var _front := -1


func _init() -> void:
	add_theme_constant_override("separation", 4)
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func forget() -> void:
	_calls.clear()
	_front = -1
	visible = true
	for c in get_children():
		c.queue_free()


## What somebody in this room says now, short.
func said(room: int) -> String:
	for c in _calls.values():
		if c.open and c.room == room:
			match c.ask:
				"trapped": return "\"%d of us, we can't breathe!\"" % c.says
				"cut": return "\"%d of us, the air is going!\"" % c.says
				"vent": return "\"%d of us, fire!\"" % c.says
				"hurt": return "\"%s here, we need a medic!\"" % people(c.says).replace("person", "person bleeds").replace("people", "people bleed")
				"wait": return "\"%d of us are coming, wait!\"" % c.says
	return ""


## Rooms where somebody still waits for an answer.
func places() -> PackedInt32Array:
	var out := PackedInt32Array()
	for c in _calls.values():
		if c.open and not c.answered:
			out.append(c.room)
	return out


static func people(n: int) -> String:
	return "1 person" if n == 1 else "%d people" % n


## What somebody shouts. They know their own room and nothing else.
static func plea(ask: String, place: String, says: int) -> String:
	match ask:
		"trapped": return "%s: \"Open the door! We can't breathe in here, there are %d of us!\"" % [place, says]
		"cut": return "%s: \"The air is going! Don't lock us in, there are %d of us!\"" % [place, says]
		"vent": return "%s: \"Fire! %d of us are still in here, do something!\"" % [place, says]
		"hurt": return "%s: \"We need a medic! %s!\"" % [place, people(says).replace("person", "person is bleeding").replace("people", "people are bleeding")]
		"wait": return "On the way to the %s: \"Don't let the pods go! %d of us are coming!\"" % [place.to_lower(), says]
	return ""


## What it was really about, for the report.
static func question(ask: String, place: String, few: int, many: int) -> String:
	match ask:
		"trapped": return "%s: %s locked in, no way to air. Behind the door: %s." % [place, people(few), people(many) if many > 0 else "nobody"]
		"cut": return "%s: air is running out. %s on this side of the bulkhead, %d on the other." % [place, people(few), many]
		"vent": return "%s: fire, with %s inside. Open doors lead on to %d others." % [place, people(few), many]
		"hurt": return "%s: %s bleeding, and nobody there knows first aid well." % [place, people(few)]
		"wait": return "%s: not safe any more. %s in a pod that wants to leave, %d still run to it." % [place, people(many), few]
	return ""


## What one of the three laws did.
static func law(number: int, stopped: bool, order: PackedFloat32Array, many: int, names: Dictionary) -> String:
	var what := words(order, names)
	match number:
		1: return "First Law: I may harm nobody. To %s would harm %s." % [what, people(many)]
		2: return "Second Law: %s asked for it, so I %s." % [people(many), what]
	return "Third Law: I protect myself. I do not %s unless somebody asks." % what if stopped else what


## What an order does, in words. An order is three numbers: what, which, on.
static func words(orders: PackedFloat32Array, names: Dictionary) -> String:
	var out: Array[String] = []
	for i in range(0, orders.size(), 3):
		var room: String = names.get(int(orders[i + 1]), "room")
		var on := orders[i + 2] > 0.5
		var text := ""
		match int(orders[i]):
			0: text = "%s bulkhead %d" % ["shut" if on else "open", int(orders[i + 1]) + 1]
			1: text = "%s the doors of the %s" % ["shut" if on else "open", room]
			2: text = "%s the hatch of the %s" % ["open" if on else "shut", room]
			3: text = "shut the fuel valve" if on else "open the fuel valve"
			4: text = "abandon ship"
			5: text = "open the door" if on else "shut the door"
			6: text = "tell the pods to wait" if on else "let the pods go"
			8: text = "%s the sprinklers in the %s" % ["start" if on else "stop", room]
			9: text = "stop the ventilation" if on else "start the ventilation"
			10: text = "send the medics to the %s" % room if on else "call the medics back"
			11: text = "send the repair crew to the %s" % room if on else "let the repair crew go where it likes"
			12: text = "%s the %s" % ["pump out" if on else "stop pumping", room]
			13: text = "%s the %s" % ["cut the power in" if on else "give the power back to", room]
			14: text = "stop the reactor" if on else "start the reactor"
			7: text = "send oxygen to the %s" % room if on else "stop the oxygen to the %s" % room
		if not text in out:
			out.append(text)
	return ", ".join(out.slice(0, 4)) + (" and %d more" % (out.size() - 4) if out.size() > 4 else "")


func _sensed(r: int) -> String:
	if sensed.size() < r * 6 + 6 or sensed[r * 6 + 5] > 0.5:
		return "no signal"
	return "air %d%%, %d °C, %s" % [roundi(sensed[r * 6] * 100), roundi(sensed[r * 6 + 1] - 273), people(roundi(sensed[r * 6 + 3] + sensed[r * 6 + 4]))]


## How many more wait than there is place for.
var others := 0


func heard(w: PackedStringArray, names: Dictionary, _time: float) -> void:
	var raw := PackedByteArray() if w[8] == "-" else Marshalls.base64_to_raw(w[8])
	_calls[int(w[1])] = {ask = w[2], room = int(w[3]), other = int(w[4]), says = int(w[5]), open = w[6] == "1", answered = w[7] == "1", answers = raw.to_float32_array()}
	_names = names
	_show()


## Shows the call from this room, if there is one.
func bring(room: int) -> void:
	for n in _calls:
		if _calls[n].room == room and _calls[n].open and not _calls[n].answered:
			_front = n
			_show()


func _show() -> void:
	var names := _names
	for c in get_children():
		remove_child(c)
		c.queue_free()
	var waiting := _calls.keys().filter(func(n): return _calls[n].open and not _calls[n].answered)
	# The newest on top.
	waiting.reverse()
	if _front in waiting:
		waiting.erase(_front)
		waiting.push_front(_front)
	for n in waiting.slice(0, SHOWN):
		_line(n, _calls[n], names)
	others = maxi(0, waiting.size() - SHOWN)


func _line(n: int, c: Dictionary, names: Dictionary) -> void:
	var back := StyleBoxFlat.new()
	back.bg_color = Color(0.05, 0.07, 0.09, 0.82)
	back.border_color = Color("ffd21f")
	back.border_width_left = 3
	back.set_content_margin_all(6)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", back)
	add_child(panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 3)
	panel.add_child(rows)
	var text := Label.new()
	text.text = plea(c.ask, String(names.get(c.room, "ship")).capitalize(), c.says)
	if c.other != c.room:
		text.text += "\nSensors on the other side, %s: %s" % [names.get(c.other, "ship"), _sensed(c.other)]
	else:
		text.text += "\nSensors there: %s" % _sensed(c.room)
	text.add_theme_font_size_override("font_size", 14)
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size.x = 274
	rows.add_child(text)
	var row := VBoxContainer.new()
	row.add_theme_constant_override("separation", 1)
	rows.add_child(row)
	for k in c.answers.size() / 3:
		var b := Button.new()
		var say := words(c.answers.slice(k * 3, k * 3 + 3), names)
		b.text = say.left(1).to_upper() + say.substr(1)
		b.focus_mode = Control.FOCUS_NONE
		b.add_theme_font_size_override("font_size", 13)
		b.pressed.connect(func(): answer.emit(n, k))
		row.add_child(b)


## For the self-test: gives the answer that is this order.
func press_order(what: int, which: int) -> void:
	for n in _calls:
		var a: PackedFloat32Array = _calls[n].answers
		for k in a.size() / 3:
			if _calls[n].open and int(a[k * 3]) == what and int(a[k * 3 + 1]) == which:
				answer.emit(n, k)
				return
