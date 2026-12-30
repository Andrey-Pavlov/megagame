extends "res://ships/room_map.gd"
## The big ship map of the game "save the ship". Shows people, shut doors and
## what obeys, and turns clicks into orders. The simulation decides what happens.

signal order(what: int, which: int)

const BULKHEAD := 0
const DOORS := 1
const HATCH := 2
const AIR := 7
const WATER := 8
const REFUSED := Color("6b7680")

## Per room: people with air, people without, flags. Per bulkhead: square, shut, obeys.
var rooms := PackedFloat32Array()
var bulkheads := PackedFloat32Array()
## What a click on a room does.
var click := DOORS
## Rooms from which somebody calls.
var calls := PackedInt32Array()
## Per stretch both ends (squares, decks, share of the width) and what it does.
var cables := PackedFloat32Array()
## Per computer: room, works, seconds of battery.
var computers := PackedFloat32Array()
## Per suit locker: room, suits left.
## What the sensors say, right or wrong: pressure, kelvin, fire, people, people without air, no signal.
var sensed := PackedFloat32Array()
var lockers := PackedFloat32Array()
var _over := Vector2(-1, -1)


func _init() -> void:
	step = 12.6
	row = 10.0
	custom_minimum_size = Vector2(60 * step + 8, 20 + 6 * (row * 3 + 3) + 22)
	mouse_exited.connect(func(): _over = Vector2(-1, -1); queue_redraw())


## Here it means: no computer reaches this room, or it has no electricity.
func dark(r: int) -> bool:
	return rooms.size() > r * 3 + 2 and not ship.tanks[r] and _flags(r) & 16 == 0


## Coloured by what the sensors say, not by what is true.
func colour(r: int) -> Color:
	if sensed.size() < r * 6 + 6 or ship.tanks[r]:
		return super.colour(r)
	if sensed[r * 6 + 5] > 0.5:
		return Color("3a3440")
	var air := sensed[r * 6]
	if sensed[r * 6 + 2] > 1.0:
		return Color("ff7a1a")
	if air > 1.6:
		return Color("f2d24a")
	if sensed[r * 6 + 1] > 340.0 and air > 0.1:
		return Color("c0452a")
	return Color("10161d").lerp(Color("4aa3c8"), clampf(air, 0.0, 1.0))


func _spot(i: int) -> Vector2:
	var deck := minf(floorf(cables[i + 1] + 0.01), 5.0)
	return Vector2(cables[i] * step, 20 + (5.0 - deck) * (row * 3 + 3) + clampf(cables[i + 2], 0.0, 1.0) * row * 3)


func _draw_cables() -> void:
	var good := PackedVector2Array()
	var idle := PackedVector2Array()
	for i in range(0, cables.size(), 7):
		var a := _spot(i)
		var b := _spot(i + 3)
		if cables[i + 6] < 0.5:
			var m := (a + b) * 0.5
			draw_line(m - Vector2(2, 2), m + Vector2(2, 2), Color("ff3030"), 1.5)
			draw_line(m - Vector2(2, -2), m + Vector2(2, -2), Color("ff3030"), 1.5)
		elif a.distance_squared_to(b) > 0.5:
			(good if cables[i + 6] < 1.5 else idle).append_array([a, b])
	if not good.is_empty():
		draw_multiline(good, Color(0.1, 0.2, 0.75, 0.9), 1)
	if not idle.is_empty():
		draw_multiline(idle, Color(0.1, 0.12, 0.15, 0.8), 1)


func _mark(r: int, text: String, paint: Color) -> void:
	var at := place(r).get_center()
	draw_rect(Rect2(at - Vector2(7, 7), Vector2(14, 14)), Color(0, 0, 0, 0.85))
	draw_string(get_theme_default_font(), at + Vector2(-5, 5), text, HORIZONTAL_ALIGNMENT_LEFT, -1, 14, paint)


func _flags(r: int) -> int:
	return int(rooms[r * 3 + 2]) if rooms.size() > r * 3 + 2 else 0


func _wall(n: int) -> Rect2:
	return Rect2(bulkheads[n * 3] * step - 6, 6, 11, size.y - 24)


## What the mouse points at: [order, number], or nothing.
func _target(at: Vector2) -> Array:
	for n in bulkheads.size() / 3:
		if _wall(n).has_point(at):
			return [BULKHEAD, n]
	if ship != null:
		for r in ship.boxes:
			if place(r).has_point(at):
				return [click, r]
	return []


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_over = event.position
		queue_redraw()
	elif event is InputEventMouseButton and event.pressed:
		var t := _target(event.position)
		if t.is_empty():
			return
		if event.button_index == MOUSE_BUTTON_RIGHT and t[0] != BULKHEAD:
			t[0] = HATCH
		if event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
			order.emit(t[0], t[1])
			accept_event()


func _draw() -> void:
	if ship == null or ship.boxes.is_empty():
		return
	var font := get_theme_default_font()
	for r in ship.boxes:
		var box := place(r)
		var flags := _flags(r)
		draw_rect(box, colour(r))
		if ship.armoured.has(r):
			draw_rect(box, Color("20262b"), false, 3)
		if flags & 1:
			draw_rect(box.grow(-1), Color(1, 1, 1, 0.45) if flags & 32 else Color.WHITE, false, 2)
		if flags & 2:
			draw_rect(box.grow(-1), Color("ff4fd8"), false, 2)
		if flags & 64:
			draw_rect(box.grow(-3), Color("49b8ff"), false, 2)
		if flags & 128:
			for x in range(int(box.position.x) + 5, int(box.end.x) - 2, 9):
				for y in range(int(box.position.y) + 5, int(box.end.y) - 4, 8):
					draw_line(Vector2(x, y), Vector2(x - 2, y + 4), Color("8fe0ff"), 1.5)
		if dark(r):
			for x in range(int(box.position.x) + 4, int(box.end.x), 8):
				draw_line(Vector2(x, box.position.y), Vector2(x - 3, box.end.y), Color(0, 0, 0, 0.55), 1)
		if rooms.size() > r * 3 + 1:
			var count := int(rooms[r * 3]) + int(rooms[r * 3 + 1])
			for n in count:
				var dot := Vector2(box.position.x + 7 + (n % int(maxf(1, (box.size.x - 8) / 8))) * 8, box.position.y + row * 0.5 + floorf(n / maxf(1, floorf((box.size.x - 8) / 8))) * 8)
				draw_circle(dot, 3.2, Color.BLACK)
				draw_circle(dot, 2.4, Color("ffe14a") if n < rooms[r * 3] else Color("ff3b3b"))
	_draw_cables()
	for r in ship.boxes:
		if ship.kinds[r] == "pods":
			_mark(r, "P", Color("ff9a50"))
	for n in lockers.size() / 2:
		if lockers[n * 2 + 1] > 0.0 and ship.boxes.has(int(lockers[n * 2])):
			_mark(int(lockers[n * 2]), "S", Color.WHITE)
	for n in computers.size() / 3:
		_mark(int(computers[n * 3]), "C", Color("4dffb0") if computers[n * 3 + 1] > 0.5 else Color("ff3030"))
	for r in calls:
		_mark(r, "!", Color("ffd21f"))
	for r in ship.boxes:
		if sensed.size() > r * 6 + 5 and sensed[r * 6 + 5] > 0.5 and not ship.tanks[r] and not r in calls:
			_mark(r, "?", Color("9fb0bb"))
	for n in bulkheads.size() / 3:
		var x := bulkheads[n * 3] * step - 0.5
		var shut := bulkheads[n * 3 + 1] > 0.2
		var obeys := bulkheads[n * 3 + 2] > 0.5
		var paint := Color.WHITE if shut else (Color("ffb347") if obeys else REFUSED)
		draw_line(Vector2(x, 14), Vector2(x, size.y - 22), paint, 4.0 if bulkheads[n * 3 + 1] > 0.7 else (2.5 if shut else 1.5))
		draw_colored_polygon(PackedVector2Array([Vector2(x - 6, 5), Vector2(x + 6, 5), Vector2(x, 14)]), paint)
	draw_string(font, Vector2(0, size.y - 4), _hint(), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("dfe8ee"))


func _hint() -> String:
	var t := _target(_over)
	if t.is_empty():
		return "Yellow dot: person with air. Red dot: without. Click a bulkhead line or a room."
	if t[0] == BULKHEAD:
		var n: int = t[1] * 3
		if bulkheads[n + 2] < 0.5 and bulkheads[n + 1] < 0.2:
			return "Bulkhead: does not answer now"
		return "Bulkhead: click to %s all its doors" % ("open" if bulkheads[n + 1] > 0.2 else "shut")
	var r: int = t[1]
	var flags := _flags(r)
	var text: String = ship.names[r]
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
