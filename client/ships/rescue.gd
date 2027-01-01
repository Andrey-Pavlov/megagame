extends Control
## The ship of the game "save the ship" as a simple model of blocks, with room
## between the decks to look inside. Drag to turn it, click to give orders, pick
## a system to see its pipes. The simulation decides what happens.

signal order(what: int, which: int)

const BULKHEAD := 0
const DOORS := 1
const HATCH := 2
const AIR := 7
const WATER := 8
const REFUSED := Color("6b7680")
## Height of a block and from deck to deck, counted in squares.
const THICK := 0.7
const LIFT := 3.6
const SUN := [1.0, 0.72, 0.55]
## Pipes: paint, and what a click on a room does while they are shown.
const SYSTEMS := {
	"Doors": {net = 0, paint = Color("3560e8", 0.75), click = DOORS, about = "control cables"},
	"Hatches": {net = 0, paint = Color("3560e8", 0.75), click = HATCH, about = "control cables"},
	"Air": {net = 4, paint = Color("a8ecff"), click = AIR, about = "air ducts"},
	"Water": {net = 5, paint = Color("3fb0ff"), click = WATER, about = "water main"},
	"Power": {net = 1, paint = Color("ffe45c"), click = DOORS, about = "power cables"},
	"Fuel": {net = 2, paint = Color("ffa02e"), click = DOORS, about = "fuel pipe"},
	"Cooling": {net = 3, paint = Color("5cffc4"), click = DOORS, about = "cooling pipe"},
}

var ship: Node3D
## Per room: people with air, people without, flags. Per bulkhead: square, shut, obeys.
var rooms := PackedFloat32Array()
var bulkheads := PackedFloat32Array()
## Rooms from which somebody calls.
var calls := PackedInt32Array()
## Per net its stretches: both ends (squares, decks, squares across) and what it does.
var nets := {}
## Per computer: room, works, seconds of battery.
var computers := PackedFloat32Array()
## Per suit locker: room, suits left.
var lockers := PackedFloat32Array()
## What the sensors say, right or wrong: pressure, kelvin, fire, people, people without air, no signal.
var sensed := PackedFloat32Array()
var shown := "Doors"

var _turn := -0.24
var _tilt := 0.42
var _over := Vector2(-1, -1)
var _dragged := 0.0
var _pressed := false
## Worked out again only when the view changes: drawing order and the faces of every room.
var _order := []
var _faces := {}
var _scale := 1.0
var _middle := Vector2.ZERO
var _long := 60.0


func _init() -> void:
	custom_minimum_size = Vector2(764, 284)
	mouse_exited.connect(func(): _over = Vector2(-1, -1); queue_redraw())
	resized.connect(_look)


func forget() -> void:
	rooms = PackedFloat32Array()
	calls = PackedInt32Array()
	nets.clear()
	_faces.clear()


func choose(what: String) -> void:
	shown = what
	queue_redraw()


## Place in the ship (squares from the stern, decks, squares across) to a place on the screen.
func _flat(p: Vector3) -> Vector2:
	var x := p.x - _long * 0.5
	var z := p.z - 5.0
	var across := x * cos(_turn) + z * sin(_turn)
	var deep := -x * sin(_turn) + z * cos(_turn)
	return _middle + Vector2(across, deep * sin(_tilt) - p.y * LIFT * cos(_tilt)) * _scale


func _depth(p: Vector3) -> float:
	return (-(p.x - _long * 0.5) * sin(_turn) + (p.z - 5.0) * cos(_turn)) * cos(_tilt) + p.y * LIFT * sin(_tilt)


func _look() -> void:
	_faces.clear()
	if ship == null or ship.boxes.is_empty():
		return
	_long = 1.0
	for r in ship.boxes:
		_long = maxf(_long, ship.boxes[r][0].x + ship.boxes[r][1].x * 0.5)
	# As large as fits.
	_scale = 1.0
	_middle = Vector2.ZERO
	var low := Vector2.INF
	var high := -Vector2.INF
	for r in ship.boxes:
		var b: Array = ship.boxes[r]
		for n in 8:
			var at := _flat(b[0] + b[1] * Vector3(0.5 if n & 1 else -0.5, 0.5 if n & 2 else -0.5, 0.5 if n & 4 else -0.5))
			low = low.min(at)
			high = high.max(at)
	var room := size - Vector2(20, 50)
	_scale = minf(room.x / (high.x - low.x), room.y / (high.y - low.y))
	_middle = Vector2(size.x * 0.5, 26 + room.y * 0.5) - (low + high) * 0.5 * _scale
	_order = ship.boxes.keys()
	var far := {}
	for r in _order:
		var b: Array = ship.boxes[r]
		far[r] = roundf(b[0].y - b[1].y * 0.5) * 1000.0 + _depth(b[0])
		var l: Vector3 = b[0] - b[1] * 0.5 + Vector3(0.06, 0, 0.06)
		var h: Vector3 = b[0] + b[1] * 0.5 - Vector3(0.06, 0, 0.06)
		h.y = l.y + b[1].y - 1.0 + THICK / LIFT
		var x := h.x if sin(_turn) < 0.0 else l.x
		var z := h.z if cos(_turn) > 0.0 else l.z
		var faces := []
		for four in [[Vector3(l.x, h.y, l.z), Vector3(h.x, h.y, l.z), Vector3(h.x, h.y, h.z), Vector3(l.x, h.y, h.z)],
				[Vector3(l.x, l.y, z), Vector3(h.x, l.y, z), Vector3(h.x, h.y, z), Vector3(l.x, h.y, z)],
				[Vector3(x, l.y, l.z), Vector3(x, l.y, h.z), Vector3(x, h.y, h.z), Vector3(x, h.y, l.z)]]:
			faces.append(PackedVector2Array(four.map(_flat)))
		_faces[r] = faces
	_order.sort_custom(func(a, b): return far[a] < far[b])


## No computer reaches this room, or it has no electricity.
func dark(r: int) -> bool:
	return rooms.size() > r * 3 + 2 and not ship.tanks[r] and _flags(r) & 16 == 0


## Coloured by what the sensors say, not by what is true.
func colour(r: int) -> Color:
	if ship.tanks[r]:
		if ship.values.size() <= r * 8 + 7:
			return Color("3f7fa0")
		var full := {"fuel": Color("d8a02a"), "water": Color("3a8fe0"), "oxygen": Color("8fe0c8")}
		var how: float = ship.values[r * 8] / 6.0 if ship.kinds[r] == "oxygen" else ship.values[r * 8 + 6]
		return Color("16202a").lerp(full.get(ship.kinds[r], Color.WHITE), clampf(how, 0.0, 1.0))
	if sensed.size() < r * 6 + 6:
		return Color("4aa3c8")
	if sensed[r * 6 + 5] > 0.5:
		return Color("4a4252")
	var air := sensed[r * 6]
	if sensed[r * 6 + 2] > 1.0:
		return Color("ff7a1a")
	if air > 1.6:
		return Color("f2d24a")
	if sensed[r * 6 + 1] > 340.0 and air > 0.1:
		return Color("c0452a")
	return Color("1a2027").lerp(Color("4aa3c8"), clampf(air, 0.0, 1.0))


func _flags(r: int) -> int:
	return int(rooms[r * 3 + 2]) if rooms.size() > r * 3 + 2 else 0


## A place on the floor of a room, given as shares of its length and width.
func _spot(r: int, u: float, v: float) -> Vector2:
	var top: PackedVector2Array = _faces[r][0]
	return top[0] + (top[1] - top[0]) * u + (top[3] - top[0]) * v


## The knob above the ship that shuts a bulkhead.
func knob(n: int) -> Vector2:
	return _flat(Vector3(bulkheads[n * 3], 5.9, 5.0))


## What the mouse points at: [order, number], or nothing.
func _target(at: Vector2) -> Array:
	if ship == null or _faces.is_empty():
		return []
	for n in bulkheads.size() / 3:
		if knob(n).distance_to(at) < 13.0:
			return [BULKHEAD, n]
	for i in range(_order.size() - 1, -1, -1):
		for face in _faces[_order[i]]:
			if Geometry2D.is_point_in_polygon(at, face):
				return [SYSTEMS[shown].click, _order[i]]
	return []


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_over = event.position
		if _pressed:
			_dragged += event.relative.length()
			if _dragged > 6.0:
				_turn = wrapf(_turn - event.relative.x * 0.008, -PI, PI)
				_tilt = clampf(_tilt + event.relative.y * 0.006, 0.12, 1.45)
				_look()
		queue_redraw()
		accept_event()
	elif event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
			_pressed = true
			_dragged = 0.0
		elif event.button_index == MOUSE_BUTTON_LEFT:
			if _pressed and _dragged <= 6.0:
				_act(event.position, false)
			_pressed = false
		elif event.button_index == MOUSE_BUTTON_RIGHT and event.pressed:
			_act(event.position, true)
		accept_event()


func _act(at: Vector2, hatch: bool) -> void:
	var t := _target(at)
	if t.is_empty():
		return
	if hatch and t[0] != BULKHEAD:
		t[0] = HATCH
	order.emit(t[0], t[1])


func _loop(face: PackedVector2Array, paint: Color, wide: float) -> void:
	draw_polyline(PackedVector2Array([face[0], face[1], face[2], face[3], face[0]]), paint, wide)


func _draw_room(r: int, chosen: bool) -> void:
	var paint := colour(r)
	if chosen:
		paint = paint.lightened(0.3)
	var faces: Array = _faces[r]
	for n in [2, 1, 0]:
		draw_colored_polygon(faces[n], Color(paint * SUN[n], 1.0))
	var top: PackedVector2Array = faces[0]
	var flags := _flags(r)
	_loop(top, Color(0, 0, 0, 0.5), 1.0)
	if dark(r):
		var lines := PackedVector2Array()
		var count := maxi(2, int(top[0].distance_to(top[1]) / 9.0))
		for n in count:
			lines.append_array([_spot(r, (n + 0.5) / count, 0.0), _spot(r, (n + 0.5) / count, 1.0)])
		draw_multiline(lines, Color(0, 0, 0, 0.5), 1.0)
	if ship.armoured.has(r):
		_loop(top, Color("20262b"), 3.0)
	if flags & 1:
		_loop(top, Color(1, 1, 1, 0.45) if flags & 32 else Color.WHITE, 2.0)
	if flags & 2:
		_loop(top, Color("ff4fd8"), 2.5)
	if flags & 64:
		_loop(PackedVector2Array([_spot(r, 0.08, 0.15), _spot(r, 0.92, 0.15), _spot(r, 0.92, 0.85), _spot(r, 0.08, 0.85)]), Color("8fe8ff"), 1.5)
	if flags & 128:
		for u in 5:
			for v in 2:
				var at := _spot(r, 0.1 + 0.2 * u, 0.3 + 0.4 * v)
				draw_line(at, at + Vector2(-2, 5), Color("c4f2ff"), 1.5)
	if rooms.size() > r * 3 + 1:
		var count := int(rooms[r * 3]) + int(rooms[r * 3 + 1])
		var beside := maxi(1, mini(count, 6))
		var lines := ceili(count / float(beside))
		for n in count:
			var dot := _spot(r, (n % beside + 0.6) / (beside + 0.2), (floorf(n / float(beside)) + 0.5) / lines)
			draw_circle(dot, 3.0, Color.BLACK)
			draw_circle(dot, 2.2, Color("ffe14a") if n < rooms[r * 3] else Color("ff3b3b"))


func _draw_net(paint: Color, list: PackedFloat32Array) -> void:
	var good := PackedVector2Array()
	var idle := PackedVector2Array()
	var cut := PackedVector2Array()
	for i in range(0, list.size(), 7):
		var a := _flat(Vector3(list[i], minf(list[i + 1], 6.0), list[i + 2]))
		var b := _flat(Vector3(list[i + 3], minf(list[i + 4], 6.0), list[i + 5]))
		if list[i + 6] < 0.5:
			var m := (a + b) * 0.5
			cut.append_array([m - Vector2(3, 3), m + Vector2(3, 3), m - Vector2(3, -3), m + Vector2(3, -3)])
		else:
			(good if list[i + 6] < 1.5 else idle).append_array([a, b])
	for set in [[idle, Color(0.05, 0.06, 0.08, 0.9), 1.5], [good, paint, 1.5], [cut, Color("ff2020"), 2.0]]:
		if not set[0].is_empty():
			draw_multiline(set[0], set[1], set[2])


func _mark(r: int, text: String, paint: Color) -> void:
	if not _faces.has(r):
		return
	var at := _spot(r, 0.5, 0.5)
	draw_circle(at, 8.0, Color(0, 0, 0, 0.85))
	draw_string(get_theme_default_font(), at + Vector2(-5, 5), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, paint)


func _draw() -> void:
	if ship == null or ship.boxes.is_empty():
		return
	if _faces.is_empty():
		_look()
	var over := _target(_over) if not (_pressed and _dragged > 6.0) else []
	# Frames of the bulkheads: the far half behind the rooms, the knobs on top.
	for r in _order:
		_draw_room(r, not over.is_empty() and over[0] != BULKHEAD and over[1] == r)
	_draw_net(SYSTEMS[shown].paint, nets.get(SYSTEMS[shown].net, PackedFloat32Array()))
	for r in _order:
		if ship.kinds[r] == "pods":
			_mark(r, "P", Color("ff9a50"))
	for n in lockers.size() / 2:
		if lockers[n * 2 + 1] > 0.0:
			_mark(int(lockers[n * 2]), "S", Color.WHITE)
	for n in computers.size() / 3:
		_mark(int(computers[n * 3]), "C", Color("4dffb0") if computers[n * 3 + 1] > 0.5 else Color("ff3030"))
	for r in _order:
		if sensed.size() > r * 6 + 5 and sensed[r * 6 + 5] > 0.5 and not ship.tanks[r] and not r in calls:
			_mark(r, "?", Color("9fb0bb"))
	for r in calls:
		_mark(r, "!", Color("ffd21f"))
	for n in bulkheads.size() / 3:
		var x := bulkheads[n * 3]
		var shut := bulkheads[n * 3 + 1] > 0.2
		var paint := Color.WHITE if shut else (Color("ffb347") if bulkheads[n * 3 + 2] > 0.5 else REFUSED)
		var chosen: bool = not over.is_empty() and over[0] == BULKHEAD and over[1] == n
		var frame := PackedVector2Array([_flat(Vector3(x, 0, 0)), _flat(Vector3(x, 0, 10)), _flat(Vector3(x, 5.6, 10)), _flat(Vector3(x, 5.6, 0))])
		if shut or chosen:
			draw_colored_polygon(frame, Color(paint, 0.22 if bulkheads[n * 3 + 1] > 0.7 else 0.1))
		_loop(frame, Color(paint, 0.9 if shut or chosen else 0.4), 2.0 if shut else 1.0)
		var at := knob(n)
		draw_line(at, _flat(Vector3(x, 5.6, 5)), paint, 1.5)
		draw_circle(at, 9.0 if chosen else 7.0, Color.BLACK)
		draw_circle(at, 7.5 if chosen else 5.5, paint)
	draw_string(get_theme_default_font(), Vector2(2, size.y - 5), _hint(over), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("dfe8ee"))


func _hint(t: Array) -> String:
	if t.is_empty():
		return "Drag: turn. Click a knob: bulkhead. Click a room: %s. Lines: %s, red where cut." % [
			{DOORS: "doors", HATCH: "hatch to space", AIR: "oxygen", WATER: "sprinklers"}[SYSTEMS[shown].click], SYSTEMS[shown].about]
	if t[0] == BULKHEAD:
		var n: int = t[1] * 3
		if bulkheads[n + 2] < 0.5 and bulkheads[n + 1] < 0.2:
			return "Bulkhead: does not answer now"
		return "Bulkhead: click to %s all its doors" % ("open" if bulkheads[n + 1] > 0.2 else "shut")
	var r: int = t[1]
	var flags := _flags(r)
	var text: String = ship.names[r]
	if ship.tanks[r]:
		return text + "   a tank, it has no doors"
	if sensed.size() > r * 6 + 5:
		text += "   no signal from its sensors" if sensed[r * 6 + 5] > 0.5 else "   sensors: air %d%%, %d °C" % [roundi(sensed[r * 6] * 100), roundi(sensed[r * 6 + 1] - 273)]
	if rooms.size() > r * 3 + 1:
		text += "   people %d" % int(rooms[r * 3] + rooms[r * 3 + 1])
	if dark(r):
		return text + "   no cable or no power: does not answer"
	if t[0] == HATCH:
		return text + ("   click to %s its hatch to space" % ("shut" if flags & 2 else "open") if flags & 10 else "   no hatch can open now")
	if t[0] == AIR:
		return text + ("   oxygen flows in, click to stop" if flags & 64 else "   click to let in oxygen: air for people, and food for a fire")
	if t[0] == WATER:
		return text + ("   sprinklers run, click to stop" if flags & 128 else "   click for sprinklers: they put out fire, but water carries current")
	return text + ("   click to %s its doors" % ("open" if flags & 1 else "shut") if flags & 5 else "   no doors can shut now")
