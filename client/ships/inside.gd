extends Node3D
## The rooms and people of one ship, seen through its walls. Every room is a
## glass box. Drawn true it follows the corners of the real room, so it bends,
## tilts and flies off with the metal. Drawn straight it is a tidy plan: every
## room as it was built, level, and parts that broke off a little aside.
## The simulation decides; this only draws.

const CHOSEN := 1
const OVER := 2
const SHUT := 4
const DARK := 8
const HATCH := 16
const MOVING := 32
const ADVISED := 64
const SILENT := 128
const MOST_DAMAGE := 4000
const MOST_PEOPLE := 400
## Metres between two rooms that no longer hang together.
const APART := 4.0
const WELL := Color("fff3c4")
const NO_AIR := Color("ff3b3b")
const TANKS := {"fuel": Color("d8902a"), "water": Color("2f7fe0"), "oxygen": Color("7fe0c8")}

var ship: Node3D
## As the sensors say; empty outside the game, then the picture shows what is true.
var sensed := PackedFloat32Array()
var rooms := PackedFloat32Array()
var cameras := PackedFloat32Array()
## Four numbers per room, see "wounded" in protocol/messages.txt.
var wounded := PackedFloat32Array()
## Five numbers per room, see "teams" in protocol/messages.txt.
var teams := PackedFloat32Array()
var chosen := -1
var over := -1
var advised := PackedInt32Array()
## Which way is up for this ship.
var up := Vector3.UP
## Which way the bow points.
var ahead := Vector3.ZERO

## 0 draws the rooms where they really are, 1 as a straight plan.
var straight := 0.0
## How the ship lies now: along, up, across.
var frame := Basis.IDENTITY
## Where the middle of the plan lies.
var centre := Vector3.ZERO

var _boxes := MultiMeshInstance3D.new()
var _crowd := MultiMeshInstance3D.new()
var _material := ShaderMaterial.new()
var _harm := MultiMeshInstance3D.new()
## What is broken: kind, room, the room behind, its place in the box of the room, how wide.
var damaged := []
## Where the ship is. It moves exactly as the plan does, also while the real ship turns and bends.
var heart := Vector3.ZERO
## Everything but pipes and cables steps back.
var quiet := false
var clock_now := 0.0
var _list := []
## Per room eight corner numbers, and how long its sides were when built.
var _corners := {}
var _sides := {}
var _now := {}
var _old := {}
var _shown := {}
## As built, and as they really are in this picture.
var _built := {}
var _real := {}
## The same rooms as straight boxes.
var _tidy := {}
var _built_middle := Vector3.ZERO
## Rooms side by side: [room, room, place in the first, place in the second].
var _doors := []
## Per room how far its part stands aside, and how far it should.
var _aside := {}
var _aside_goal := {}
## Rooms that broke off from the largest part.
var broken := {}
## Per object of the ship the room it was built in, or -1.
var _thing_rooms := PackedInt32Array()
## Per person: room, place in the room, how far the picture still is from there, has air.
var _people := []
var _seen := false


func setup(from: Node3D) -> void:
	ship = from
	_list = ship.boxes.keys()
	_material.shader = preload("res://ships/inside.gdshader")
	var cube := BoxMesh.new()
	cube.material = _material
	_boxes.multimesh = _many(cube, _list.size(), true)
	var body := CapsuleMesh.new()
	body.radius = 0.55
	body.height = 2.6
	body.radial_segments = 8
	body.rings = 2
	var paint := StandardMaterial3D.new()
	paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	paint.vertex_color_use_as_albedo = true
	body.material = paint
	_crowd.multimesh = _many(body, MOST_PEOPLE, false)
	_crowd.multimesh.visible_instance_count = 0
	var sheet := QuadMesh.new()
	var torn := ShaderMaterial.new()
	torn.shader = preload("res://ships/damage.gdshader")
	torn.render_priority = 2
	sheet.material = torn
	_harm.multimesh = _many(sheet, MOST_DAMAGE, true)
	_harm.multimesh.visible_instance_count = 0
	for m in [_boxes, _crowd, _harm]:
		m.custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
		m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(m)
	_find_corners()


func _many(mesh: Mesh, count: int, custom: bool) -> MultiMesh:
	var m := MultiMesh.new()
	m.transform_format = MultiMesh.TRANSFORM_3D
	m.use_colors = true
	m.use_custom_data = custom
	m.mesh = mesh
	m.instance_count = count
	return m


## The eight outermost corners of the metal around every room.
func _find_corners() -> void:
	var mine := {}
	for r in _list:
		mine[r] = {}
	var homes: PackedVector3Array = ship.homes()
	var looks: PackedInt32Array = ship.looks()
	var plates: PackedInt32Array = ship.plates()
	for i in plates.size() / 4:
		if looks[i * 4 + 1] == 3:
			continue
		for side in [2, 3]:
			var r := looks[i * 4 + side]
			if mine.has(r):
				for k in 4:
					mine[r][plates[i * 4 + k]] = true
	for r in _list:
		if mine[r].is_empty():
			continue
		var low := Vector3.INF
		var high := -Vector3.INF
		for j in mine[r]:
			low = low.min(homes[j])
			high = high.max(homes[j])
		var half := (high - low).max(Vector3.ONE * 0.1) * 0.5
		var out := PackedInt32Array()
		for n in 8:
			var way := Vector3(1 if n & 1 else -1, 1 if n & 2 else -1, 1 if n & 4 else -1)
			var best := -INF
			var which := 0
			for j in mine[r]:
				var d: Vector3 = (homes[j] - (low + high) * 0.5) / half
				var far := -(d - way).length_squared()
				if far > best:
					best = far
					which = j
			out.append(which)
		_corners[r] = out
		var c := []
		for n in 8:
			c.append(homes[out[n]])
		_now[r] = _fit(c, Vector3.ZERO, Transform3D(Basis.from_scale(high - low), (low + high) * 0.5))
		_sides[r] = Vector3(_now[r].basis.x.length(), _now[r].basis.y.length(), _now[r].basis.z.length())
	_built = _now.duplicate()
	_find_tidy()
	var low := Vector3.INF
	var high := -Vector3.INF
	for r in _built:
		low = low.min(_built[r].origin - _sides[r] * 0.5)
		high = high.max(_built[r].origin + _sides[r] * 0.5)
		_aside[r] = Vector3.ZERO
		_aside_goal[r] = Vector3.ZERO
	_built_middle = (low + high) * 0.5
	var all := _built.keys()
	for i in all.size():
		for k in range(i + 1, all.size()):
			_find_door(all[i], all[k])


## The plan is made of straight boxes, also where the real hull narrows. Squares
## and decks become metres with the line that fits all rooms best.
func _find_tidy() -> void:
	var step := Vector3.ZERO
	var start := Vector3.ZERO
	for k in 3:
		var n := 0.0
		var sum := Vector2.ZERO
		var both := 0.0
		var square := 0.0
		for r in _built:
			var x: float = ship.boxes[r][0][k]
			var y: float = _built[r].origin[k]
			n += 1.0
			sum += Vector2(x, y)
			both += x * y
			square += x * x
		step[k] = (n * both - sum.x * sum.y) / maxf(n * square - sum.x * sum.x, 1e-6)
		start[k] = (sum.y - step[k] * sum.x) / n
	for r in _built:
		_tidy[r] = Transform3D(Basis.from_scale(ship.boxes[r][1] * step), start + ship.boxes[r][0] * step)


## The middle of the wall or floor that two rooms share.
func _find_door(a: int, b: int) -> void:
	var half_a: Vector3 = _sides[a] * 0.5
	var half_b: Vector3 = _sides[b] * 0.5
	var low: Vector3 = (_built[a].origin - half_a).max(_built[b].origin - half_b)
	var high: Vector3 = (_built[a].origin + half_a).min(_built[b].origin + half_b)
	var wide := 0
	for k in 3:
		if high[k] - low[k] < -0.6:
			return
		wide += 1 if high[k] - low[k] > 1.0 else 0
	if wide == 2:
		var at := (low + high) * 0.5
		_doors.append([a, b, _built[a].affine_inverse() * at, _built[b].affine_inverse() * at])


## Which rooms still hang together, and how far aside the others are drawn.
func _find_parts() -> void:
	var part := {}
	for r in _now:
		part[r] = r
	var root := func(r: int) -> int:
		while part[r] != r:
			r = part[r]
		return r
	for d in _doors:
		if (_now[d[0]] * d[2]).distance_to(_now[d[1]] * d[3]) < APART:
			part[root.call(d[0])] = root.call(d[1])
	var sum := {}
	var room_in := {}
	for r in _now:
		var p: int = root.call(r)
		var v: float = _sides[r].x * _sides[r].y * _sides[r].z
		sum[p] = sum.get(p, Vector3.ZERO) + _built[r].origin * v
		room_in[p] = room_in.get(p, 0.0) + v
	var main := -1
	for p in room_in:
		if main < 0 or room_in[p] > room_in[main]:
			main = p
	broken.clear()
	for r in _now:
		var p: int = root.call(r)
		_aside_goal[r] = Vector3.ZERO
		if p != main:
			broken[r] = true
			_aside_goal[r] = (sum[p] / room_in[p] - sum[main] / room_in[main]) * Vector3(0.25, 0.12, 0.25)


## The box that lies best through eight corners. Sides that are torn apart do not count.
func _fit(c: Array, sides: Vector3, last: Transform3D) -> Transform3D:
	var axes := [last.basis.x, last.basis.y, last.basis.z]
	var good := [0, 0, 0, 0, 0, 0, 0, 0]
	for a in 3:
		var bit := 1 << a
		var sum := Vector3.ZERO
		var n := 0
		for k in 8:
			if k & bit:
				continue
			var d: Vector3 = c[k | bit] - c[k]
			var long := d.length()
			if sides == Vector3.ZERO or (long > sides[a] * 0.35 and long < sides[a] * 1.5):
				sum += d
				n += 1
				good[k] += 1
				good[k | bit] += 1
		if n > 0:
			axes[a] = sum / n
	var middle := Vector3.ZERO
	var total := 0
	for k in 8:
		if good[k] >= 2:
			middle += c[k] - axes[0] * (0.5 if k & 1 else -0.5) - axes[1] * (0.5 if k & 2 else -0.5) - axes[2] * (0.5 if k & 4 else -0.5)
			total += 1
	return Transform3D(Basis(axes[0], axes[1], axes[2]), middle / total if total > 0 else last.origin)


## New corners have come from the simulation.
func move(raw: PackedByteArray) -> void:
	_old = _now
	_now = {}
	var high := Vector3.ZERO
	var long := Vector3.ZERO
	for r in _corners:
		var c := []
		for j in _corners[r]:
			c.append(Vector3(raw.decode_float(j * 12), raw.decode_float(j * 12 + 4), raw.decode_float(j * 12 + 8)))
		_now[r] = _fit(c, _sides[r], _old[r])
		high += _now[r].basis.y.normalized()
		long += _now[r].basis.x
	if high.length() > 0.1:
		up = high.normalized()
	if long.length() > 0.1:
		ahead = long.normalized()
	_find_parts()
	# The plan lies so that it fits the real rooms best. A few corners instead would
	# change places while the ship turns, and everything around it would shake.
	var way := _level(_now)
	var sum := Vector3.ZERO
	var many := 0
	for r in _now:
		if not broken.has(r):
			sum += _now[r].origin - way * (_built[r].origin - _built_middle)
			many += 1
	heart = sum / maxf(many, 1.0)


## Ten numbers about a room that has a camera, see "cameras" in protocol/messages.txt.
func camera(r: int) -> PackedFloat32Array:
	return cameras.slice(r * 10, r * 10 + 10)


## People who bleed, others who need a bed, free beds (-1: has none) and whether medics are sent there.
func hurt(r: int) -> PackedInt32Array:
	if wounded.size() < r * 4 + 4:
		return PackedInt32Array([0, 0, -1, 0])
	return PackedInt32Array([int(wounded[r * 4]), int(wounded[r * 4 + 1]), int(wounded[r * 4 + 2]), int(wounded[r * 4 + 3])])


## Flags of what is switched or can be ordered there, see "teams" in protocol/messages.txt.
func work(r: int) -> int:
	return int(teams[r * 5 + 4]) if teams.size() > r * 5 + 4 else 0


## What the crew does about this room by itself, in words.
func crew_work(r: int) -> String:
	if teams.size() < r * 5 + 5:
		return ""
	var knows := PackedStringArray()
	var not_yet := PackedStringArray()
	for t in 4:
		var who: String = ["medics", "fire crews", "damage control", "engineers"][t]
		if teams[r * 5 + t] > 1.5:
			knows.append(who)
		elif teams[r * 5 + t] > 0.5:
			not_yet.append(who)
	var out := PackedStringArray()
	if not knows.is_empty():
		out.append("%s know of it" % ", ".join(knows))
	if not not_yet.is_empty():
		out.append("[color=#ffb347]%s: not heard yet[/color]" % ", ".join(not_yet))
	return ". ".join(out)


## Everybody on the ship who bleeds or needs a bed, as far as anybody knows.
func all_hurt() -> int:
	var n := 0
	for r in wounded.size() / 4:
		n += int(wounded[r * 4]) + int(wounded[r * 4 + 1])
	return n


## What the sources contradict each other about.
func doubt(r: int) -> int:
	return int(cameras[r * 10 + 9]) if cameras.size() > r * 10 + 9 else 0


func flags(r: int) -> int:
	return int(rooms[r * 3 + 2]) if rooms.size() > r * 3 + 2 else 0


func dark(r: int) -> bool:
	if ship.tanks[r]:
		return false
	if rooms.size() > r * 3 + 2:
		return flags(r) & 16 == 0
	return ship.values.size() > r * 8 + 7 and ship.values[r * 8 + 5] < 0.5


## Pressure (1 is normal), kelvin, megawatt of fire, and whether the sensors are silent.
func state(r: int) -> Array:
	if sensed.size() > r * 6 + 5:
		# A camera that sees well knows better whether it burns.
		var fire := cameras[r * 10 + 8] if cameras.size() > r * 10 + 9 and cameras[r * 10] == 1.0 else sensed[r * 6 + 2]
		return [sensed[r * 6], sensed[r * 6 + 1], fire, sensed[r * 6 + 5] > 0.5]
	if ship.values.size() > r * 8 + 7:
		return [ship.values[r * 8], ship.values[r * 8 + 2], ship.values[r * 8 + 3], false]
	return [1.0, 293.0, 0.0, false]


func people(r: int) -> int:
	return int(rooms[r * 3]) + int(rooms[r * 3 + 1]) if rooms.size() > r * 3 + 1 else 0


func _colour(r: int, s: Array) -> Color:
	if ship.tanks[r]:
		return TANKS.get(ship.kinds[r], Color("7f8f99")).darkened(0.25)
	if s[3]:
		return Color("565a66")
	var air := clampf(s[0], 0.0, 1.0)
	if s[0] > 1.6:
		return Color("e0b93a")
	# Good air is blue, thin air turns red, no air is nearly black.
	if air > 0.6:
		return Color("c2455a").lerp(Color("3f9ccc"), (air - 0.6) / 0.4)
	return Color("2a1218").lerp(Color("c2455a"), air / 0.6)


## Share of the height of a room that is drawn, so that one can look between the decks.
func height(r: int) -> float:
	var decks: float = ship.boxes[r][1].y
	return (decks - 1.0 + 0.5) / decks


## How the ship lies, from its rooms that still hold together.
func _level(at: Dictionary) -> Basis:
	var x := Vector3.ZERO
	var y := Vector3.ZERO
	for r in at:
		if not broken.has(r):
			x += at[r].basis.x
			y += at[r].basis.y.normalized()
	if x.length() > 0.1 and y.length() > 0.1:
		x = x.normalized()
		y = (y - x * y.dot(x)).normalized()
		if y.length() > 0.5:
			return Basis(x, y, x.cross(y))
	return frame


## Works out how the ship lies in this picture. Call it before the rest.
func lie(slide: float, middle: Vector3) -> void:
	centre = middle
	for r in _now:
		var a: Transform3D = _old.get(r, _now[r])
		var b: Transform3D = _now[r]
		_real[r] = Transform3D(Basis(a.basis.x.lerp(b.basis.x, slide), a.basis.y.lerp(b.basis.y, slide), a.basis.z.lerp(b.basis.z, slide)), a.origin.lerp(b.origin, slide))
	frame = _level(_real)


## Where the real ship lies as seen from the plan. This has to stay the same while it flies.
func slip() -> Vector3:
	var sum := Vector3.ZERO
	var many := 0
	for r in _real:
		if not broken.has(r):
			sum += frame.transposed() * (_real[r].origin - centre) - (_built[r].origin - _built_middle)
			many += 1
	return sum / maxf(many, 1.0)


func _plan(r: int) -> Transform3D:
	return Transform3D(frame, centre) * Transform3D(Basis.IDENTITY, _aside[r] - _built_middle) * _tidy[r]


## From a place where something really is to where the picture shows it.
func moved(r: int, at: Vector3) -> Vector3:
	if straight <= 0.0 or not _real.has(r) or not _shown.has(r) or absf(_real[r].basis.determinant()) < 0.01:
		return at
	return _shown[r] * (_real[r].affine_inverse() * at).clamp(Vector3.ONE * -0.5, Vector3.ONE * 0.5)


## The same for something that stands on the floor.
func stand(r: int, at: Vector3) -> Vector3:
	var true_at := moved(r, at)
	if straight <= 0.0 or not _shown.has(r):
		return true_at
	var p: Vector3 = _shown[r].affine_inverse() * true_at
	p.y = lerpf(p.y, -0.5 + 0.14 / ship.boxes[r][1].y, straight)
	return _shown[r] * p


## How far the worst room is from a straight, level box as drawn: 0 is perfect.
func skewed(world: Transform3D) -> float:
	var worst := 0.0
	for r in _shown:
		var b: Basis = (world * _shown[r]).basis
		var x := b.x.normalized()
		var y := b.y.normalized()
		var z := b.z.normalized()
		worst = maxf(worst, maxf(maxf(absf(x.dot(y)), absf(y.dot(z))), maxf(absf(x.dot(z)), 1.0 - y.dot(frame.y))))
	return worst


## The real room around a place, or -1.
func room_around(at: Vector3) -> int:
	for r in _real:
		if absf(_real[r].basis.determinant()) > 0.01:
			var p: Vector3 = (_real[r].affine_inverse() * at).abs()
			if p.x < 0.55 and p.y < 0.55 and p.z < 0.55:
				return r
	return -1


## Tells the objects in which room each was built.
func stow(raw: PackedByteArray) -> void:
	_thing_rooms.resize(raw.size() / 12)
	for i in _thing_rooms.size():
		var at := Vector3(raw.decode_float(i * 12), raw.decode_float(i * 12 + 4), raw.decode_float(i * 12 + 8))
		_thing_rooms[i] = -1
		for r in _built:
			var p: Vector3 = (_built[r].affine_inverse() * at).abs()
			if p.x < 0.52 and p.y < 0.52 and p.z < 0.52:
				_thing_rooms[i] = r
	ship.things.rooms(_thing_rooms)


## Where object `i` is drawn; far away when the plan leaves it out.
func thing(i: int, at: Vector3) -> Vector3:
	if straight <= 0.0:
		return at
	if i >= _thing_rooms.size() or _thing_rooms[i] < 0:
		return Vector3.INF
	return moved(_thing_rooms[i], at)


func draw_at(eye: Vector3, clock: float, stretch: float) -> void:
	clock_now = clock
	_material.set_shader_parameter("clock", clock)
	_material.set_shader_parameter("quiet", 1.0 if quiet else 0.0)
	_crowd.visible = not quiet
	var far := []
	for r in _corners:
		var t: Transform3D = _real[r]
		if straight > 0.0:
			_aside[r] = _aside[r].lerp(_aside_goal[r], 0.08)
			var p := _plan(r)
			t = Transform3D(Basis(t.basis.x.lerp(p.basis.x, straight), t.basis.y.lerp(p.basis.y, straight), t.basis.z.lerp(p.basis.z, straight)), t.origin.lerp(p.origin, straight))
		_shown[r] = t
		# Deck by deck, seen from above the lowest first; on a deck the farthest first.
		var box: Array = ship.boxes[r]
		var above := (eye - t.origin).dot(frame.y) > 0.0
		far.append([roundf(box[0].y - box[1].y * 0.5) * (1.0 if above else -1.0) * 10000.0 - eye.distance_to(t.origin), r])
	far.sort_custom(func(a, b): return a[0] < b[0])
	var many := _boxes.multimesh
	many.visible_instance_count = far.size()
	for i in far.size():
		var r: int = far[i][1]
		var s := state(r)
		var f := flags(r)
		var look := 0
		look |= CHOSEN if r == chosen else 0
		look |= OVER if r == over else 0
		look |= SHUT if f & 1 else 0
		look |= DARK if dark(r) else 0
		look |= HATCH if f & 2 else 0
		look |= MOVING if f & 32 else 0
		look |= ADVISED if r in advised else 0
		look |= SILENT if s[3] else 0
		var full := 0.0
		if ship.tanks[r] and ship.values.size() > r * 8 + 7:
			full = ship.values[r * 8 + 6]
		many.set_instance_transform(i, _shown[r])
		many.set_instance_color(i, _colour(r, s))
		many.set_instance_custom_data(i, Color(clampf(s[2] / 15.0, 0.25, 1.0) if s[2] > 0.5 and not s[3] else 0.0, look, height(r), full))
	ship.things.follow(_real, _shown, straight)
	_draw_people(stretch)
	_draw_damage()


func hide_all() -> void:
	visible = false
	_seen = false


## Share along, up and across a room (0 to 1) to a place in the world.
func place(r: int, at: Vector3) -> Vector3:
	var t: Transform3D = _shown.get(r, _now.get(r, Transform3D.IDENTITY))
	return t * (at - Vector3.ONE * 0.5)


## Just above the floor in the middle of a room's ceiling line, for signs.
func top(r: int) -> Vector3:
	return place(r, Vector3(0.5, height(r), 0.5))


func has(r: int) -> bool:
	return _now.has(r)


## Somebody who leaves a room walks to the nearest room where somebody arrives.
func count_people() -> void:
	var wanted := {}
	for r in _corners:
		if rooms.size() > r * 3 + 1 and not ship.tanks[r]:
			wanted[r] = [int(rooms[r * 3]), int(rooms[r * 3 + 1])]
	var spare := []
	var inside := {}
	for p in _people:
		var n: int = inside.get(p.room, 0)
		if wanted.has(p.room) and n < wanted[p.room][0] + wanted[p.room][1]:
			inside[p.room] = n + 1
		else:
			spare.append(p)
	for r in wanted:
		for n in range(inside.get(r, 0), wanted[r][0] + wanted[r][1]):
			var goal := place(r, Vector3(0.5, 0.0, 0.5))
			if spare.is_empty():
				_people.append({room = r, off = Vector3.ZERO, well = true, spot = Vector3.ZERO, at = goal, fresh = true})
				continue
			var best: Dictionary = spare[0]
			for p in spare:
				if p.at.distance_squared_to(goal) < best.at.distance_squared_to(goal):
					best = p
			spare.erase(best)
			best.room = r
	for p in spare:
		_people.erase(p)
	var number := {}
	for p in _people:
		var n: int = number.get(p.room, 0)
		number[p.room] = n + 1
		var all: int = wanted[p.room][0] + wanted[p.room][1]
		var beside := maxi(1, ceili(sqrt(all * 1.6)))
		var lines := ceili(all / float(beside))
		p.spot = Vector3((n % beside + 0.5) / beside, 0.0, (floorf(n / float(beside)) + 0.5) / lines)
		p.well = n < wanted[p.room][0]
		p.off = Vector3.ZERO if p.get("fresh", false) else p.at - place(p.room, p.spot)
		p.fresh = false


func _draw_people(stretch: float) -> void:
	var many := _crowd.multimesh
	var count := mini(_people.size(), MOST_PEOPLE)
	many.visible_instance_count = count
	var upright := Basis(Quaternion(Vector3.UP, frame.y)) * Basis.from_scale(Vector3(1.0, 1.0 / stretch, 1.0))
	for i in count:
		var p: Dictionary = _people[i]
		# After a while unseen everybody simply stands in place.
		p.off = p.off * 0.93 if _seen else Vector3.ZERO
		p.at = place(p.room, p.spot) + p.off
		many.set_instance_transform(i, Transform3D(upright, p.at + frame.y * 1.4 / stretch))
		many.set_instance_color(i, WELL if p.well else NO_AIR)
	_seen = true


## The first room a line of sight meets, or -1.
func pick(from: Vector3, way: Vector3) -> int:
	var best := INF
	var which := -1
	for r in _shown:
		var back: Transform3D = _shown[r].affine_inverse()
		var a := back * from
		var d := back.basis * way
		var high := height(r) - 0.5
		var near := -INF
		var far := INF
		for k in 3:
			var top_k := high if k == 1 else 0.5
			if absf(d[k]) < 1e-9:
				if a[k] < -0.5 or a[k] > top_k:
					far = -INF
				continue
			var t1 := (-0.5 - a[k]) / d[k]
			var t2 := (top_k - a[k]) / d[k]
			near = maxf(near, minf(t1, t2))
			far = minf(far, maxf(t1, t2))
		if near <= far and far > 0.0 and near < best:
			best = near
			which = r
	return which


## Where a point of the pipes (squares from the stern, decks, squares across)
## lies: its room, and the place in that room.
func locate(p: Vector3) -> Array:
	var best := INF
	var which := -1
	for r in _corners:
		var b: Array = ship.boxes[r]
		var d: float = ((p - b[0]).abs() - b[1] * 0.5).max(Vector3.ZERO).length()
		if d < best:
			best = d
			which = r
	if which < 0:
		return [-1, Vector3.ZERO]
	var box: Array = ship.boxes[which]
	var at: Vector3 = (p - box[0]) / box[1] + Vector3.ONE * 0.5
	return [which, Vector3(at.x, clampf(at.y, 0.0, 1.0) * height(which), at.z)]


## A door or hatch in the plan: the four corners of its frame. `faces`: 0 along the ship, 1 up, 2 across.
## A hatch is drawn in the outer wall of the plan, which is straighter than the real hull.
func opening(r: int, p: Vector3, faces: int, hatch: bool) -> PackedVector3Array:
	var box: Array = ship.boxes[r]
	var at: Vector3 = ((p - box[0]) / box[1] + Vector3.ONE * 0.5).clamp(Vector3.ZERO, Vector3.ONE)
	if hatch:
		at[faces] = roundf(at[faces])
	var half: Vector3 = Vector3.ONE * 0.42 / box[1]
	var out := PackedVector3Array()
	if faces == 1:
		for k in [[-1, -1], [1, -1], [1, 1], [-1, 1]]:
			out.append(place(r, Vector3(at.x + half.x * k[0], roundf(at.y) * height(r), at.z + half.z * k[1])))
		return out
	# It stands on the floor of its own deck, as high as the walls are drawn.
	var low: float = floorf(at.y * box[1].y * 0.999) / box[1].y
	var high: float = low + 0.46 / box[1].y
	for k in [[-1, low], [1, low], [1, high], [-1, high]]:
		out.append(place(r, Vector3(at.x + (half.x * k[0] if faces == 2 else 0.0), k[1], at.z + (half.z * k[0] if faces == 0 else 0.0))))
	return out


## Where a docked pod hangs in the plan, and the way it points: on the outer wall, at the height of its room.
func berth(r: int, p: Vector3) -> Array:
	var box: Array = ship.boxes[r]
	var at: Vector3 = ((p - box[0]) / box[1] + Vector3.ONE * 0.5).clamp(Vector3.ZERO, Vector3.ONE)
	var side := 1.0 if p.z > box[0].z else -1.0
	var wall := place(r, Vector3(at.x, (floorf(at.y * box[1].y * 0.999) + 0.3) / box[1].y, 0.5 + side * 0.5))
	# In the first picture of a game no room has been drawn yet.
	var lies: Transform3D = _shown.get(r, _now.get(r, Transform3D.IDENTITY))
	var way: Vector3 = lies.basis.z.normalized() * side
	return [wall + way * 1.3, way]


## Eight numbers for each place, see "damage" in protocol/messages.txt.
func damage(list: PackedFloat32Array) -> void:
	damaged.clear()
	var torn := {}
	for i in range(0, list.size(), 8):
		if list[i] < 0.5:
			torn[_cell(int(list[i + 1]), int(list[i + 6]), Vector3(list[i + 3], list[i + 4], list[i + 5]))] = true
	for i in range(0, list.size(), 8):
		var kind := int(list[i])
		var r := int(list[i + 1])
		if not ship.boxes.has(r) or damaged.size() >= MOST_DAMAGE:
			continue
		var faces := int(list[i + 6])
		var at := Vector3(list[i + 3], list[i + 4], list[i + 5])
		var wide := list[i + 7]
		var space := list[i + 2] < 0.0
		var sides := 0
		if kind == 0:
			var along := Vector3(0, 0, wide) if faces == 0 else Vector3(wide, 0, 0)
			var up := Vector3(0, 0, wide) if faces == 1 else Vector3(0, wide, 0)
			var n := 0
			for d in [-along, along, -up, up]:
				if torn.has(_cell(r, faces, at + d)):
					sides |= 1 << n
				n += 1
		damaged.append({kind = kind, room = r, behind = int(list[i + 2]), wide = wide, sides = sides, lies = _patch(r, faces, at, wide, kind == 1 or kind == 2, space)})


func _cell(r: int, faces: int, at: Vector3) -> Array:
	return [r, faces, Vector3i((at * 2.0).round())]


## A piece of wall, deck or hull in the box of its room, as the plan draws it.
func _patch(r: int, faces: int, p: Vector3, wide: float, hole: bool, space: bool) -> Transform3D:
	var box: Array = ship.boxes[r]
	var at: Vector3 = ((p - box[0]) / box[1] + Vector3.ONE * 0.5).clamp(Vector3.ZERO, Vector3.ONE)
	# The plan is straighter than the real hull.
	if space and faces != 1 and absf(at[faces] - roundf(at[faces])) * box[1][faces] < 1.6:
		at[faces] = roundf(at[faces])
	# A small hole would be too small to see. Holes come in metres: a square has 2, a deck 3.
	var size: Vector3 = Vector3.ONE * wide / box[1]
	if hole:
		size = Vector3(maxf(wide, 0.35), maxf(wide, 0.35) / 1.5, maxf(wide, 0.35)) / box[1]
	var top := height(r)
	if faces == 1:
		at.y = roundf(at.y) * top
	else:
		# Walls are drawn lower than they are: what lies above that moves to their edge.
		var thin := minf(size.y, 0.14 / box[1].y if not hole else size.y)
		var low := clampf(at.y - size.y * 0.5, 0.0, maxf(top - thin, 0.0))
		var high := clampf(at.y + size.y * 0.5, low + thin, maxf(top, low + thin))
		at.y = (low + high) * 0.5
		size.y = high - low
	at -= Vector3.ONE * 0.5
	match faces:
		0: return Transform3D(Basis(Vector3(0, 0, size.z), Vector3(0, size.y, 0), Vector3(0.001, 0, 0)), at)
		1: return Transform3D(Basis(Vector3(size.x, 0, 0), Vector3(0, 0, size.z), Vector3(0, 0.001, 0)), at)
	return Transform3D(Basis(Vector3(size.x, 0, 0), Vector3(0, size.y, 0), Vector3(0, 0, 0.001)), at)


func _draw_damage() -> void:
	var many := _harm.multimesh
	many.visible_instance_count = damaged.size()
	for i in damaged.size():
		var d: Dictionary = damaged[i]
		many.set_instance_transform(i, _shown[d.room] * d.lies if _shown.has(d.room) else Transform3D(Basis.from_scale(Vector3.ZERO), Vector3.ZERO))
		many.set_instance_color(i, Color.WHITE)
		many.set_instance_custom_data(i, Color(d.kind, d.sides, i % 17, 1.0 if d.behind < 0 else 0.0))


## The person whose picture is closest to a place on the screen: [room, place, has air], or nothing.
func person_at(screen: Callable, at: Vector2) -> Array:
	var best := 8.0
	var found := []
	for i in mini(_people.size(), MOST_PEOPLE):
		var p: Dictionary = _people[i]
		var far: float = screen.call(p.at + frame.y * 0.4).distance_to(at)
		if far < best:
			best = far
			found = [p.room, p.at + frame.y * 0.4, p.well]
	return found
