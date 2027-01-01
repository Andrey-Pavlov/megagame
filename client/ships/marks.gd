extends Control
## Signs on top of the ship: fire, missing air, calls, pods, suits, computers,
## the handles of the bulkheads, and the pipes one asked to see. Always the same
## size, however far away the ship is.

const NETS := {
	"Computers": {net = 0, paint = Color("5c8cff")},
	"Power": {net = 1, paint = Color("ffe45c")},
	"Air": {net = 4, paint = Color("a8ecff")},
	"Water": {net = 5, paint = Color("3fb0ff")},
	"Fuel": {net = 2, paint = Color("ffa02e")},
	"Cooling": {net = 3, paint = Color("5cffc4")},
}
const FIRE := Color("ff7a1a")
const BAD := Color("ff4d5e")
const CALL := Color("ffd21f")
const SEES := Color("9fe8ff")

## What everything is for. Comes from the simulation program (content/ships_words.txt).
var words := {}
var inside: Node3D
## Names and sizes of the kinds of objects.
var items: Array[String] = []
var sizes: Array[Vector3] = []
## What the mouse is on: title, text, room, wall, place, ring.
var found := {}
var camera: Camera3D
var world: Node3D
var shown := ""
var calls := PackedInt32Array()
var computers := PackedFloat32Array()
var lockers := PackedFloat32Array()
## Per bulkhead: square, shut, obeys. Empty outside the game.
var bulkheads := PackedFloat32Array()
var over_wall := -1
var advised_wall := -1
## Number of the object that is the captain, or -1.
var captain := -1
## Per net: [place, place, state] for every stretch.
var _nets := {}
## Per bulkhead the room and the place in it that carry its handle.
var _roofs := {}


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


func about(what: String, name_of: String) -> String:
	return words.get(what + " " + name_of, "")


func forget() -> void:
	_nets.clear()
	_roofs.clear()
	captain = -1
	calls = PackedInt32Array()
	bulkheads = PackedFloat32Array()
	computers = PackedFloat32Array()
	lockers = PackedFloat32Array()


func net(n: int, list: PackedFloat32Array) -> void:
	var out := []
	for i in range(0, list.size(), 7):
		out.append([inside.locate(Vector3(list[i], list[i + 1], list[i + 2])), inside.locate(Vector3(list[i + 3], list[i + 4], list[i + 5])), list[i + 6]])
	_nets[n] = out


func screen(at: Vector3) -> Vector2:
	return camera.unproject_position(world.transform * at)


## Where the captain stands.
func _helm() -> Vector2:
	var raw: PackedByteArray = inside.ship.things.raw
	if captain < 0 or captain * 32 + 12 > raw.size():
		return Vector2(-100, -100)
	var at: Vector3 = inside.thing(captain, Vector3(raw.decode_float(captain * 32), raw.decode_float(captain * 32 + 4), raw.decode_float(captain * 32 + 8)))
	return screen(at) if at.is_finite() else Vector2(-100, -100)


## The handle above the ship that shuts a bulkhead.
func handle(n: int) -> Vector2:
	if not _roofs.has(n):
		# The highest room the bulkhead goes through carries it.
		var x := bulkheads[n * 3]
		var best := -1
		var high := -1.0
		for r in inside.ship.boxes:
			var b: Array = inside.ship.boxes[r]
			if absf(b[0].x + 0.01 - x) <= b[1].x * 0.5 and b[0].y + b[1].y * 0.5 > high and inside.has(r):
				high = b[0].y + b[1].y * 0.5
				best = r
		if best < 0:
			return Vector2(-100, -100)
		var spot: Array = inside.ship.boxes[best]
		_roofs[n] = [best, Vector3((x - spot[0].x) / spot[1].x + 0.5, inside.height(best), (5.0 - spot[0].z) / spot[1].z + 0.5)]
	return screen(inside.place(_roofs[n][0], _roofs[n][1])) - Vector2(0, 30)


func wall_at(at: Vector2) -> int:
	if inside == null or inside.ship == null:
		return -1
	for n in bulkheads.size() / 3:
		if handle(n).distance_to(at) < 17.0:
			return n
	return -1


## What lies under the mouse. Signs come first, then people, machines and pipes,
## and last the room around them.
func find(at: Vector2, room: int) -> Dictionary:
	var ship: Node3D = inside.ship
	var n := wall_at(at)
	if n >= 0:
		var shut := bulkheads[n * 3 + 1] > 0.2
		var obeys := bulkheads[n * 3 + 2] > 0.5
		return {title = "Bulkhead %d, %s" % [n + 1, "shut" if shut else "open"], room = -1, wall = n,
			text = "Click to %s every door through it. Nothing passes a shut bulkhead: no air, fire or people." % ("open" if shut else "shut") if obeys or shut else "It does not obey: no cable or no power here."}
	for c in computers.size() / 3:
		var r := int(computers[c * 3])
		if _on_sign(r, at):
			return {title = "Main computer" if c == 0 else "Backup computer", room = r, text = ("Works. " if computers[c * 3 + 1] > 0.5 else "GONE. ") + "You live in these two rooms. Lose both and nothing obeys you."}
	for l in lockers.size() / 2:
		if lockers[l * 2 + 1] > 0.0 and _on_sign(int(lockers[l * 2]), at):
			return {title = "Spacesuits: %d left" % int(lockers[l * 2 + 1]), room = int(lockers[l * 2]), text = "After \"Abandon ship\" people nearby can put one on and fly out through a hole."}
	for r in ship.boxes:
		if not inside.has(r) or ship.tanks[r]:
			continue
		if screen(inside.top(r)).distance_to(at + Vector2(0, 12)) < 13.0:
			var s: Array = inside.state(r)
			var place: String = ship.place_name(r)
			if r in calls:
				return {title = place + ": somebody calls", room = r, text = "Their message and the answers are on the left."}
			if s[3]:
				return {title = place + ": no signal", room = r, text = "Its sensors are broken. Nobody knows what goes on here."}
			if s[2] > 0.5:
				return {title = place + ": fire", room = r, text = "%.0f megawatt. It needs air: sprinklers, or a hatch to space if nobody is inside." % s[2]}
			if s[0] < 0.6 and inside.people(r) > 0:
				return {title = place + ": no air", room = r, text = "People here have seconds. Open a door to a room with air, or send oxygen."}
		if ship.kinds[r] == "pods" and _on_sign(r, at):
			return {title = "Escape pods", room = r, text = about("room", "pods")}
	if _helm().distance_to(at) < 11.0:
		return {title = "The captain", room = room, text = about("bridge", "captain"), ring = 9.0, place = world.transform.affine_inverse() * camera.project_position(at, 50.0)}
	var who: Array = inside.person_at(screen, at)
	if not who.is_empty():
		return {title = "Crew member" + ("" if who[2] else ", no air"), room = who[0], place = who[1], ring = 9.0,
			text = "In the %s. People also act by themselves: they patch holes, fight fires or panic." % ship.names[who[0]] if who[2] else "Unconscious in seconds, dead soon after. Needs air now."}
	if NETS.has(shown):
		for s in _nets.get(NETS[shown].net, []):
			if s[0][0] >= 0 and s[1][0] >= 0:
				var a := screen(inside.place(s[0][0], s[0][1]))
				var b := screen(inside.place(s[1][0], s[1][1]))
				if Geometry2D.get_closest_point_to_segment(at, a, b).distance_to(at) < 5.0:
					return {title = shown + [": cut here", ": works", ": nothing comes through"][clampi(int(s[2]), 0, 2)], room = s[0][0], text = about("system", shown), line = [a, b]}
	var thing := _thing_at(at)
	if not thing.is_empty():
		thing.room = room
		return thing
	if room >= 0:
		return _room_words(room)
	return {}


func _on_sign(r: int, at: Vector2) -> bool:
	return inside.has(r) and screen(inside.place(r, Vector3(0.5, 0.0, 0.5))).distance_to(at) < 11.0


func _room_words(r: int) -> Dictionary:
	var ship: Node3D = inside.ship
	var s: Array = inside.state(r)
	var lines := PackedStringArray()
	if about("room", ship.kinds[r]) != "":
		lines.append(about("room", ship.kinds[r]))
	if inside.broken.has(r):
		lines.append("Broken off from the rest of the ship.")
	if not ship.tanks[r]:
		if s[3]:
			lines.append("No signal from its sensors.")
		else:
			lines.append("Air %d%%, %d °C, %s%s." % [roundi(s[0] * 100), roundi(s[1] - 273), "1 person" if inside.people(r) == 1 else "%d people" % inside.people(r), ", on fire" if s[2] > 0.5 else ""])
		if inside.dark(r):
			lines.append("Striped: no cable or no power, does not obey.")
		lines.append("Click for its orders.")
	return {title = ship.place_name(r), room = r, text = "\n".join(lines)}


func _thing_at(at: Vector2) -> Dictionary:
	var raw: PackedByteArray = inside.ship.things.raw
	var side := camera.global_basis.x
	var best := INF
	var out := {}
	for i in raw.size() / 32:
		var what := raw.decode_float(i * 32 + 12)
		var kind := int(what)
		# A strip of something that burst has half a number more.
		if kind >= items.size() or what - kind > 0.25 or about("item", items[kind]) == "":
			continue
		var spot: Vector3 = inside.thing(i, Vector3(raw.decode_float(i * 32), raw.decode_float(i * 32 + 4), raw.decode_float(i * 32 + 8)))
		if not spot.is_finite():
			continue
		var p := world.transform * spot
		var half: float = maxf(sizes[kind].x, sizes[kind].y) * 0.5
		var middle := camera.unproject_position(p)
		var wide := maxf(middle.distance_to(camera.unproject_position(p + side * half)), 5.0)
		var far := middle.distance_to(at) / wide
		if far < 1.0 and wide < best:
			best = wide
			out = {title = items[kind].capitalize(), text = about("item", items[kind]), place = world.transform.affine_inverse() * p, ring = wide + 4.0}
	return out


func _process(_delta: float) -> void:
	if visible:
		queue_redraw()


func _write(at: Vector2, text: String, big: int, paint: Color) -> void:
	var font := get_theme_default_font()
	var wide := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, big).x
	draw_string(font, at + Vector2(-wide * 0.5, big * 0.36), text, HORIZONTAL_ALIGNMENT_LEFT, -1, big, paint)


func _flame(at: Vector2, size_of: float) -> void:
	var out := PackedVector2Array()
	for p in [Vector2(0, -1), Vector2(0.45, -0.35), Vector2(0.62, 0.25), Vector2(0.35, 0.8), Vector2(-0.35, 0.8), Vector2(-0.62, 0.25), Vector2(-0.3, -0.2)]:
		out.append(at + p * size_of)
	draw_colored_polygon(out, Color.WHITE)
	draw_circle(at + Vector2(0, 0.42) * size_of, size_of * 0.28, FIRE)


func _badge(at: Vector2, paint: Color, size_of: float) -> void:
	draw_circle(at, size_of + 2.0, Color(0, 0, 0, 0.75))
	draw_circle(at, size_of, paint)


func _small(r: int, text: String, paint: Color) -> void:
	if inside.has(r):
		var at := screen(inside.place(r, Vector3(0.5, 0.0, 0.5)))
		draw_circle(at, 9.0, Color(0.02, 0.04, 0.06, 0.8))
		draw_arc(at, 9.0, 0, TAU, 20, paint, 1.5, true)
		_write(at, text, 12, paint)


## A little camera.
static func camera_sign(on: CanvasItem, at: Vector2, paint: Color) -> void:
	on.draw_rect(Rect2(at + Vector2(-6, -4), Vector2(9, 8)).grow(1.5), Color(0, 0, 0, 0.75))
	on.draw_rect(Rect2(at + Vector2(-6, -4), Vector2(9, 8)), paint)
	on.draw_colored_polygon(PackedVector2Array([at + Vector2(3, 0), at + Vector2(7, -4), at + Vector2(7, 4)]), paint)


## Where the sign of a room's camera hangs: high in a corner.
func _lens(r: int) -> Vector2:
	return screen(inside.place(r, Vector3(0.12, inside.height(r), 0.88)))


func _draw() -> void:
	if inside == null or inside.ship == null:
		return
	_draw_net()
	var ship: Node3D = inside.ship
	for r in ship.boxes:
		if ship.kinds[r] == "pods":
			_small(r, "P", Color("ff9a50"))
	for n in lockers.size() / 2:
		if lockers[n * 2 + 1] > 0.0:
			_small(int(lockers[n * 2]), "S", Color("dfe8ee"))
	for n in computers.size() / 3:
		_small(int(computers[n * 3]), "C", Color("4dffb0") if computers[n * 3 + 1] > 0.5 else Color("ff3030"))
	for r in ship.boxes:
		var c: PackedFloat32Array = inside.camera(r)
		# All at once would hide the ship.
		if c.size() > 0 and c[0] > 0.5 and inside.has(r) and (r == inside.chosen or r == inside.over or inside.doubt(r) != 0):
			camera_sign(self, _lens(r), [SEES, Color("ffb347"), Color("59636c"), Color("59636c")][int(c[0]) - 1])
			if inside.doubt(r) != 0:
				_write(_lens(r) - Vector2(0, 11), "?!", 13, CALL)
	_draw_walls()
	if captain >= 0:
		var at := _helm()
		draw_arc(at, 8.0, 0, TAU, 24, Color("ffd76a"), 2.0, true)
		_write(at - Vector2(38, 0), "Captain", 13, Color("ffd76a"))
	if found.has("ring"):
		draw_arc(screen(found.place), found.ring, 0, TAU, 32, Color.WHITE, 2.0, true)
	elif found.has("line"):
		draw_line(found.line[0], found.line[1], Color.WHITE, 5.0)
	var beat := 1.0 + 0.1 * sin(Time.get_ticks_msec() * 0.008)
	for r in ship.boxes:
		if not inside.has(r) or ship.tanks[r]:
			continue
		var s: Array = inside.state(r)
		var at: Vector2 = screen(inside.top(r)) - Vector2(0, 12)
		if r in calls:
			_badge(at, CALL, 12.0 * beat)
			_write(at, "!", 18, Color.BLACK)
		elif s[3]:
			_badge(at, Color("7d8894"), 8.0)
			_write(at, "?", 13, Color.BLACK)
		elif s[2] > 0.5:
			_badge(at, FIRE, 11.0 * beat)
			_flame(at, 8.0)
		elif s[0] < 0.6 and inside.people(r) > 0:
			_badge(at, BAD, 11.0 * beat)
			_write(at, "air", 11, Color.WHITE)


func _draw_walls() -> void:
	for n in bulkheads.size() / 3:
		var shut := bulkheads[n * 3 + 1] > 0.2
		var obeys := bulkheads[n * 3 + 2] > 0.5
		var at := handle(n)
		var chosen := n == over_wall
		var paint := Color("eaf6ff") if shut else (Color("7fb6d6") if obeys else Color("59636c"))
		if n == advised_wall and not shut:
			paint = Color("73ff99")
		draw_line(at + Vector2(0, 11), at + Vector2(0, 30), paint, 2.0)
		var box := Rect2(at - Vector2(12, 12), Vector2(24, 24))
		draw_rect(box.grow(2), Color(0, 0, 0, 0.75))
		draw_rect(box, Color(paint, 1.0 if chosen or shut else 0.35))
		draw_rect(box, paint, false, 2.0)
		_write(at - Vector2(0, 22), str(n + 1), 13, paint)
		# Two door halves: together is shut.
		var gap := 0.5 if shut else 5.0
		var ink := Color("0b141b") if chosen or shut else Color.WHITE
		draw_rect(Rect2(at + Vector2(-gap - 4, -7), Vector2(4, 14)), ink)
		draw_rect(Rect2(at + Vector2(gap, -7), Vector2(4, 14)), ink)


func _draw_net() -> void:
	if not NETS.has(shown):
		return
	var net_of: Dictionary = NETS[shown]
	var fed := PackedVector2Array()
	var idle := PackedVector2Array()
	var cut := PackedVector2Array()
	for s in _nets.get(net_of.net, []):
		if s[0][0] < 0 or s[1][0] < 0:
			continue
		var a := screen(inside.place(s[0][0], s[0][1]))
		var b := screen(inside.place(s[1][0], s[1][1]))
		if s[2] < 0.5:
			var m := (a + b) * 0.5
			cut.append_array([m - Vector2(5, 5), m + Vector2(5, 5), m - Vector2(5, -5), m + Vector2(5, -5)])
		elif a.distance_squared_to(b) < 90000.0:
			(fed if s[2] < 1.5 else idle).append_array([a, b])
	for part in [[idle, Color(0.35, 0.38, 0.42, 0.9), 2.0], [fed, net_of.paint, 2.5], [cut, Color("ff2020"), 3.0]]:
		if not part[0].is_empty():
			draw_multiline(part[0], part[1], part[2])
