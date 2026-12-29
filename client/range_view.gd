extends Control
## Draws what the simulation reports. It never works anything out for itself.

const INK := Color("1b2529")
const SOFT := Color("55666c")
const GEL := Color("e6b35a")
const GEL_EDGE := Color("b57f28")
const CAVITY := Color("fbeed2")
const CUT := Color("8c2f1b")
const COPPER := Color("b8683a")
const STEEL := Color("39454b")
const WOOD := Color("20282c")

const GEL_HEIGHT := 0.20
const LEFT_OF_MUZZLE := 0.20
const RIGHT_OF_GEL := 0.22
const BULLET_LENGTH := 0.0268
const BULLET_WIDTH := 0.0079

const EVENT_TEXT := {
	"entered_block": "enters",
	"started_tumbling": "starts to tumble",
	"turned_sideways": "sideways",
	"left_block": "leaves",
	"stopped_in_block": "stops",
}

var _thickness := 0.5
var _slice := 0.005
var _gap := 0.5
var _time := 0.0
var _awake := false
var _bullet := {}
var _slices := {}
var _events: Array[Dictionary] = []
var _problem := ""
var _scale := 800.0
var _zero := Vector2.ZERO


func receive(w: PackedStringArray) -> void:
	match w[0]:
		"block":
			_thickness = float(w[1])
			_slice = float(w[2])
			_gap = float(w[3])
			_bullet = {}
			_slices = {}
			_events = []
		"clock":
			_time = float(w[1])
			_awake = w[2] == "1"
		"bullet":
			_bullet = {x = float(w[1]), y = float(w[2]), angle = float(w[3]), tilt = float(w[4]),
				speed = float(w[5]), energy = float(w[6]), flight = w[7]}
		"slice":
			_slices[int(w[1])] = {centre = float(w[2]), radius = float(w[3]), cut = float(w[4]),
				widest = float(w[5]), energy = float(w[6])}
		"event":
			if EVENT_TEXT.has(w[1]):
				_events.append({kind = w[1], depth = float(w[3]), speed = float(w[4])})
		"problem":
			show_problem(w[1].replace("_", " "))
	queue_redraw()


func show_problem(text: String) -> void:
	# A named content problem says more than "the program stopped" after it.
	if _problem == "":
		_problem = text
	queue_redraw()


func exit_speed() -> float:
	for e in _events:
		if e.kind == "left_block":
			return e.speed
	return 0.0


func _at(x: float, y: float) -> Vector2:
	return _zero + Vector2(x, -y) * _scale


func _text(pos: Vector2, text: String, font_size := 16, color := INK, centred := false) -> void:
	var font := get_theme_default_font()
	if centred:
		pos.x -= font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x / 2.0
	draw_string(font, pos, text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, color)


func _draw() -> void:
	_scale = size.x / (LEFT_OF_MUZZLE + _gap + _thickness + RIGHT_OF_GEL)
	_zero = Vector2((LEFT_OF_MUZZLE + _gap) * _scale, size.y * 0.47)

	_text(Vector2(24, 40), "AK-103 into %d cm of ballistic gel" % roundi(_thickness * 100), 26)
	if _problem != "":
		draw_multiline_string(get_theme_default_font(), Vector2(24, 80), _problem,
			HORIZONTAL_ALIGNMENT_LEFT, size.x - 48, 18, -1, CUT)
		return
	_draw_readout()
	_draw_rifle()
	_draw_gel()
	_draw_bullet()
	_draw_events()
	_draw_energy()


func _draw_readout() -> void:
	var line := "%.2f ms" % (_time * 1000.0)
	if not _bullet.is_empty():
		if _bullet.flight == "flying":
			line += "     bullet %d m/s, %d J" % [roundi(_bullet.speed), roundi(_bullet.energy)]
		elif _awake:
			line += "     the gel is still moving"
		else:
			line += "     finished"
	_text(Vector2(24, 70), line, 18, SOFT)


func _draw_rifle() -> void:
	# Only the front of the rifle is in view. The muzzle is at x = -gap.
	var m := -_gap
	var box := func(x0: float, x1: float, y0: float, y1: float, c: Color):
		draw_rect(Rect2(_at(m + x0, y1), Vector2(x1 - x0, y1 - y0) * _scale), c)
	box.call(-0.30, 0.0, -0.006, 0.006, STEEL)            # barrel
	box.call(-0.30, -0.115, 0.012, 0.024, STEEL)          # gas tube
	box.call(-0.135, -0.110, -0.009, 0.024, STEEL)        # gas block
	box.call(-0.30, -0.150, -0.020, 0.030, WOOD)          # handguard
	box.call(-0.085, -0.060, -0.009, 0.012, STEEL)        # sight base
	box.call(-0.078, -0.068, 0.012, 0.045, STEEL)         # front sight
	box.call(-0.055, 0.0, -0.011, 0.011, STEEL)           # muzzle brake
	for i in 2:
		box.call(-0.036 + i * 0.016, -0.027 + i * 0.016, 0.001, 0.007, SOFT)


func _draw_gel() -> void:
	var h := GEL_HEIGHT / 2.0
	var gel := Rect2(_at(0, h), Vector2(_thickness, GEL_HEIGHT) * _scale)
	draw_rect(Rect2(_at(-0.03, -h), Vector2(_thickness + 0.06, 0.012) * _scale), SOFT)
	draw_rect(gel, GEL)
	var top := PackedVector2Array()
	var low := PackedVector2Array()
	for i in roundi(_thickness / _slice):
		if not _slices.has(i):
			continue
		var s: Dictionary = _slices[i]
		var x0 := i * _slice
		draw_line(_at(x0 + _slice / 2, s.centre + s.widest), _at(x0 + _slice / 2, s.centre - s.widest),
			GEL.darkened(0.10), _slice * _scale + 0.5)
		top.append(_at(x0 + _slice / 2, s.centre + s.radius))
		low.append(_at(x0 + _slice / 2, s.centre - s.radius))
	for i in range(1, top.size()):
		draw_colored_polygon(PackedVector2Array([top[i - 1], top[i], low[i], low[i - 1]]), CAVITY)
	if top.size() > 1:
		draw_polyline(top, GEL_EDGE, 1.5, true)
		draw_polyline(low, GEL_EDGE, 1.5, true)
	for i in _slices:
		var s: Dictionary = _slices[i]
		draw_rect(Rect2(_at(i * _slice, s.centre + s.cut), Vector2(_slice, s.cut * 2.0) * _scale), Color(CUT, 0.55))
	draw_rect(gel, GEL_EDGE, false, 2.0)
	var step := 10 if _thickness > 0.15 else 5
	for cm in range(0, roundi(_thickness * 100) + 1, step):
		var p := _at(cm / 100.0, -h - 0.012)
		draw_line(p, p + Vector2(0, 8), INK, 1.5)
		_text(p + Vector2(0, 26), "%d" % cm if cm > 0 else "0 cm", 15, INK, true)


func _bullet_shape(centre: Vector2, angle: float, zoom: float) -> void:
	var l := BULLET_LENGTH * zoom
	var r := BULLET_WIDTH * zoom / 2.0
	var shape := PackedVector2Array()
	for p in [[0.5, 0.0], [0.36, 0.42], [0.18, 0.82], [0.02, 1.0], [-0.36, 1.0], [-0.5, 0.78],
			[-0.5, -0.78], [-0.36, -1.0], [0.02, -1.0], [0.18, -0.82], [0.36, -0.42]]:
		shape.append(centre + Vector2(p[0] * l, p[1] * r).rotated(-angle))
	draw_colored_polygon(shape, COPPER)
	shape.append(shape[0])
	draw_polyline(shape, INK, 1.5, true)


func _draw_bullet() -> void:
	if _bullet.is_empty():
		return
	if _bullet.flight != "gone":
		_bullet_shape(_at(_bullet.x, _bullet.y), _bullet.angle, _scale)
	if _bullet.flight == "flying":
		var c := Vector2(size.x - 90, 84)
		draw_circle(c, 62, Color("f6f8f7"))
		draw_arc(c, 62, 0, TAU, 64, SOFT, 1.5, true)
		_bullet_shape(c, _bullet.angle, 3600)
		_text(c + Vector2(-76, -40) - Vector2(100, 0), "Bullet close-up", 15, SOFT)


func _draw_events() -> void:
	var y := _at(0, GEL_HEIGHT / 2.0).y
	for i in _events.size():
		var e: Dictionary = _events[i]
		var x := _at(clampf(e.depth, 0, _thickness), 0).x
		var row := y - 26 - (i % 2) * 42
		draw_line(Vector2(x, y), Vector2(x, row + 6), INK, 1.5)
		var where := "%d m/s" % roundi(e.speed)
		if e.kind in ["started_tumbling", "turned_sideways", "stopped_in_block"]:
			where = "%.0f cm, " % (e.depth * 100) + where
		_text(Vector2(x, row - 14), EVENT_TEXT[e.kind], 15, INK, true)
		_text(Vector2(x, row + 2), where, 15, SOFT, true)


func _draw_energy() -> void:
	var base := size.y - 18
	var room := base - _at(0, -GEL_HEIGHT / 2.0).y - 74
	if room < 20:
		return
	_text(Vector2(24, base - 24), "Energy the gel takes", 15, INK)
	_text(Vector2(24, base - 6), "from the bullet, by depth", 15, SOFT)
	draw_line(Vector2(_at(0, 0).x, base), Vector2(_at(_thickness, 0).x, base), SOFT, 1.5)
	var per_group := 5
	var totals := {}
	for i in _slices:
		totals[i / per_group] = totals.get(i / per_group, 0.0) + _slices[i].energy
	# Bars share one fixed scale, so shots can be compared.
	for g in totals:
		var width: float = per_group * _slice * _scale
		var high: float = minf(totals[g] / 400.0, 1.0) * room
		var x := _at(g * per_group * _slice, 0).x
		draw_rect(Rect2(x + 1, base - high, width - 2, high), CUT)
		if width > 26:
			_text(Vector2(x + width / 2, base - high - 4), "%d J" % roundi(totals[g]) if width > 40 else "%d" % roundi(totals[g]), 13, INK, true)
