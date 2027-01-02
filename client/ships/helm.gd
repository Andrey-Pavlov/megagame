extends PanelContainer
## The captain: who steers, what was ordered, whether the ship obeys, and a small
## radar with what comes. It only shows; the captain lives in the simulation.

const GOOD := Color("73ff99")
const WARN := Color("ffb347")
const BAD := Color("ff5d6c")
const SOFT := Color("9fb3bf")
const WIDE := 268.0
const HIGH := 92.0
## Metres at the edge of the radar. Near things are drawn larger apart than far ones.
const EDGE := 15000.0

var _who := Label.new()
var _mood := Label.new()
var _order := Label.new()
var _ship := Label.new()
var _fate := Label.new()
var _radar := Control.new()
var _dangers := PackedFloat32Array()
var name_of := ""
var state := 0
var order := 40
var throttle := 0.0
## Seconds until something hits if nothing changes, or -1.
var soonest := -1.0


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_PASS
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 1)
	rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(rows)
	for item in [[_who, 16, Color.WHITE], [_mood, 13, SOFT], [_order, 15, WARN], [_ship, 13, SOFT]]:
		_dress(rows, item[0], item[1], item[2])
	_radar.custom_minimum_size = Vector2(WIDE, HIGH)
	_radar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_radar.draw.connect(_draw_radar)
	rows.add_child(_radar)
	_dress(rows, _fate, 14, GOOD)


func _dress(into: Control, l: Label, big: int, paint: Color) -> void:
	l.add_theme_font_size_override("font_size", big)
	l.add_theme_color_override("font_color", paint)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	into.add_child(l)


func forget() -> void:
	visible = false
	name_of = ""
	soonest = -1.0
	_dangers = PackedFloat32Array()


## An order to the helm in words.
static func said(code: int) -> String:
	var parts := PackedStringArray()
	match code % 3:
		2: parts.append("full ahead")
		0: parts.append("full astern")
	match (code / 3) % 3:
		2: parts.append("hard to starboard")
		0: parts.append("hard to port")
	match (code / 9) % 3:
		2: parts.append("up")
		0: parts.append("down")
	match (code / 27) % 3:
		2: parts.append("slip to starboard")
		0: parts.append("slip to port")
	return ", ".join(parts) if not parts.is_empty() else "hold the course"


## The same as somebody shouts it.
static func shout(code: int) -> String:
	var text := said(code)
	return text[0].to_upper() + text.substr(1) + "!"


## Where along the ship, from -1 at the stern to 1 at the bow.
static func place(along: float) -> String:
	return ["stern", "back half", "middle", "front half", "bow"][clampi(int((along * 0.5 + 0.5) * 5.0), 0, 4)]


func steers(w: PackedStringArray) -> void:
	visible = true
	name_of = w[2].replace("_", " ")
	state = int(w[3])
	order = int(w[7])
	throttle = float(w[8])
	var years := float(w[4])
	var stress := float(w[6])
	_who.text = "Captain " + name_of if state > 0 else "Nobody commands"
	var skill := "first command" if years < 0.25 else "a few years of experience" if years < 0.6 else "very experienced"
	var mood := "cannot breathe" if state == 3 else "stands frozen" if state == 2 else "afraid" if stress > 0.5 else "tense" if stress > 0.2 else "calm"
	_mood.text = skill + ", " + mood if state > 0 else "Nobody is left on the bridge"
	_mood.add_theme_color_override("font_color", BAD if state != 1 else WARN if stress > 0.5 else SOFT)
	_order.text = "\"" + shout(order) + "\"" if order != 40 else "Steady"
	var engine := w[9] == "1"
	var cable := w[10] == "1"
	_ship.text = "The bridge is cut off from the engine" if not cable else "Engine is off: no way to dodge" if not engine else "Engine %s" % ("pushes ahead" if throttle > 0.05 else "pushes back" if throttle < -0.05 else "ready")
	_ship.add_theme_color_override("font_color", SOFT if engine and cable else BAD)


func coming(list: PackedFloat32Array) -> void:
	_dangers = list
	soonest = -1.0
	var where := 0.0
	var near := INF
	var deep := 0.0
	for i in range(0, list.size(), 11):
		if list[i + 10] > 0.5:
			if soonest < 0.0 or list[i + 7] < soonest:
				soonest = list[i + 7]
				where = list[i + 9]
				deep = -list[i + 8]
		else:
			near = minf(near, list[i + 8])
	if list.is_empty():
		_fate.text = "Nothing is coming"
	elif soonest >= 0.0:
		_fate.text = ("May just scrape the %s in %d s" if deep < 3.0 and soonest < 8.0 else "Will hit the %s in %d s") % [place(where), ceili(soonest)]
	else:
		_fate.text = "Goes past, %d m away" % roundi(near)
	_fate.add_theme_color_override("font_color", BAD if soonest >= 0.0 else GOOD)
	_radar.queue_redraw()


func _on_radar(ahead: float, side: float) -> Vector2:
	var far := Vector2(ahead, side)
	var close := log(1.0 + far.length() / 60.0) / log(1.0 + EDGE / 60.0)
	var to := far.normalized() * close
	return Vector2(WIDE * 0.42, HIGH * 0.5) + Vector2(to.x * WIDE * 0.56, to.y * HIGH * 0.48)


func _draw_radar() -> void:
	_radar.draw_rect(Rect2(0, 0, WIDE, HIGH), Color(0.02, 0.05, 0.07, 0.9))
	var middle := _on_radar(0, 0)
	for m in [200.0, 1000.0, 5000.0]:
		var ring := PackedVector2Array()
		for n in 33:
			ring.append(_on_radar(cos(n * TAU / 32) * m, sin(n * TAU / 32) * m))
		_radar.draw_polyline(ring, Color(0.3, 0.5, 0.6, 0.25), 1.0)
	for i in range(0, _dangers.size(), 11):
		var hits := _dangers[i + 10] > 0.5
		var paint := BAD if hits else GOOD
		var at := _on_radar(_dangers[i], _dangers[i + 2])
		# Its way as seen from the ship.
		var last := at
		for n in range(1, 17):
			var t := _dangers[i + 7] * (1.0 if hits else 1.6) * n / 16.0
			var to := _on_radar(_dangers[i] + _dangers[i + 3] * t, _dangers[i + 2] + _dangers[i + 5] * t)
			if n % 2 == 1:
				_radar.draw_line(last, to, Color(paint, 0.5), 1.0)
			last = to
		_radar.draw_circle(at, clampf(1.5 + _dangers[i + 6] * 0.25, 2.5, 8.0), paint)
	# The ship, bow to the right, and which way it pushes.
	_radar.draw_colored_polygon(PackedVector2Array([middle + Vector2(-13, -3), middle + Vector2(7, -3), middle + Vector2(14, 0), middle + Vector2(7, 3), middle + Vector2(-13, 3)]), Color("cfe3ee"))
	if absf(throttle) > 0.05:
		_radar.draw_line(middle + Vector2(-13, 0), middle + Vector2(-13 - 10 * throttle, 0), WARN, 3.0)
	var turn := (order / 3) % 3 - 1
	if turn != 0:
		_radar.draw_line(middle + Vector2(12, 0), middle + Vector2(16, 9 * turn), WARN, 2.0)
