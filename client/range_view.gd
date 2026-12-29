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

const LEFT_OF_MUZZLE := 0.20
const RIGHT_OF_GEL := 0.22
const BULLET_LENGTH := 0.0268
const BULLET_WIDTH := 0.0079

const LANES_TOP := 92.0
const LANE_LEFT := 130.0
const LANE_GEL := 0.52 ## Where the gel starts, as a share of the width.

const EVENT_TEXT := {
	"entered_block": "enters",
	"started_tumbling": "starts to tumble",
	"turned_sideways": "sideways",
	"left_block": "leaves",
	"stopped_in_block": "stops",
}

## One entry per block: distance, thickness, slice, height, bullet, slices, events, trail.
var _blocks: Array[Dictionary] = []
var _hits: Array[int] = []
var _time := 0.0
var _awake := false
var _slow := false
var _problem := ""
var _scale := 800.0
var _zero := Vector2.ZERO


func receive(w: PackedStringArray) -> void:
	match w[0]:
		"clear":
			_blocks = []
			_hits = []
		"block":
			_blocks.append({distance = float(w[2]), thickness = float(w[3]), slice = float(w[4]),
				height = float(w[5]), bullet = {}, slices = {}, events = [], trail = PackedVector2Array()})
		"clock":
			_time = float(w[1])
			_awake = w[2] == "1"
			_slow = w[3] == "1"
		"bullet":
			var b := _blocks[int(w[1])]
			b.bullet = {x = float(w[2]), y = float(w[3]), angle = float(w[4]), tilt = float(w[5]),
				speed = float(w[6]), energy = float(w[7]), flight = w[8]}
			if b.bullet.x < 0.0:
				b.trail.append(Vector2(b.bullet.x, b.bullet.y))
		"slice":
			_blocks[int(w[1])].slices[int(w[2])] = {centre = float(w[3]), radius = float(w[4]),
				cut = float(w[5]), widest = float(w[6]), energy = float(w[7])}
		"event":
			var id := int(w[2])
			if id >= 0:
				_blocks[id].events.append({kind = w[1], time = float(w[3]), depth = float(w[4]),
					speed = float(w[5]), energy = float(w[6])})
			if w[1] == "entered_block":
				_hits.append(id)
		"problem":
			show_problem(w[1].replace("_", " "))
	queue_redraw()


func show_problem(text: String) -> void:
	# A named content problem says more than "the program stopped" after it.
	if _problem == "":
		_problem = text
	queue_redraw()


func _find(b: Dictionary, kind: String) -> Dictionary:
	for e in b.events:
		if e.kind == kind:
			return e
	return {}


## Every bullet hit its block and came out of it.
func all_went_through() -> bool:
	return _blocks.all(func(b): return not _find(b, "left_block").is_empty())


func _at(x: float, y: float) -> Vector2:
	return _zero + Vector2(x, -y) * _scale


func _text(pos: Vector2, text: String, font_size := 16, color := INK, centred := false) -> void:
	var font := get_theme_default_font()
	if centred:
		pos.x -= font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x / 2.0
	draw_string(font, pos, text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, color)


func _draw() -> void:
	if _problem != "":
		_text(Vector2(24, 40), "Gel test", 26)
		draw_multiline_string(get_theme_default_font(), Vector2(24, 80), _problem,
			HORIZONTAL_ALIGNMENT_LEFT, size.x - 48, 18, -1, CUT)
	elif _blocks.size() == 1:
		_draw_one(_blocks[0])
	elif _blocks.size() > 1:
		_draw_lanes()


func _draw_one(b: Dictionary) -> void:
	_scale = size.x / (LEFT_OF_MUZZLE + b.distance + b.thickness + RIGHT_OF_GEL)
	_zero = Vector2((LEFT_OF_MUZZLE + b.distance) * _scale, size.y * 0.47)
	_text(Vector2(24, 40), "AK-103 into %d cm of ballistic gel" % roundi(b.thickness * 100), 26)
	var line := "%.2f ms" % (_time * 1000.0)
	if not b.bullet.is_empty():
		if b.bullet.flight == "flying":
			line += "     bullet %d m/s, %d J" % [roundi(b.bullet.speed), roundi(b.bullet.energy)]
		else:
			line += "     the gel is still moving" if _awake else "     finished"
	_text(Vector2(24, 70), line, 18, SOFT)
	_draw_rifle(-b.distance)
	draw_rect(Rect2(_at(-0.03, -b.height / 2), Vector2(b.thickness + 0.06, 0.012) * _scale), SOFT)
	_draw_gel(b)
	_draw_ruler(b, 0.012)
	_draw_bullet(b)
	if not b.bullet.is_empty() and b.bullet.flight == "flying":
		var c := Vector2(size.x - 90, 84)
		draw_circle(c, 62, Color("f6f8f7"))
		draw_arc(c, 62, 0, TAU, 64, SOFT, 1.5, true)
		_bullet_shape(c, b.bullet.angle, 3600)
		_text(c + Vector2(-176, -40), "Bullet close-up", 15, SOFT)
	_draw_events(b)
	_draw_energy(b)


## One lane per distance. All flight paths share one scale; the gel is enlarged.
func _draw_lanes() -> void:
	_text(Vector2(24, 40), "AK-103 into gel: one shot per second, farthest first", 26)
	_text(Vector2(24, 70), "%.2f s" % _time, 22, INK)
	if _slow:
		_text(Vector2(110, 70), "slow motion", 18, CUT)
	elif not _awake and not _hits.is_empty():
		_text(Vector2(110, 70), "finished", 18, SOFT)

	var gel_x := size.x * LANE_GEL
	var farthest := 0.0
	var thickest := 0.0
	for b in _blocks:
		farthest = maxf(farthest, b.distance)
		thickest = maxf(thickest, b.thickness)
	var lane := (size.y - LANES_TOP - 34) / _blocks.size()
	var gel_scale := minf((lane - 8) / _blocks[0].height, (size.x - gel_x - 200) / thickest)
	var track := (gel_x - LANE_LEFT) / farthest

	for i in _blocks.size():
		var b := _blocks[i]
		var y := LANES_TOP + lane * (i + 0.5)
		_scale = gel_scale
		_zero = Vector2(gel_x, y)
		var muzzle := Vector2(gel_x - b.distance * track, y)
		draw_line(muzzle, Vector2(gel_x, y), Color(SOFT, 0.35), 1.0)
		_draw_small_rifle(muzzle, not _find(b, "fired").is_empty())
		var name_text := "%d m" % roundi(b.distance) if b.distance < 1000 else "%.0f km" % (b.distance / 1000)
		_text(Vector2(24, y + 7), name_text, 20)
		_draw_gel(b)

		var path := PackedVector2Array()
		for p in b.trail:
			path.append(Vector2(gel_x + p.x * track, y - p.y * track))
		if path.size() > 1:
			draw_polyline(path, COPPER, 2.0, true)
		if not b.bullet.is_empty() and b.bullet.flight != "gone":
			if b.bullet.x < -0.1:
				var spot := Vector2(gel_x + b.bullet.x * track, y - b.bullet.y * track)
				draw_circle(spot, 5, CUT)
				_text(spot + Vector2(0, -12), "%d m/s" % roundi(b.bullet.speed), 14, INK, true)
			else:
				_draw_bullet(b)
		_draw_result(b, i, Vector2(gel_x + thickest * gel_scale + 18, y))
	_draw_ruler(_blocks[-1], 0.0)


func _draw_result(b: Dictionary, id: int, pos: Vector2) -> void:
	var fired := _find(b, "fired")
	var hit := _find(b, "entered_block")
	if fired.is_empty():
		return
	if hit.is_empty():
		_text(pos + Vector2(0, -6), "fired at %.0f s" % fired.time, 15, SOFT)
		return
	_text(pos + Vector2(0, -20), "Hit %d of %d, flew %s" % [_hits.find(id) + 1, _blocks.size(), _short_time(hit.time - fired.time)], 15)
	_text(pos + Vector2(0, 0), "arrives %d m/s, %d J" % [roundi(hit.speed), roundi(hit.energy)], 15, SOFT)
	var out := _find(b, "left_block")
	var stop := _find(b, "stopped_in_block")
	if not out.is_empty():
		_text(pos + Vector2(0, 20), "leaves %d m/s, %d J" % [roundi(out.speed), roundi(out.energy)], 15, SOFT)
	elif not stop.is_empty():
		_text(pos + Vector2(0, 20), "stops at %d cm" % roundi(stop.depth * 100), 15, SOFT)


func _short_time(seconds: float) -> String:
	return "%.2f s" % seconds if seconds >= 0.1 else "%.0f ms" % (seconds * 1000)


func _draw_small_rifle(muzzle: Vector2, fired: bool) -> void:
	var c := STEEL if fired else SOFT
	var bar := func(x0: float, x1: float, y0: float, y1: float):
		draw_rect(Rect2(muzzle + Vector2(x0, y0), Vector2(x1 - x0, y1 - y0)), c)
	bar.call(-14, 0, -1, 1)     # barrel
	bar.call(-11, -9, -5, 0)    # front sight
	bar.call(-26, -13, -3, 2)   # handguard and receiver
	bar.call(-30, -26, -2, 4)   # grip end
	bar.call(-44, -28, -1, 5)   # stock
	draw_colored_polygon(PackedVector2Array([muzzle + Vector2(-23, 2), muzzle + Vector2(-18, 2),
		muzzle + Vector2(-14, 11), muzzle + Vector2(-19, 12)]), c)


func _draw_rifle(m: float) -> void:
	# Only the front of the rifle is in view. The muzzle is at x = m.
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


func _draw_gel(b: Dictionary) -> void:
	var gel := Rect2(_at(0, b.height / 2), Vector2(b.thickness, b.height) * _scale)
	draw_rect(gel, GEL)
	var slices: Dictionary = b.slices
	var wide: float = b.slice
	var half: float = b.height / 2
	var top := PackedVector2Array()
	var low := PackedVector2Array()
	for i in roundi(b.thickness / wide):
		if not slices.has(i):
			continue
		var s: Dictionary = slices[i]
		var x0 := i * wide
		draw_line(_at(x0 + wide / 2, minf(s.centre + s.widest, half)), _at(x0 + wide / 2, maxf(s.centre - s.widest, -half)),
			GEL.darkened(0.10), wide * _scale + 0.5)
		top.append(_at(x0 + wide / 2, minf(s.centre + s.radius, half)))
		low.append(_at(x0 + wide / 2, maxf(s.centre - s.radius, -half)))
	for i in range(1, top.size()):
		draw_colored_polygon(PackedVector2Array([top[i - 1], top[i], low[i], low[i - 1]]), CAVITY)
	if top.size() > 1:
		draw_polyline(top, GEL_EDGE, 1.5, true)
		draw_polyline(low, GEL_EDGE, 1.5, true)
	for i in slices:
		var s: Dictionary = slices[i]
		draw_rect(Rect2(_at(i * wide, s.centre + s.cut), Vector2(wide, s.cut * 2.0) * _scale), Color(CUT, 0.55))
	draw_rect(gel, GEL_EDGE, false, 2.0)


func _draw_ruler(b: Dictionary, gap: float) -> void:
	var step := 10 if b.thickness > 0.15 else 5
	if b.thickness * 100 / step * 34 > b.thickness * _scale:
		step = 20
	for cm in range(0, roundi(b.thickness * 100) + 1, step):
		var p := _at(cm / 100.0, -b.height / 2 - gap)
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


func _draw_bullet(b: Dictionary) -> void:
	if not b.bullet.is_empty() and b.bullet.flight != "gone":
		_bullet_shape(_at(b.bullet.x, b.bullet.y), b.bullet.angle, _scale)


func _draw_events(b: Dictionary) -> void:
	var known: Array = b.events.filter(func(e): return EVENT_TEXT.has(e.kind))
	var y := _at(0, b.height / 2).y
	for i in known.size():
		var e: Dictionary = known[i]
		var x := _at(clampf(e.depth, 0, b.thickness), 0).x
		var row := y - 26 - (i % 2) * 42
		draw_line(Vector2(x, y), Vector2(x, row + 6), INK, 1.5)
		var where := "%d m/s" % roundi(e.speed)
		if e.kind in ["started_tumbling", "turned_sideways", "stopped_in_block"]:
			where = "%.0f cm, " % (e.depth * 100) + where
		_text(Vector2(x, row - 14), EVENT_TEXT[e.kind], 15, INK, true)
		_text(Vector2(x, row + 2), where, 15, SOFT, true)


func _draw_energy(b: Dictionary) -> void:
	var base := size.y - 18
	var room := base - _at(0, -b.height / 2).y - 74
	if room < 20:
		return
	_text(Vector2(24, base - 24), "Energy the gel takes", 15, INK)
	_text(Vector2(24, base - 6), "from the bullet, by depth", 15, SOFT)
	draw_line(Vector2(_at(0, 0).x, base), Vector2(_at(b.thickness, 0).x, base), SOFT, 1.5)
	var per_group := 5
	var totals := {}
	var slices: Dictionary = b.slices
	var wide: float = b.slice
	for i in slices:
		totals[i / per_group] = totals.get(i / per_group, 0.0) + slices[i].energy
	# Bars share one fixed scale, so shots can be compared.
	for g in totals:
		var width: float = per_group * wide * _scale
		var high: float = minf(totals[g] / 400.0, 1.0) * room
		var x := _at(g * per_group * wide, 0).x
		draw_rect(Rect2(x + 1, base - high, width - 2, high), CUT)
		if width > 26:
			_text(Vector2(x + width / 2, base - high - 4), "%d J" % roundi(totals[g]) if width > 40 else "%d" % roundi(totals[g]), 13, INK, true)
