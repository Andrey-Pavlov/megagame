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
## Lights that run along pipes: stretches per second, and from one light to the next.
const FLOW := 4.0
const GAP := 4.0
const DOOR := Color("f4f1e0")
const HATCH := Color("ffb02e")
const HATCH_OPEN := Color("ff4d5e")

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
## Per door and hatch: hatch, room, behind, place, faces, open, obeys, whole.
var _ways := []
## Per bulkhead the room and the place in it that carry its handle.
var _roofs := {}


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


func about(what: String, name_of: String) -> String:
	return words.get(what + " " + name_of, "")


func forget() -> void:
	_nets.clear()
	_ways.clear()
	_roofs.clear()
	captain = -1
	calls = PackedInt32Array()
	bulkheads = PackedFloat32Array()
	computers = PackedFloat32Array()
	lockers = PackedFloat32Array()


func openings(list: PackedFloat32Array) -> void:
	_ways.clear()
	for i in range(0, list.size(), 9):
		_ways.append({hatch = list[i] > 0.5, room = int(list[i + 1]), behind = int(list[i + 2]), at = Vector3(list[i + 3], list[i + 4], list[i + 5]), faces = int(list[i + 6]),
			open = list[i + 7], obeys = int(list[i + 8]) & 1 != 0, whole = int(list[i + 8]) & 2 != 0})


## The frame of a door or hatch on the screen, or nothing when it is not there.
func frame_of(w: Dictionary) -> PackedVector2Array:
	var out := PackedVector2Array()
	if w.whole and inside.has(w.room):
		for p in inside.opening(w.room, w.at, w.faces, w.hatch):
			out.append(screen(p))
	return out


## The middle of the closest door or hatch that the mouse is on.
func _way_at(at: Vector2) -> Dictionary:
	var best := 9.0
	var out := {}
	for w in _ways:
		var f := frame_of(w)
		if f.is_empty():
			continue
		var middle := (f[0] + f[1] + f[2] + f[3]) * 0.25
		# When a door and a hatch are as close, the one of the chosen room counts.
		var far := middle.distance_to(at) - (5.0 if inside.chosen >= 0 and inside.chosen in [w.room, w.behind] else 0.0)
		if far < best:
			best = far
			out = w
	return out


## Every door stands in the wall between its two rooms, every hatch in a wall of its own, and pointing at them says what they are. Empty when all is well.
func check_openings(ship: Node3D) -> String:
	var said := {}
	for w in _ways:
		# A room can have a corner cut out, so one of the two rooms must end exactly here.
		var ends := false
		for r in [w.room, w.behind]:
			if r < 0:
				continue
			var box: Array = ship.boxes[r]
			var off: Vector3 = (w.at - box[0]).abs() - box[1] * 0.5
			if off.x > 0.3 or off.y > 0.3 or off.z > 0.3:
				return "an opening of %s is drawn outside it" % ship.place_name(r)
			# The real hull is rounder than the plan, so a hatch can be a little further in.
			ends = ends or off[w.faces] > (-1.6 if w.hatch else -0.3)
		if not ends:
			return "an opening of %s is not drawn in a wall: %s in %s" % [ship.place_name(w.room), w, ship.boxes[w.room]]
		var f := frame_of(w)
		if not f.is_empty():
			var found := find((f[0] + f[1] + f[2] + f[3]) * 0.25, w.room)
			if found.has("frame"):
				said[found.title.get_slice(",", 0)] = true
	if said.size() < 3:
		return "pointing at doors and hatches only tells of %s" % [said.keys()]
	return ""


func shutting() -> bool:
	return _ways.any(func(w): return not w.hatch and w.open < 0.9)


## What the damage under the mouse is, or nothing.
func _damage_at(at: Vector2) -> Dictionary:
	var ship: Node3D = inside.ship
	var best := 9.0
	var d := {}
	for x in inside.damaged:
		if x.kind == 3 or not inside.has(x.room):
			continue
		var far := screen(inside.place(x.room, x.lies.origin + Vector3.ONE * 0.5)).distance_to(at)
		if far < best:
			best = far
			d = x
	if d.is_empty():
		return {}
	var middle := screen(inside.place(d.room, d.lies.origin + Vector3.ONE * 0.5))
	var goes := "from the %s into space" % ship.names.get(d.room, "room") if d.behind < 0 else "between %s and %s" % [ship.place_name(d.room), ship.place_name(d.behind)]
	var title: String = ["Torn open", "Hole, %.1f m wide" % maxf(d.wide * 2.0, 0.1), "Hole, closed by the crew"][d.kind]
	return {title = title, room = d.room, ring_at = middle, text = goes.capitalize().left(1) + goes.substr(1) + ".\n" + about("damage", ["torn", "shot", "closed"][d.kind])}


func _draw_ways() -> void:
	var late := []
	for w in _ways:
		if inside.chosen >= 0 and inside.chosen in [w.room, w.behind]:
			late.append(w)
		else:
			_draw_way(w, false)
	for w in late:
		_draw_way(w, true)


func _draw_way(w: Dictionary, strong: bool) -> void:
	var f := frame_of(w)
	if f.is_empty():
		return
	var ring := f.duplicate()
	ring.append(f[0])
	var paint: Color = (HATCH if w.open < 0.1 else HATCH_OPEN) if w.hatch else DOOR
	if not w.obeys:
		paint = paint.darkened(0.45)
	# Shut hatches are many and rarely matter: quiet, until their room is chosen.
	var loud := 1.0 if strong or (w.hatch and w.open >= 0.1) else (0.35 if w.hatch else 0.8)
	var wide := 2.0 if strong else 1.2
	if strong:
		draw_polyline(ring, Color(0, 0, 0, 0.8), wide + 3.0, true)
	# A leaf that slides: what is filled is shut. Each is so wide that a thin one seen from the side stays visible.
	var shut: float = 1.0 - w.open
	if shut > 0.02:
		var a := f[0].lerp(f[1], shut)
		var b := f[3].lerp(f[2], shut)
		var leaf := PackedVector2Array([f[0], a, b, f[3]])
		if absf((a - f[0]).cross(f[3] - f[0])) > 1.0:
			draw_colored_polygon(leaf, Color(paint, loud * 0.9))
	draw_polyline(ring, Color(paint, loud), wide, true)
	if w.hatch and shut > 0.5:
		# The cross of a hatch, so that it differs by more than its colour.
		draw_line(f[0], f[2], Color(0.1, 0.05, 0.0, loud * 0.9), wide)
		draw_line(f[1], f[3], Color(0.1, 0.05, 0.0, loud * 0.9), wide)


func net(n: int, list: PackedFloat32Array) -> void:
	var out := []
	for i in range(0, list.size(), 8):
		out.append([inside.locate(Vector3(list[i], list[i + 1], list[i + 2])), inside.locate(Vector3(list[i + 3], list[i + 4], list[i + 5])), list[i + 6], list[i + 7]])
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
		var hurt: PackedInt32Array = inside.hurt(r)
		if (hurt[0] + hurt[1] > 0 or hurt[2] >= 0) and _bedside(r).distance_to(at) < 11.0:
			var beds := "%d free beds. They only help with air and power." % hurt[2] if hurt[2] >= 0 else "Medics come once they hear of it. \"Send medics\" is quicker." if not hurt[3] else "Medics are on their way."
			return {title = "%s: %s" % [ship.place_name(r), "%d bleeding, %d need a bed" % [hurt[0], hurt[1]] if hurt[0] + hurt[1] > 0 else "sick bay"], room = r, text = beds}
	if _helm().distance_to(at) < 11.0:
		return {title = "The captain", room = room, text = about("bridge", "captain"), ring = 9.0, place = world.transform.affine_inverse() * camera.project_position(at, 50.0)}
	var way := _way_at(at)
	if not way.is_empty():
		var f := frame_of(way)
		f.append(f[0])
		var how := "open" if way.open > 0.95 else ("shut" if way.open < 0.05 else "moving")
		var title := "Hatch to space, %s" % how if way.hatch else ("Stairs door, %s" if way.faces == 1 else "Door, %s") % how
		var place := "From the %s into space." % ship.names.get(way.room, "room") if way.hatch else "Between %s and %s." % [ship.place_name(way.room), ship.place_name(way.behind)]
		return {title = title, room = inside.chosen if way.behind == inside.chosen and way.behind >= 0 else way.room, frame = f,
			text = place + "\n" + about("opening", "hatch" if way.hatch else ("floor" if way.faces == 1 else "door")) + ("" if way.obeys else "\nIt does not obey: no cable or no power.")}
	var hurt := _damage_at(at)
	if not hurt.is_empty():
		return hurt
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


## A door or hatch as in the ship, for the legend.
static func way_sign(on: CanvasItem, at: Vector2, hatch: bool, shut: bool) -> void:
	var box := Rect2(at - Vector2(5, 6), Vector2(10, 12))
	var paint := (HATCH if shut else HATCH_OPEN) if hatch else DOOR
	if shut:
		on.draw_rect(box, Color(paint, 0.85))
	on.draw_rect(box, paint, false, 1.5)
	if hatch and shut:
		on.draw_line(box.position, box.end, Color(0.1, 0.05, 0), 1.5)
		on.draw_line(box.position + Vector2(10, 0), box.position + Vector2(0, 12), Color(0.1, 0.05, 0), 1.5)


## A little camera.
static func camera_sign(on: CanvasItem, at: Vector2, paint: Color) -> void:
	on.draw_rect(Rect2(at + Vector2(-6, -4), Vector2(9, 8)).grow(1.5), Color(0, 0, 0, 0.75))
	on.draw_rect(Rect2(at + Vector2(-6, -4), Vector2(9, 8)), paint)
	on.draw_colored_polygon(PackedVector2Array([at + Vector2(3, 0), at + Vector2(7, -4), at + Vector2(7, 4)]), paint)


## A cross: wounded, or free beds.
static func cross_sign(on: CanvasItem, at: Vector2, bad: bool) -> void:
	on.draw_rect(Rect2(at - Vector2(8, 8), Vector2(16, 16)), Color(0, 0, 0, 0.75))
	on.draw_rect(Rect2(at - Vector2(7, 7), Vector2(14, 14)), Color("d8203a") if bad else Color("1f9a55"))
	on.draw_rect(Rect2(at - Vector2(5, 1.8), Vector2(10, 3.6)), Color.WHITE)
	on.draw_rect(Rect2(at - Vector2(1.8, 5), Vector2(3.6, 10)), Color.WHITE)


## Where the sign for the wounded stands: on the floor in the middle.
func _bedside(r: int) -> Vector2:
	return screen(inside.place(r, Vector3(0.5, 0.0, 0.5)))


## Where the sign of a room's camera hangs: high in a corner.
func _lens(r: int) -> Vector2:
	return screen(inside.place(r, Vector3(0.12, inside.height(r), 0.88)))


func _draw() -> void:
	if inside == null or inside.ship == null:
		return
	if not inside.quiet:
		_draw_ways()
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
	elif found.has("ring_at"):
		draw_arc(found.ring_at, 11.0, 0, TAU, 24, Color.WHITE, 2.0, true)
	elif found.has("frame"):
		draw_polyline(found.frame, Color.WHITE, 3.0, true)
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
		var hurt: PackedInt32Array = inside.hurt(r)
		if hurt[0] + hurt[1] > 0:
			cross_sign(self, _bedside(r), true)
			_write(_bedside(r) + Vector2(14, 0), str(hurt[0] + hurt[1]), 13, Color.WHITE)
		elif hurt[2] >= 0:
			cross_sign(self, _bedside(r), false)
			_write(_bedside(r) + Vector2(14, 0), str(hurt[2]), 13, Color.WHITE)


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


## How far along a stretch, 0 to 1, something bright is on its way now, or -1. `behind`: stretches
## between the source and its beginning. So the lights run on from one stretch to the next.
static func pulse(time: float, behind: float) -> float:
	var at := fposmod(time * FLOW - behind, GAP)
	return at if at < 1.0 else -1.0


func _draw_net() -> void:
	if not NETS.has(shown):
		return
	var net_of: Dictionary = NETS[shown]
	var fed := PackedVector2Array()
	var idle := PackedVector2Array()
	var cut := PackedVector2Array()
	var drops := PackedVector2Array()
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
			if s[2] < 1.5:
				var p := pulse(inside.clock_now, s[3])
				if p >= 0.0:
					drops.append_array([a.lerp(b, p), a.lerp(b, minf(p + 0.3, 1.0))])
	for part in [[idle, Color(0.35, 0.38, 0.42, 0.9), 2.0], [fed, net_of.paint.darkened(0.35), 2.5], [drops, net_of.paint.lightened(0.6), 4.5], [cut, Color("ff2020"), 3.0]]:
		if not part[0].is_empty():
			draw_multiline(part[0], part[1], part[2])
