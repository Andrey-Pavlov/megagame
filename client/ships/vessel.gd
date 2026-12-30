extends Node3D
## Draws one structure of thin metal. The corners travel to the graphics card as
## pictures; nothing here goes through them one by one.

const WIDTH := 256

var names := {}
var kinds := {}
var tanks := {}
var boxes := {}
var values := PackedFloat32Array()
var state := {}
var streams := PackedFloat32Array()
var middle := Vector3.ZERO
var bow := Vector3.ZERO

var _material := ShaderMaterial.new()
var _corner_list := PackedFloat32Array()
var _corner_changed := false
var _now: ImageTexture
var _old: ImageTexture
var _count := 0
var _rooms: ImageTexture
var _corners: ImageTexture
var _torn: Array[Dictionary] = []
var _debris := MultiMeshInstance3D.new()
var _homes := PackedVector3Array()
var _looks := PackedInt32Array()
var _bow_joint := 0


func setup(paint: Color, stripe: Color, can: bool) -> void:
	_material.shader = preload("res://ships/thin_metal.gdshader")
	_material.set_shader_parameter("paint", paint)
	_material.set_shader_parameter("stripe", stripe)
	_material.set_shader_parameter("can", can)
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.use_colors = true
	many.mesh = _shard()
	many.instance_count = 1024
	many.visible_instance_count = 0
	_debris.multimesh = many
	_debris.custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
	var metal := StandardMaterial3D.new()
	metal.vertex_color_use_as_albedo = true
	metal.cull_mode = BaseMaterial3D.CULL_DISABLED
	metal.metallic = 0.4
	metal.roughness = 0.5
	_debris.material_override = metal
	add_child(_debris)


## A crumpled square of one by one.
func _shard() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var dents := [0.0, 0.18, -0.05, 0.1, -0.12, 0.22, 0.16, -0.1, 0.05]
	for a in 2:
		for b in 2:
			var p := []
			for c in [[0, 0], [1, 0], [1, 1], [0, 1]]:
				var u: int = a + c[0]
				var v: int = b + c[1]
				p.append(Vector3(u * 0.5 - 0.5, dents[u * 3 + v], v * 0.5 - 0.5))
			for i in [0, 1, 2, 0, 2, 3]:
				tool.add_vertex(p[i])
	tool.generate_normals()
	return tool.commit()


func shape(plates: PackedInt32Array, looks: PackedInt32Array, homes: PackedVector3Array) -> void:
	_homes = homes
	_looks = looks
	for i in homes.size():
		if homes[i].x > homes[_bow_joint].x + 0.01:
			_bow_joint = i
	var count := plates.size() / 4
	var points := PackedVector3Array()
	var ids := PackedVector2Array()
	var patches := PackedVector2Array()
	var kind := PackedFloat32Array()
	var lengths := PackedFloat32Array()
	var index := PackedInt32Array()
	var square := [Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 1)]
	for i in count:
		var c := plates.slice(i * 4, i * 4 + 4)
		var long := homes[c[0]].distance_to(homes[c[2]])
		var wide := homes[c[1]].distance_to(homes[c[3]])
		for k in 4:
			points.append(homes[c[k]])
			ids.append(Vector2(i, k))
			patches.append(square[k])
			for n in 4:
				kind.append(looks[i * 4 + n])
			lengths.append_array([long, wide])
		for k in [0, 1, 2, 0, 2, 3]:
			index.append(i * 4 + k)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_TEX_UV] = ids
	arrays[Mesh.ARRAY_TEX_UV2] = patches
	arrays[Mesh.ARRAY_CUSTOM0] = kind
	arrays[Mesh.ARRAY_CUSTOM1] = lengths
	arrays[Mesh.ARRAY_INDEX] = index
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
		Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT | Mesh.ARRAY_CUSTOM_RG_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT)
	mesh.custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
	var body := MeshInstance3D.new()
	body.mesh = mesh
	body.material_override = _material
	add_child(body)
	_corner_list.resize(ceili(count / float(WIDTH)) * WIDTH * 4)
	for i in plates.size():
		_corner_list[i] = plates[i]
	_corner_changed = true


## `raw` holds x y z of every corner, as it came from the simulation.
func move(count: int, raw: PackedByteArray) -> void:
	var image := Image.create_from_data(WIDTH, raw.size() / (WIDTH * 12), false, Image.FORMAT_RGBF, raw)
	var spare := _old
	_old = _now
	if spare != null and spare.get_height() == image.get_height():
		spare.update(image)
		_now = spare
	else:
		_now = ImageTexture.create_from_image(image)
	_material.set_shader_parameter("now_points", _now)
	_material.set_shader_parameter("old_points", _old if _old != null else _now)
	_material.set_shader_parameter("old_count", _count)
	_count = count
	bow = Vector3(raw.decode_float(_bow_joint * 12), raw.decode_float(_bow_joint * 12 + 4), raw.decode_float(_bow_joint * 12 + 8))


func split(list: PackedInt32Array) -> void:
	for i in range(0, list.size(), 5):
		var at := list[i] * 4
		if _corner_list[at] >= 0.0:
			for k in 4:
				_corner_list[at + k] = list[i + 1 + k]
	_corner_changed = true


func tear(list: PackedFloat32Array) -> void:
	for i in range(0, list.size(), 20):
		var plate := int(list[i])
		_corner_list[plate * 4] = -1.0
		var p: Array[Vector3] = []
		for k in 6:
			p.append(Vector3(list[i + 2 + k * 3], list[i + 3 + k * 3], list[i + 4 + k * 3]))
		var u := (p[1] + p[2] - p[0] - p[3]) * 0.5
		var v := (p[2] + p[3] - p[0] - p[1]) * 0.5
		var n := u.cross(v).normalized() * sqrt(u.length() * v.length())
		var outer := _looks[plate * 4 + 1] == 0
		_torn.append({basis = Basis(u, n, v), at = (p[0] + p[1] + p[2] + p[3]) * 0.25, speed = p[4], spin = p[5], time = list[i + 1]})
		var many := _debris.multimesh
		var id := (_torn.size() - 1) % many.instance_count
		var colour: Color = _material.get_shader_parameter("paint") if outer else Color(0.42, 0.44, 0.45)
		if _looks[plate * 4] >= 4:
			colour = Color(0.72, 0.86, 0.9)
		many.set_instance_color(id, colour)
	_corner_changed = true


func set_rooms(raw: PackedByteArray) -> void:
	values = raw.to_float32_array()
	var image := Image.create_from_data(2, raw.size() / 32, false, Image.FORMAT_RGBAF, raw)
	if _rooms == null:
		_rooms = ImageTexture.create_from_image(image)
		_material.set_shader_parameter("rooms", _rooms)
	else:
		_rooms.update(image)


func look(name_of: String, value: Variant) -> void:
	_material.set_shader_parameter(name_of, value)


## Slides everything on. `time` is simulation time, `slide` goes from 0 to 1
## between two pictures.
func draw_at(time: float, slide: float) -> void:
	if _corner_changed:
		_corner_changed = false
		var image := Image.create_from_data(WIDTH, _corner_list.size() / (WIDTH * 4), false, Image.FORMAT_RGBAF, _corner_list.to_byte_array())
		if _corners == null:
			_corners = ImageTexture.create_from_image(image)
			_material.set_shader_parameter("corners", _corners)
		else:
			_corners.update(image)
	_material.set_shader_parameter("slide", slide)
	_material.set_shader_parameter("clock", Time.get_ticks_msec() / 1000.0)
	var many := _debris.multimesh
	var first := maxi(0, _torn.size() - many.instance_count)
	for i in range(first, _torn.size()):
		var t: Dictionary = _torn[i]
		var gone := maxf(0.0, time - t.time)
		var spin: Vector3 = t.spin
		var turn := Basis.IDENTITY if spin.length() < 1e-6 else Basis(spin.normalized(), spin.length() * gone)
		many.set_instance_transform(i % many.instance_count, Transform3D(turn * t.basis, t.at + t.speed * gone))
	many.visible_instance_count = mini(_torn.size(), many.instance_count)


func torn_count() -> int:
	return _torn.size()
