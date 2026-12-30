extends Node3D
## Draws any world made of solids. Equal ones, such as bricks, are drawn as one
## group; a damaged one gets the exact shape that the simulation sends.

const SHARED_FROM := 6
const HIDDEN := Transform3D(Basis(Vector3.ZERO, Vector3.ZERO, Vector3.ZERO), Vector3.ZERO)

var stuffs := {}          # id -> {name, colour}
var solids := {}          # id -> {form, name, at, node | group, index}
var damaged := 0

var _paint := {}
var _fresh := {}
var _form_stuff := {}
var _form_faces := {}
var _wet := {}            # solid id -> faces that are arriving


func clear() -> void:
	for c in get_children():
		c.queue_free()
	for d in [stuffs, solids, _paint, _fresh, _form_stuff, _form_faces, _wet]:
		d.clear()
	damaged = 0


func receive(w: PackedStringArray) -> bool:
	match w[0]:
		"stuff": _add_stuff(w)
		"form":
			_form_stuff[int(w[1])] = int(w[2])
			_form_faces[int(w[1])] = []
		"form_face": _form_faces[int(w[1])].append([false, w, 2])
		"solid":
			solids[int(w[1])] = {form = int(w[2]), name = w[3].replace("_", " "), at = vec(w, 4)}
		"ready": _build()
		"remesh":
			_wet[int(w[1])] = []
		"face": _wet[int(w[1])].append([w[2] == "1", w, 3])
		"gone":
			_hide(int(w[1]))
			_wet.erase(int(w[1]))
		_: return false
	return true


static func vec(w: PackedStringArray, i: int) -> Vector3:
	return Vector3(float(w[i]), float(w[i + 1]), float(w[i + 2]))


func stuff_of(solid: int) -> int:
	return _form_stuff[solids[solid].form]


## Shapes that arrived since the last picture.
func refresh() -> void:
	for id in _wet:
		var s: Dictionary = solids[id]
		if s.get("group"):
			_hide(id)
		if not s.get("node"):
			s.node = MeshInstance3D.new()
			s.node.position = s.at
			add_child(s.node)
			s.group = null
		s.node.visible = true
		s.node.mesh = _mesh(_wet[id], stuff_of(id))
		if not s.has("hurt"):
			s.hurt = true
			damaged += 1
	_wet.clear()


func _add_stuff(w: PackedStringArray) -> void:
	var c := Color(float(w[3]), float(w[4]), float(w[5]), float(w[6]))
	var id := int(w[1])
	var kind := w[2]
	stuffs[id] = {name = kind.replace("_", " "), colour = c}
	var steel := kind.ends_with("steel") or kind in ["cast_iron", "aluminium"]
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.vertex_color_use_as_albedo = true
	m.roughness = 0.9
	if kind == "body_steel":
		m.roughness = 0.25
		m.metallic = 0.25
	elif steel:
		m.roughness = 0.5
		m.metallic = 0.4
	elif kind.ends_with("plastic"):
		m.roughness = 0.6
	if c.a < 1.0:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		m.roughness = 0.05
		m.cull_mode = BaseMaterial3D.CULL_DISABLED
	_paint[id] = m
	# Freshly broken surfaces look different: bright metal, pale brick.
	var f: StandardMaterial3D = m.duplicate()
	if steel:
		f.albedo_color = Color(0.72, 0.73, 0.74)
	elif c.a < 1.0:
		f.albedo_color = Color(0.93, 0.98, 1.0, 0.85)
	else:
		f.albedo_color = c.lerp(Color(0.95, 0.80, 0.68), 0.28) if kind == "red_brick" else c.darkened(0.12)
	_fresh[id] = f


func _build() -> void:
	var users := {}
	for id in solids:
		users.get_or_add(solids[id].form, []).append(id)
	var luck := RandomNumberGenerator.new()
	luck.seed = 7
	for form in users:
		var mesh := _mesh(_form_faces[form], _form_stuff[form])
		var ids: Array = users[form]
		if ids.size() < SHARED_FROM:
			for id in ids:
				var n := MeshInstance3D.new()
				n.mesh = mesh
				n.position = solids[id].at
				add_child(n)
				solids[id].node = n
			continue
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.use_colors = true
		many.mesh = mesh
		many.instance_count = ids.size()
		for i in ids.size():
			many.set_instance_transform(i, Transform3D(Basis(), solids[ids[i]].at))
			var tone := luck.randf_range(0.80, 1.05)
			many.set_instance_color(i, Color(tone, tone * luck.randf_range(0.95, 1.02), tone))
			solids[ids[i]].group = many
			solids[ids[i]].index = i
		var node := MultiMeshInstance3D.new()
		node.multimesh = many
		add_child(node)


func _hide(id: int) -> void:
	var s: Dictionary = solids[id]
	if s.get("group"):
		s.group.set_instance_transform(s.index, HIDDEN)
	if s.get("node"):
		s.node.visible = false


## Two surfaces: the old outside, and what a hole has laid bare.
func _mesh(faces: Array, stuff: int) -> ArrayMesh:
	var points := [PackedVector3Array(), PackedVector3Array()]
	var normals := [PackedVector3Array(), PackedVector3Array()]
	for f in faces:
		var w: PackedStringArray = f[1]
		var i: int = f[2]
		var k := int(f[0])
		var n := vec(w, i)
		var first := vec(w, i + 3)
		var last := vec(w, i + 6)
		for j in range(i + 9, w.size() - 2, 3):
			var next := vec(w, j)
			# Godot wants the corners clockwise.
			points[k].append_array([first, next, last])
			normals[k].append_array([n, n, n])
			last = next
	var mesh := ArrayMesh.new()
	for k in 2:
		if points[k].is_empty():
			continue
		var data := []
		data.resize(Mesh.ARRAY_MAX)
		data[Mesh.ARRAY_VERTEX] = points[k]
		data[Mesh.ARRAY_NORMAL] = normals[k]
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
		mesh.surface_set_material(mesh.get_surface_count() - 1, (_fresh if k else _paint)[stuff])
	return mesh
