extends Node3D
## Draws any world made of solids. Equal ones, such as bricks, are drawn as one
## group. All others are gathered into a few big shapes by place, so that a
## thousand holes do not become a thousand things to draw.

const SHARED_FROM := 6
const BLOCK := 0.8
## Shapes put together again per picture. The rest waits for the next one.
const PER_PICTURE := 2
const HIDDEN := Transform3D(Basis(Vector3.ZERO, Vector3.ZERO, Vector3.ZERO), Vector3.ZERO)
const GLOSSY := ["body steel"]

var stuffs := {}          # id -> {name, colour, fresh, kind}
var solids := {}          # id -> {form, name, at, block | group, index}
var damaged := 0

var _forms := {}          # id -> {stuff, points, normals, old, fresh}
var _blocks := {}         # key -> {node, parts: {solid -> {points, normals, colours}}}
var _waiting := {}        # keys of blocks to put together again, oldest first
var _paint := {}
var _bodies := {}         # id -> {node, middle, solids, asleep, to}


func _init() -> void:
	for kind in ["matt", "gloss", "glass"]:
		var m := StandardMaterial3D.new()
		m.vertex_color_use_as_albedo = true
		m.vertex_color_is_srgb = true
		m.roughness = {"matt": 0.85, "gloss": 0.28, "glass": 0.05}[kind]
		if kind == "gloss":
			m.metallic = 0.25
		if kind == "glass":
			m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
			m.cull_mode = BaseMaterial3D.CULL_DISABLED
		_paint[kind] = m


func clear() -> void:
	for c in get_children():
		c.queue_free()
	for d in [stuffs, solids, _forms, _blocks, _waiting, _bodies]:
		d.clear()
	damaged = 0


func receive(w: PackedStringArray) -> bool:
	match w[0]:
		"stuff": _add_stuff(w)
		"form":
			_forms[int(w[1])] = _unpack(w, 3)
			_forms[int(w[1])].stuff = int(w[2])
		"solid":
			solids[int(w[1])] = {form = int(w[2]), name = w[3].replace("_", " "), at = vec(w, 4)}
		"ready": _build()
		"mesh": _change(int(w[1]), _unpack(w, 2))
		"gone": _change(int(w[1]), {})
		"loose": _loosen(int(w[1]), vec(w, 2))
		"join": _join(int(w[1]), int(w[2]))
		"pose":
			_pose(int(w[1]), Transform3D(Basis(Quaternion(float(w[5]), float(w[6]), float(w[7]), float(w[8])).normalized()), vec(w, 2)), w[9] == "1")
		"drop": _drop(int(w[1]))
		_: return false
	return true


static func vec(w: PackedStringArray, i: int) -> Vector3:
	return Vector3(float(w[i]), float(w[i + 1]), float(w[i + 2]))


func _unpack(w: PackedStringArray, i: int) -> Dictionary:
	return {old = int(w[i]), fresh = int(w[i + 1]),
		points = Marshalls.base64_to_raw(w[i + 2]).to_vector3_array(),
		normals = Marshalls.base64_to_raw(w[i + 3]).to_vector3_array()}


func stuff_of(solid: int) -> int:
	return _forms[solids[solid].form].stuff


func _add_stuff(w: PackedStringArray) -> void:
	var c := Color(float(w[3]), float(w[4]), float(w[5]), float(w[6]))
	var title := w[2].replace("_", " ")
	var steel := title.ends_with("steel") or title in ["cast iron", "aluminium"]
	# Freshly broken surfaces look different: bright metal, pale brick.
	var fresh := c.darkened(0.12)
	if steel:
		fresh = Color(0.72, 0.73, 0.74)
	elif c.a < 1.0:
		fresh = Color(0.93, 0.98, 1.0, 0.85)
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
		users.get_or_add(solids[id].form, []).append(id)
	var luck := RandomNumberGenerator.new()
	luck.seed = 7
	for form in users:
		var ids: Array = users[form]
		var shape: Dictionary = _forms[form]
		if ids.size() < SHARED_FROM:
			for id in ids:
				var moved := shape.duplicate()
				moved.points = Transform3D(Basis(), solids[id].at) * shape.points
				_put(id, moved)
			continue
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.use_colors = true
		many.mesh = _mesh(shape.points, shape.normals, _colours(shape, shape.stuff), stuffs[shape.stuff].kind)
		many.instance_count = ids.size()
		for i in ids.size():
			many.set_instance_transform(i, Transform3D(Basis(), solids[ids[i]].at))
			var tone := luck.randf_range(0.80, 1.05)
			solids[ids[i]].tone = Color(tone, tone * luck.randf_range(0.95, 1.02), tone)
			many.set_instance_color(i, solids[ids[i]].tone)
			solids[ids[i]].group = many
			solids[ids[i]].index = i
		var node := MultiMeshInstance3D.new()
		node.multimesh = many
		if stuffs[shape.stuff].name == "mortar":
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
	refresh(1000000)


## A new shape for one solid, or none at all.
func _change(id: int, shape: Dictionary) -> void:
	var s: Dictionary = solids[id]
	if s.get("group"):
		s.group.set_instance_transform(s.index, HIDDEN)
		s.group = null
	if not s.has("hurt"):
		s.hurt = true
		damaged += 1
	_put(id, shape)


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
		s.part = {points = shape.points, normals = shape.normals, colours = colours}
	_show(id)


## Draws a solid where it belongs now: in a block, or with its loose body.
func _show(id: int) -> void:
	var s: Dictionary = solids[id]
	var body: Dictionary = _bodies.get(s.get("body", -1), {})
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
	s.block = [kind, Vector3i((part.points[0] / BLOCK).floor())]
	if not _blocks.has(s.block):
		var n := MeshInstance3D.new()
		add_child(n)
		_blocks[s.block] = {node = n, parts = {}}
	_blocks[s.block].parts[id] = part
	_waiting[s.block] = true


# ---- loose bodies ----

func _loosen(id: int, middle: Vector3) -> void:
	var n := Node3D.new()
	n.position = middle
	add_child(n)
	_bodies[id] = {node = n, middle = middle, solids = [], asleep = false, to = Transform3D(Basis(), middle), fresh = true}


func _join(id: int, solid: int) -> void:
	var s: Dictionary = solids[solid]
	s.body = id
	_bodies[id].solids.append(solid)
	if s.get("group"):
		s.group.set_instance_transform(s.index, HIDDEN)
		s.group = null
		var shape: Dictionary = _forms[s.form].duplicate()
		shape.points = Transform3D(Basis(), s.at) * shape.points
		_put(solid, shape)
	elif s.has("part"):
		_show(solid)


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
				_show(s)


func _drop(id: int) -> void:
	_bodies[id].node.queue_free()
	for s in _bodies[id].solids:
		if solids[s].get("body") == id:
			solids[s].erase("node")
			solids[s].erase("body")
	_bodies.erase(id)


## Loose things glide between the places the simulation reports.
func glide(delta: float) -> void:
	var near := 1.0 - exp(-40.0 * delta)
	for b in _bodies.values():
		if not b.asleep:
			b.node.transform = b.node.transform.interpolate_with(b.to, near)


## Puts changed blocks together again, a few per picture.
func refresh(most := PER_PICTURE) -> void:
	for key in _waiting.keys():
		if most <= 0:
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
