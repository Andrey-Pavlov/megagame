extends Node3D
## Draws any world made of solids. Equal ones, such as bricks, are drawn as one
## group. All others are gathered into a few big shapes by place, so that a
## thousand holes do not become a thousand things to draw.

const SHARED_FROM := 6
const BLOCK := 1.2
## Shapes put together again per picture. The rest waits for the next one.
const PER_PICTURE := 1
## Unless there is time for more: milliseconds per picture.
const TIME := 2.5
## Loose bodies with more parts than this are drawn as groups and blocks too.
const BIG := 24
const NEXT := 0.26
## How light things stay in a fire, from untouched to charred.
const SOOT := [1.0, 0.6, 0.36, 0.2, 0.11]
const HIDDEN := Transform3D(Basis(Vector3.ZERO, Vector3.ZERO, Vector3.ZERO), Vector3.ZERO)
const GLOSSY := ["body steel"]

var stuffs := {}          # id -> {name, colour, fresh, kind}
var solids := {}          # id -> {form, name, at, block | group, index}
var damaged := 0

var _forms := {}          # id -> {stuff, points, normals, old, fresh}
var _blocks := {}         # key -> {node, parts: {solid -> {points, normals, colours}}}
var _waiting := {}        # keys of blocks to put together again, oldest first
var _paint := {}
## Whole walls: only the sides that can be seen are drawn, until something next
## to them changes. key: place, value: ids that are drawn that way.
var _lean := {}
## Draws the people, if there are any. Their parts are not drawn here.
var crowd: Node3D
## Called with the id of everything that changed its shape or its place.
var watcher := Callable()
var _bodies := {}         # id -> {node, middle, solids, asleep, to}


func _init() -> void:
	var glass := ShaderMaterial.new()
	glass.shader = preload("res://street/glass.gdshader")
	_paint.glass = glass
	for kind in ["matt", "gloss"]:
		var m := StandardMaterial3D.new()
		m.vertex_color_use_as_albedo = true
		m.vertex_color_is_srgb = true
		m.roughness = {"matt": 0.85, "gloss": 0.28}[kind]
		if kind == "gloss":
			m.metallic = 0.25
		_paint[kind] = m


func clear() -> void:
	for c in get_children():
		c.queue_free()
	for d in [_lean, stuffs, solids, _forms, _blocks, _waiting, _bodies]:
		d.clear()
	damaged = 0


func receive(w: PackedStringArray, unpacked: Variant = null) -> bool:
	match w[0]:
		"stuff": _add_stuff(w)
		"form":
			_forms[int(w[1])] = unpack(w, 3)
			_forms[int(w[1])].stuff = int(w[2])
		"solid":
			solids[int(w[1])] = {form = int(w[2]), name = w[3].replace("_", " "), at = vec(w, 4), hidden = w[7] == "1", person = w[7] == "2"}
		"ready": _build()
		"mesh": _change(int(w[1]), unpacked if unpacked else unpack(w, 2))
		"gone": _change(int(w[1]), {})
		"loose": _loosen(int(w[1]), vec(w, 2))
		"join":
			var id := int(w[1])
			if w.size() - 2 > BIG:
				_bodies[id].big = true
				_move_groups(id, w)
			for i in range(2, w.size()):
				_join(id, int(w[i]))
		"pose":
			_pose(int(w[1]), Transform3D(Basis(Quaternion(float(w[5]), float(w[6]), float(w[7]), float(w[8])).normalized()), vec(w, 2)), w[9] == "1")
		"drop": _drop(int(w[1]))
		"char": _blacken(int(w[1]), int(w[2]))
		_: return false
	return true


static func vec(w: PackedStringArray, i: int) -> Vector3:
	return Vector3(float(w[i]), float(w[i + 1]), float(w[i + 2]))


static func unpack(w: PackedStringArray, i: int) -> Dictionary:
	return {old = int(w[i]), fresh = int(w[i + 1]),
		points = Marshalls.base64_to_raw(w[i + 2]).to_vector3_array(),
		normals = Marshalls.base64_to_raw(w[i + 3]).to_vector3_array()}


func form_of(solid: int) -> Dictionary:
	return _forms[solids[solid].form]


func middle_of(solid: int) -> Vector3:
	var points: PackedVector3Array = form_of(solid).points
	var box := AABB(points[0], Vector3.ZERO)
	for p in points:
		box = box.expand(p)
	return solids[solid].at + box.get_center()


## The loose body that carries it, or nothing.
func body_of(solid: int) -> Dictionary:
	return _bodies.get(solids[solid].get("body", -1), {})


func stuff_of(solid: int) -> int:
	return _forms[solids[solid].form].stuff


func _add_stuff(w: PackedStringArray) -> void:
	var c := Color(float(w[3]), float(w[4]), float(w[5]), float(w[6]))
	var title := w[2].replace("_", " ")
	var flesh := title == "skin" or title.ends_with("cloth body")
	var steel := title.ends_with("steel") or title in ["cast iron", "aluminium"]
	# Freshly broken surfaces look different: bright metal, pale brick.
	var fresh := c.darkened(0.12)
	if steel:
		fresh = Color(0.72, 0.73, 0.74)
	elif c.a < 1.0:
		fresh = Color(0.93, 0.98, 1.0, 0.85)
	elif title in ["wood", "white wood", "oak"]:
		fresh = Color(0.86, 0.68, 0.44)
	elif flesh:
		fresh = Color(0.36, 0.035, 0.03)
	elif title == "red brick":
		fresh = c.lerp(Color(0.95, 0.80, 0.68), 0.28)
	stuffs[int(w[1])] = {name = title, colour = c, fresh = fresh,
		kind = "glass" if c.a < 1.0 else ("gloss" if title in GLOSSY else "matt")}


func _colours(shape: Dictionary, stuff: int) -> PackedColorArray:
	var all := PackedColorArray()
	all.resize(shape.old)
	all.fill(stuffs[stuff].colour)
	var more := PackedColorArray()
	more.resize(shape.fresh)
	more.fill(stuffs[stuff].fresh)
	all.append_array(more)
	return all


func _build() -> void:
	var users := {}
	for id in solids:
		if solids[id].person:
			continue
		users.get_or_add([solids[id].form, solids[id].hidden], []).append(id)
	var luck := RandomNumberGenerator.new()
	luck.seed = 7
	for key in users:
		var ids: Array = users[key]
		var shape: Dictionary = _forms[key[0]]
		if ids.size() < SHARED_FROM:
			for id in ids:
				var moved := shape.duplicate()
				moved.points = Transform3D(Basis(), solids[id].at) * shape.points
				_put(id, moved)
			continue
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.use_colors = true
		var full := _mesh(shape.points, shape.normals, _colours(shape, shape.stuff), stuffs[shape.stuff].kind)
		var lean: bool = key[1]
		many.mesh = _outside(shape) if lean else full
		many.instance_count = ids.size()
		if lean:
			for id in ids:
				solids[id].lean = full
				_lean.get_or_add(Vector3i((solids[id].at / NEXT).floor()), []).append(id)
		for i in ids.size():
			many.set_instance_transform(i, Transform3D(Basis(), solids[ids[i]].at))
			var tone := luck.randf_range(0.80, 1.05)
			solids[ids[i]].tone = Color(tone, tone * luck.randf_range(0.95, 1.02), tone)
			many.set_instance_color(i, solids[ids[i]].tone)
			solids[ids[i]].group = many
			solids[ids[i]].index = i
		var node := MultiMeshInstance3D.new()
		node.multimesh = many
		if lean:
			# With only two sides left, both must stop the light.
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_DOUBLE_SIDED
		elif stuffs[shape.stuff].name == "mortar" or full.get_aabb().get_longest_axis_size() < 0.12:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
	refresh(1000000)


## Only the two big sides of a brick or its mortar, front and back.
func _outside(shape: Dictionary) -> ArrayMesh:
	var box := AABB(shape.points[0], Vector3.ZERO)
	for p in shape.points:
		box = box.expand(p)
	var across := 0 if box.size.x < 0.13 and box.size.z > 0.13 else 2
	if box.size.x < 0.13 and box.size.z < 0.13:
		return _mesh(shape.points, shape.normals, _colours(shape, shape.stuff), "matt")
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	for i in range(0, shape.points.size(), 3):
		if absf(shape.normals[i][across]) > 0.9:
			points.append_array(shape.points.slice(i, i + 3))
			normals.append_array(shape.normals.slice(i, i + 3))
	var colours := PackedColorArray()
	colours.resize(points.size())
	colours.fill(stuffs[shape.stuff].colour)
	return _mesh(points, normals, colours, "matt")


## Something changed here: whatever stands next to it shows all its sides.
func _uncover(id: int) -> void:
	var c := Vector3i((solids[id].at / NEXT).floor())
	for x in range(-1, 2):
		for y in range(-1, 2):
			for z in range(-1, 2):
				var key := c + Vector3i(x, y, z)
				for other in _lean.get(key, []):
					var s: Dictionary = solids[other]
					if s.get("lean") and s.get("group"):
						s.group.set_instance_transform(s.index, HIDDEN)
						s.group = null
						s.erase("lean")
						var shape: Dictionary = _forms[s.form].duplicate()
						shape.points = Transform3D(Basis(), s.at) * shape.points
						_put(other, shape)
				_lean.erase(key)


## A new shape for one solid, or none at all.
func _change(id: int, shape: Dictionary) -> void:
	var s: Dictionary = solids[id]
	if crowd and shape.is_empty():
		crowd.lost(id)
	if s.get("lean"):
		_uncover(id)
	if s.get("group"):
		s.group.set_instance_transform(s.index, HIDDEN)
		s.group = null
	if not s.has("hurt"):
		s.hurt = true
		damaged += 1
	_put(id, shape)
	_tell(id)


func _tell(id: int) -> void:
	if watcher.is_valid():
		watcher.call(id)


## Fire makes things darker, step by step.
func _blacken(id: int, much: int) -> void:
	var s: Dictionary = solids[id]
	var now: float = SOOT[much]
	var more: float = now / s.get("soot", 1.0)
	s.soot = now
	var by := Color(more, more, more)
	if s.has("tone"):
		s.tone *= by
	if s.get("group"):
		s.group.set_instance_color(s.index, s.tone)
	elif s.has("part"):
		var colours: PackedColorArray = s.part.colours
		for i in colours.size():
			colours[i] *= by
		s.part.colours = colours
		if s.has("block"):
			_blocks[s.block].parts[id].colours = colours
			_waiting[s.block] = true
		else:
			_show(id)


func _put(id: int, shape: Dictionary) -> void:
	var s: Dictionary = solids[id]
	if shape.is_empty() or shape.points.is_empty():
		s.erase("part")
	else:
		var colours := _colours(shape, stuff_of(id))
		if s.has("tone") and shape.old:
			var c: Color = stuffs[stuff_of(id)].colour * s.tone
			var first := PackedColorArray()
			first.resize(shape.old)
			first.fill(c)
			first.append_array(colours.slice(shape.old))
			colours = first
		elif s.has("soot"):
			for i in colours.size():
				colours[i] *= Color(s.soot, s.soot, s.soot)
		s.part = {points = shape.points, normals = shape.normals, colours = colours, old = shape.old}
	_show(id)


## Draws a solid where it belongs now: in a block, or with its loose body.
func _show(id: int) -> void:
	var s: Dictionary = solids[id]
	var body: Dictionary = _bodies.get(s.get("body", -1), {})
	if s.has("limb"):
		crowd.take(id, s.limb)
		s.erase("limb")
	if s.has("node"):
		s.node.queue_free()
		s.erase("node")
	if s.has("block"):
		_blocks[s.block].parts.erase(id)
		_waiting[s.block] = true
		s.erase("block")
	if not s.has("part"):
		return
	var kind: String = stuffs[stuff_of(id)].kind
	if crowd and crowd.limbs.has(s.get("body", -1)):
		s.limb = s.body
		crowd.put(id, s.body, s.part, stuffs[stuff_of(id)].name, s.has("hurt"))
		return
	if not body.is_empty() and body.big:
		_into_block([kind, Vector3i((s.part.points[0] / BLOCK).floor()), s.body], id, s.part)
		return
	if not body.is_empty() and not body.asleep:
		var n := MeshInstance3D.new()
		n.mesh = _mesh(s.part.points, s.part.normals, s.part.colours, kind)
		n.position = -body.middle
		# Small bits need no shadow of their own.
		if s.part.points.size() and AABB(s.part.points[0], Vector3.ZERO).expand(s.part.points[-1]).get_longest_axis_size() < 0.04:
			n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		body.node.add_child(n)
		s.node = n
		return
	var part: Dictionary = s.part
	if not body.is_empty():
		# Lies still: it becomes part of the scenery again, which is quick to draw.
		var place: Transform3D = body.to * Transform3D(Basis(), -body.middle)
		part = {points = place * part.points, normals = Transform3D(place.basis, Vector3.ZERO) * part.normals, colours = part.colours}
	_into_block([kind, Vector3i((part.points[0] / BLOCK).floor())], id, part)


func _into_block(key: Array, id: int, part: Dictionary) -> void:
	solids[id].block = key
	if not _blocks.has(key):
		var n := MeshInstance3D.new()
		if key.size() > 2:
			# Part of a big loose body: it moves along with it.
			_bodies[key[2]].node.add_child(n)
			n.position = -_bodies[key[2]].middle
		else:
			add_child(n)
		_blocks[key] = {node = n, parts = {}}
	_blocks[key].parts[id] = part
	_waiting[key] = true


## Half a house comes loose: its whole bricks move to groups of their own, which
## hang on the body. After that only the body has to be moved.
func _move_groups(id: int, w: PackedStringArray) -> void:
	var b: Dictionary = _bodies[id]
	var by_group := {}
	for i in range(2, w.size()):
		var s: Dictionary = solids[int(w[i])]
		if s.get("group"):
			by_group.get_or_add(s.group, []).append(int(w[i]))
	for old: MultiMesh in by_group:
		var ids: Array = by_group[old]
		if ids.size() < SHARED_FROM:
			continue
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.use_colors = true
		many.mesh = solids[ids[0]].get("lean", old.mesh)
		many.instance_count = ids.size()
		for i in ids.size():
			var s: Dictionary = solids[ids[i]]
			many.set_instance_transform(i, Transform3D(Basis(), s.at - b.middle))
			many.set_instance_color(i, s.tone)
			old.set_instance_transform(s.index, HIDDEN)
			s.group = many
			s.erase("lean")
			s.index = i
			s.home = id
		var node := MultiMeshInstance3D.new()
		node.multimesh = many
		b.node.add_child(node)


# ---- loose bodies ----

func _loosen(id: int, middle: Vector3) -> void:
	var n := Node3D.new()
	n.position = middle
	add_child(n)
	_bodies[id] = {node = n, middle = middle, solids = [], asleep = crowd != null and crowd.limbs.has(id), big = false, to = Transform3D(Basis(), middle), fresh = true}


## Another loose body carries this part of somebody from now on.
func moved_limb(old: int, now: int) -> void:
	for pair in [[old, false], [now, true]]:
		if _bodies.has(pair[0]):
			var b: Dictionary = _bodies[pair[0]]
			b.asleep = pair[1]
			for s in b.solids:
				if solids[s].get("body") == pair[0]:
					_show(s)


func _join(id: int, solid: int) -> void:
	_carry(id, solid)
	_tell(solid)


func _carry(id: int, solid: int) -> void:
	var s: Dictionary = solids[solid]
	if crowd:
		crowd.lost(solid)
	s.body = id
	_bodies[id].solids.append(solid)
	if s.get("lean") and not _bodies[id].big:
		_uncover(solid)
	if s.get("group") and s.get("home", -1) == id:
		return
	if s.get("group"):
		s.group.set_instance_transform(s.index, HIDDEN)
		s.group = null
		var shape: Dictionary = _forms[s.form].duplicate()
		shape.points = Transform3D(Basis(), s.at) * shape.points
		_put(solid, shape)
	elif s.has("part"):
		_show(solid)
	elif s.person and not s.has("hurt"):
		_put(solid, _forms[s.form].duplicate())


func _pose(id: int, to: Transform3D, asleep: bool) -> void:
	var b: Dictionary = _bodies[id]
	b.to = to
	if b.fresh:
		b.fresh = false
		b.node.transform = to
	if b.asleep != asleep:
		b.asleep = asleep
		b.node.transform = to
		for s in b.solids:
			if solids[s].get("body") == id:
				if not b.big:
					_show(s)
				_tell(s)


func _drop(id: int) -> void:
	_bodies[id].node.queue_free()
	if _bodies[id].big:
		for key in _blocks.keys():
			if key.size() > 2 and key[2] == id:
				for part in _blocks[key].parts:
					solids[part].erase("block")
				_blocks.erase(key)
				_waiting.erase(key)
	for s in _bodies[id].solids:
		if solids[s].get("body") == id:
			solids[s].erase("node")
			solids[s].erase("body")
			if solids[s].get("home", -1) == id:
				solids[s].group = null
	var carried: Array = _bodies[id].solids
	_bodies.erase(id)
	for s in carried:
		_tell(s)


## Loose things glide between the places the simulation reports.
func glide(near: float) -> void:
	for b in _bodies.values():
		if not b.asleep:
			b.node.transform = b.node.transform.interpolate_with(b.to, near)


## Puts changed blocks together again, a few per picture.
func refresh(most := PER_PICTURE) -> void:
	var begun := Time.get_ticks_usec()
	for key in _waiting.keys():
		if most <= 0 and Time.get_ticks_usec() - begun > TIME * 1000.0:
			return
		most -= 1
		_waiting.erase(key)
		var points := PackedVector3Array()
		var normals := PackedVector3Array()
		var colours := PackedColorArray()
		for part in _blocks[key].parts.values():
			points.append_array(part.points)
			normals.append_array(part.normals)
			colours.append_array(part.colours)
		_blocks[key].node.mesh = _mesh(points, normals, colours, key[0]) if points.size() else null


func _mesh(points: PackedVector3Array, normals: PackedVector3Array, colours: PackedColorArray, kind: String) -> ArrayMesh:
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	data[Mesh.ARRAY_NORMAL] = normals
	data[Mesh.ARRAY_COLOR] = colours
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	mesh.surface_set_material(0, _paint[kind])
	return mesh
