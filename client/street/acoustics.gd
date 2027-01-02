extends Node3D
## How sound travels: what stands in between makes it dull, a hole lets it through, and
## walls send it back. The work is done by Steam Audio, in an addon that
## tools/get_audio.sh downloads. Without the addon everything sounds as it always did.
## The shapes are the real ones that are drawn, holes and all.

const Soup := preload("res://street/soup.gd")
const AT := "res://addons/nexus_resonance/"
## The shapes are gathered in cubes of this size (metres), and only the cube that was hit
## is looked at again. Many cubes together are one shape for the library, because it looks
## through all shapes for every ray.
const CELL := 0.8
const CHUNK := 5
## Shapes put together again: at most one in this many milliseconds, so that a long
## burst does not fill the pictures with work.
const PAUSE := 80
## More than this waiting: a whole scene, so without a pause.
const MANY := 30
## Bricks that are nearer than this touch each other, and rows whose ends differ by less
## than half a brick belong to one sheet (metres).
const JOINT := 0.015
const TOOTH := 0.16
## How much louder than real the echo is (dB).
const ECHO := 4.0
## Smaller splinters than this are left out of the sound (square metres, twice the area).
const SPLINTER := 1e-3
const MOST_FACES := 40
## Smaller things than this do not stop any sound (metres).
const SMALL := 0.15
## Words in the name of a material -> the library's material.
## Few kinds, so that there are few shapes.
const LIKE := {oak = "wood", wood = "wood", chipboard = "wood", glass = "glass", steel = "metal", iron = "metal", aluminium = "metal",
	brick = "brick", mortar = "brick", plasterboard = "wood", cloth = "fabric", foam = "fabric", wool = "fabric", carpet = "fabric",
	plastic = "wood", rubber = "wood"}
## OFF: as before. SPEAKERS: walls and echoes. HEADPHONES: also above, below and behind.
enum {OFF, SPEAKERS, HEADPHONES}

var mode := OFF
var solids: Node3D
## Milliseconds spent in the last picture.
var spent := 0.0
var most_spent := 0.0

var _runtime: Node
var _listener: Node
var _cells := {}          # [cube, kind] -> {id -> triangles, or the two big sides of a brick}
var _flat := {}           # [cube, kind] -> triangles, as few as possible
var _nodes := {}          # [big cube, kind] -> node
var _members := {}        # [big cube, kind] -> {[cube, kind] -> true}
var _home := {}           # id -> [cube, kind]
var _dirty := {}          # [big cube, kind] -> {[cube, kind] -> true}
var _next := 0
var _work := -1
var _working: Variant = null
var _done := PackedVector3Array()
var _fresh := {}
var _stuffs := {}


static func there() -> bool:
	return ClassDB.class_exists("ResonanceRuntime") and ResourceLoader.exists(AT + "scripts/resonance_runtime_config.gd")


## Starts the library. Takes a moment, so it waits until somebody wants it.
func start(ear: Camera3D) -> void:
	var c: Resource = load(AT + "scripts/resonance_runtime_config.gd").create_default()
	c.bus = &"World"
	c.direct_speaker_channels = 2
	# Rays that are thrown from the ear, again and again: how big and how hard is this
	# place? The echo is made exactly, but only once, at the ear, for all sounds together.
	c.reflection_type = 0
	c.realtime_rays = 512
	c.realtime_bounces = 8
	c.realtime_simulation_duration = 1.0
	c.reflections_sim_interval = 0.15
	c.direct_sim_interval = 0.05
	c.simulation_cpu_cores_percent = 0.12
	# Only the first two faces count. In real life sound also bends round corners and over
	# roofs, which is not worked out here, so a whole house must not swallow everything.
	c.max_transmission_surfaces = 2
	c.max_simulation_sources = 100
	# The library's own way to follow rays. The quicker one (Embree) crashes on our shapes.
	c.scene_type = 0
	c.dynamic_scene_commit_min_interval = 0.05
	_runtime = ClassDB.instantiate("ResonanceRuntime")
	_runtime.runtime = c
	add_child(_runtime)
	_listener = ClassDB.instantiate("ResonanceListener")
	_listener.apply_reverb = true
	ear.add_child(_listener)


func _ground() -> void:
	var s := 400.0
	var p := PackedVector3Array([Vector3(-s, 0, -s), Vector3(s, 0, s), Vector3(s, 0, -s), Vector3(-s, 0, -s), Vector3(-s, 0, s), Vector3(s, 0, s)])
	_give("ground", "concrete", p)


## How one kind of sound is treated. near: as loud as it gets up to here (metres).
func manner(near: float) -> Resource:
	var c: Resource = load(AT + "scripts/resonance_player_config.gd").create_default()
	c.min_distance = near
	c.max_distance = 200.0
	c.source_radius = 0.6
	c.occlusion_samples = 12
	c.direct_binaural_override = int(mode == HEADPHONES)
	c.reverb_binaural_override = int(mode == HEADPHONES)
	c.bus_override = 0
	c.bus_name = &"World"
	return c


## Switched off it costs nothing more.
func use(how: int) -> void:
	mode = how
	for n in [_runtime, _listener]:
		n.process_mode = PROCESS_MODE_DISABLED if mode == OFF else PROCESS_MODE_INHERIT


## One that plays from a place, through the library.
func player(near: float) -> AudioStreamPlayer3D:
	var p: AudioStreamPlayer3D = ClassDB.instantiate("ResonancePlayer")
	p.player_config = manner(near)
	return p


## What the library says about this sound now: how much of it is seen from the ear, and
## how much of the low, middle and high tones comes through what is in between.
static func heard(p: AudioStreamPlayer3D) -> Dictionary:
	return p.get_outputs() if p.has_method("get_outputs") else {}


func clear() -> void:
	_rest()
	for n in _nodes:
		if n is Array:
			_nodes[n].queue_free()
	for d in [_cells, _flat, _members, _home, _dirty, _stuffs]:
		d.clear()
	_nodes = {"ground": _nodes["ground"]} if _nodes.has("ground") else {}


## Everything there is, once. It becomes part of the sound in the next pictures.
func build() -> void:
	for id in solids.solids:
		touch(id)


## This one looks different now, or is somewhere else.
func touch(id: int) -> void:
	var now: Variant = null
	var shape: Variant = _shape(id)
	if shape != null:
		var at: Vector3 = shape[0] if shape is PackedVector3Array else shape.at
		now = [Vector3i((at / CELL).floor()), _kind(solids.stuff_of(id))]
	var old: Variant = _home.get(id)
	if old != null and old != now:
		_cells[old].erase(id)
		_soil(old)
	if now == null:
		_home.erase(id)
		return
	_home[id] = now
	_cells.get_or_add(now, {})[id] = shape
	_soil(now)


func _soil(cell: Array) -> void:
	var big := [Vector3i((Vector3(cell[0]) / CHUNK).floor()), cell[1]]
	_members.get_or_add(big, {})[cell] = true
	_dirty.get_or_add(big, {})[cell] = true


## Its triangles, or for a whole brick in a wall only where its two big sides are.
func _shape(id: int) -> Variant:
	var s: Dictionary = solids.solids[id]
	if s.person:
		return null
	var body: Dictionary = solids.body_of(id)
	if not body.is_empty() and not body.asleep:
		return null
	var form: Dictionary = solids.form_of(id)
	if not form.has("box"):
		var box := AABB(form.points[0], Vector3.ZERO)
		for p in form.points:
			box = box.expand(p)
		form.box = box
		form.brick = _stuff(id) in ["mortar", "red brick", "silicate brick"]
	if form.box.get_longest_axis_size() < SMALL and not form.brick:
		return null
	var points: PackedVector3Array
	if form.brick and not s.has("hurt") and body.is_empty():
		var size: Vector3 = form.box.size
		if maxf(size.x, size.z) > 1.5 * minf(size.x, size.z):
			# Across the wall is the way that is 12 centimetres, whatever the other one is.
			var across := 0 if absf(size.x - 0.12) < absf(size.z - 0.12) else 2
			return {at = s.at, across = across, box = AABB(form.box.position + s.at, size)}
	if s.has("part"):
		points = s.part.points
	elif s.get("group"):
		points = Transform3D(Basis(), s.at) * form.points
	if not body.is_empty() and points.size():
		points = body.to * Transform3D(Basis(), -body.middle) * points
	return points if points.size() else null


func _stuff(id: int) -> String:
	return solids.stuffs[solids.stuff_of(id)].name


## Which of the library's materials is most like this one?
func _kind(stuff: int) -> String:
	if not _stuffs.has(stuff):
		var n: String = solids.stuffs[stuff].name
		var found := "concrete"
		for k in LIKE:
			if k in n:
				found = LIKE[k]
				break
		_stuffs[stuff] = found
	return _stuffs[stuff]


func awake() -> bool:
	return Engine.get_singleton("ResonanceServer").is_initialized()


func _process(_delta: float) -> void:
	if mode == OFF or not awake():
		return
	if not _nodes.has("ground"):
		_ground()
		# So that a room is easy to tell from the street.
		var echo := AudioServer.get_bus_index("ResonanceReverb")
		if echo != -1:
			AudioServer.get_bus_effect(echo, 0).gain_db = ECHO
	var begun := Time.get_ticks_usec()
	if _work != -1 and WorkerThreadPool.is_task_completed(_work):
		_rest()
	if _work == -1 and _dirty.size() and (_dirty.size() > MANY or Time.get_ticks_msec() >= _next):
		_next = Time.get_ticks_msec() + PAUSE
		_step()
	spent = (Time.get_ticks_usec() - begun) / 1000.0
	most_spent = maxf(most_spent, spent)


## Puts one big cube together again, next to everything else.
func _step() -> void:
	_working = _dirty.keys()[0]
	var changed := {}
	for cell in _dirty[_working]:
		changed[cell] = _cells[cell].values()
		_members[_working][cell] = true
	_dirty.erase(_working)
	var rest: Array[PackedVector3Array] = []
	for cell in _members[_working]:
		if not changed.has(cell):
			rest.append(_flat[cell])
	_work = WorkerThreadPool.add_task(func():
		_fresh = {}
		var points := PackedVector3Array()
		for p in rest:
			points.append_array(p)
		for cell in changed:
			_fresh[cell] = _simple(changed[cell])
			points.append_array(_fresh[cell])
		_done = points)


## Whole bricks become sheets, and splinters are left out.
static func _simple(shapes: Array) -> PackedVector3Array:
	var points := PackedVector3Array()
	var sheets := {}
	for s in shapes:
		if s is Dictionary:
			# One row of one wall: where it is, how high, and across which way.
			var b: AABB = s.box
			sheets.get_or_add([s.across, roundi(b.position[s.across] * 200), roundi(b.position.y * 200), roundi(b.size.y * 200)], []).append(b)
			continue
		if s.size() <= 36:
			points.append_array(s)
			continue
		# Of something much shot at only the big faces count.
		var faces := []
		for i in range(0, s.size(), 3):
			var size: float = (s[i + 1] - s[i]).cross(s[i + 2] - s[i]).length_squared()
			if size > SPLINTER * SPLINTER:
				faces.append(Vector2(-size, i))
		if faces.size() > MOST_FACES:
			faces.sort()
			faces.resize(MOST_FACES)
		for f: Vector2 in faces:
			points.append_array(s.slice(int(f.y), int(f.y) + 3))
	# Along each row: what touches becomes one.
	var walls := {}
	for key in sheets:
		var along: int = 2 - key[0]
		var row: Array = sheets[key]
		row.sort_custom(func(a, b): return a.position[along] < b.position[along])
		var run: AABB = row[0]
		for b: AABB in row.slice(1):
			if b.position[along] - run.end[along] < JOINT:
				run = run.merge(b)
			else:
				walls.get_or_add([key[0], key[1]], []).append(run)
				run = b
		walls.get_or_add([key[0], key[1]], []).append(run)
	# Then upwards: rows that begin and end at nearly the same place.
	for key in walls:
		var along: int = 2 - key[0]
		var open: Array = []
		var runs: Array = walls[key]
		runs.sort_custom(func(a, b): return a.position.y < b.position.y)
		for r: AABB in runs:
			var found := -1
			for i in open.size():
				var o: AABB = open[i]
				if absf(r.position.y - o.end.y) < JOINT and absf(r.position[along] - o.position[along]) < TOOTH and absf(r.end[along] - o.end[along]) < TOOTH:
					found = i
					break
			if found < 0:
				open.append(r)
			else:
				open[found] = open[found].merge(r)
		for o: AABB in open:
			var u := Vector3.ZERO
			u[along] = o.size[along]
			var v := Vector3(0, o.size.y, 0)
			var deep := Vector3.ZERO
			deep[key[0]] = o.size[key[0]]
			for a: Vector3 in [o.position, o.position + deep]:
				points.append_array([a, a + u, a + v, a + u, a + u + v, a + v])
	return points


## Waits for it and hands it over.
func _rest() -> void:
	if _work == -1:
		return
	WorkerThreadPool.wait_for_task_completion(_work)
	_work = -1
	for cell in _fresh:
		if _fresh[cell].size():
			_flat[cell] = _fresh[cell]
		else:
			_flat.erase(cell)
			_members[_working].erase(cell)
	_fresh = {}
	_give(_working, _working[1], _done)


func _give(key: Variant, kind: String, points: PackedVector3Array) -> void:
	var n: Node3D = _nodes.get(key)
	if points.is_empty():
		if n:
			n.queue_free()
			_nodes.erase(key)
		return
	var soup := Soup.new()
	soup.points = points
	if n:
		n.geometry_override = soup
		n.refresh_geometry()
		return
	n = ClassDB.instantiate("ResonanceGeometry")
	n.material = load(AT + "materials/%s.tres" % kind)
	n.geometry_override = soup
	add_child(n)
	_nodes[key] = n


func triangles() -> int:
	return Engine.get_singleton("ResonanceServer").get_global_triangle_count() if _runtime else 0


func _exit_tree() -> void:
	if _work != -1:
		WorkerThreadPool.wait_for_task_completion(_work)
