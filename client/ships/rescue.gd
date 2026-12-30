extends "res://ships/room_map.gd"
## The big ship map of the game "save the ship". Shows people, shut doors and
## what obeys, and turns clicks into orders. The simulation decides what happens.

signal order(what: int, which: int)

const BULKHEAD := 0
const DOORS := 1
const HATCH := 2
const REFUSED := Color("6b7680")

## Per room: people with air, people without, flags. Per bulkhead: square, shut, obeys.
var rooms := PackedFloat32Array()
var bulkheads := PackedFloat32Array()
var open_to_space := false
var _over := Vector2(-1, -1)


func _init() -> void:
	step = 12.6
	row = 10.0
	custom_minimum_size = Vector2(60 * step + 8, 20 + 6 * (row * 3 + 3) + 22)
	mouse_exited.connect(func(): _over = Vector2(-1, -1); queue_redraw())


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
				return [HATCH if open_to_space else DOORS, r]
	return []


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_over = event.position
		queue_redraw()
	elif event is InputEventMouseButton and event.pressed:
		var t := _target(event.position)
		if t.is_empty():
			return
		if event.button_index == MOUSE_BUTTON_RIGHT and t[0] == DOORS:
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
		if flags & 1:
			draw_rect(box.grow(-1), Color.WHITE, false, 2)
		if flags & 2:
			draw_rect(box.grow(-1), Color("ff4fd8"), false, 2)
		if dark(r):
			for x in range(int(box.position.x) + 4, int(box.end.x), 8):
				draw_line(Vector2(x, box.position.y), Vector2(x - 3, box.end.y), Color(0, 0, 0, 0.55), 1)
		if rooms.size() > r * 3 + 1:
			var count := int(rooms[r * 3]) + int(rooms[r * 3 + 1])
			for n in count:
				var dot := Vector2(box.position.x + 7 + (n % int(maxf(1, (box.size.x - 8) / 8))) * 8, box.position.y + row * 0.5 + floorf(n / maxf(1, floorf((box.size.x - 8) / 8))) * 8)
				draw_circle(dot, 3.2, Color.BLACK)
				draw_circle(dot, 2.4, Color("ffe14a") if n < rooms[r * 3] else Color("ff3b3b"))
	for n in bulkheads.size() / 3:
		var x := bulkheads[n * 3] * step - 0.5
		var shut := bulkheads[n * 3 + 1] > 0.5
		var obeys := bulkheads[n * 3 + 2] > 0.5
		var paint := Color.WHITE if shut else (Color("ffb347") if obeys else REFUSED)
		draw_line(Vector2(x, 14), Vector2(x, size.y - 22), paint, 4.0 if shut else 1.5)
		draw_colored_polygon(PackedVector2Array([Vector2(x - 6, 5), Vector2(x + 6, 5), Vector2(x, 14)]), paint)
	draw_string(font, Vector2(0, size.y - 4), _hint(), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("dfe8ee"))


func _hint() -> String:
	var t := _target(_over)
	if t.is_empty():
		return "Yellow dot: person with air. Red dot: without. Click a bulkhead line or a room."
	if t[0] == BULKHEAD:
		var n: int = t[1] * 3
		if bulkheads[n + 2] < 0.5 and bulkheads[n + 1] < 0.5:
			return "Bulkhead: does not answer now"
		return "Bulkhead: click to %s all its doors" % ("open" if bulkheads[n + 1] > 0.5 else "shut")
	var r: int = t[1]
	var flags := _flags(r)
	var text: String = ship.names[r]
	if ship.values.size() > r * 8 + 7:
		text += "   air %d%%   %d °C" % [roundi(ship.values[r * 8] * 100), roundi(ship.values[r * 8 + 2] - 273)]
	if rooms.size() > r * 3 + 1:
		text += "   people %d" % int(rooms[r * 3] + rooms[r * 3 + 1])
	if dark(r):
		return text + "   no power: does not answer"
	if t[0] == HATCH:
		return text + ("   click to %s its hatch to space" % ("shut" if flags & 2 else "open") if flags & 10 else "   no hatch can open now")
	return text + ("   click to %s its doors" % ("open" if flags & 1 else "shut") if flags & 5 else "   no doors can shut now")
