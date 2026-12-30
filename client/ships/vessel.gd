extends Node3D
## Draws one structure of thin metal. The corners travel to the graphics card as
## pictures; nothing here goes through them one by one.

const WIDTH := 256
## Older pieces of debris make room for new ones.
const DEBRIS := 2048

var names := {}
var kinds := {}
var tanks := {}
var boxes := {}
## Rooms with armour on the outside.
var armoured := {}
var values := PackedFloat32Array()
var state := {}
var streams := PackedFloat32Array()
var middle := Vector3.ZERO
var bow := Vector3.ZERO
## Number of the metal that is glass.
var glass := 6

var _material := ShaderMaterial.new()
var _corner_list := PackedFloat32Array()
var _corner_changed := false
var _now: ImageTexture
var _old: ImageTexture
var _count := 0
var _rooms: ImageTexture
var _corners: ImageTexture
## Five times four numbers for each torn piece; see debris.gdshader.
var _torn := PackedFloat32Array()
var _torn_total := 0
var _torn_changed := false
var _torn_picture: ImageTexture
var _debris_material := ShaderMaterial.new()
var things: MultiMeshInstance3D = preload("res://ships/things.gd").new()
var _debris := MultiMeshInstance3D.new()
var _homes := PackedVector3Array()
var _looks := PackedInt32Array()
var _bow_joint := 0
var _holes := PackedFloat32Array()
var _holes_changed := false
var _holes_picture: ImageTexture


func setup(paint: Color, stripe: Color, can: bool) -> void:
	_material.shader = preload("res://ships/thin_metal.gdshader")
	_material.set_shader_parameter("paint", paint)
	_material.set_shader_parameter("stripe", stripe)
	_material.set_shader_parameter("can", can)
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	many.mesh = _shard()
	many.instance_count = DEBRIS
	many.visible_instance_count = 0
	var plain := PackedFloat32Array()
	for i in DEBRIS:
		plain.append_array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0])
	many.buffer = plain
	_debris.multimesh = many
	_debris.custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
	_debris_material.shader = preload("res://ships/debris.gdshader")
	_debris.material_override = _debris_material
	_torn.resize(DEBRIS * 20)
	add_child(_debris)
	add_child(things)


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
	for i in count:
		if looks[i * 4] == 1 and looks[i * 4 + 1] == 0:
			armoured[mini(looks[i * 4 + 2], looks[i * 4 + 3])] = true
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
	var paint: Color = _material.get_shader_parameter("paint")
	for i in range(0, list.size(), 21):
		var plate := int(list[i])
		_corner_list[plate * 4] = -1.0
		var p: Array[Vector3] = []
		for k in 6:
			p.append(Vector3(list[i + 2 + k * 3], list[i + 3 + k * 3], list[i + 4 + k * 3]))
		var u := (p[1] + p[2] - p[0] - p[3]) * 0.5
		var v := (p[2] + p[3] - p[0] - p[1]) * 0.5
		var at := (p[0] + p[1] + p[2] + p[3]) * 0.25
		var colour := paint if _looks[plate * 4 + 1] == 0 else Color(0.42, 0.44, 0.45)
		var splinter := list[i + 20] < 0.9
		if splinter:
			colour = Color(0.72, 0.86, 0.9) if _looks[plate * 4] == glass else Color(0.86, 0.83, 0.76)
		if _looks[plate * 4 + 1] == 3:
			colour = [Color(0.75, 0.77, 0.78), Color(0.05, 0.1, 0.32), Color(0.8, 0.52, 0.14)][clampi(_looks[plate * 4] - 6, 0, 2)]
		var to := _torn_total % DEBRIS * 20
		_torn_total += 1
		# Splinters are flat, torn metal is crumpled.
		for value in [at.x, at.y, at.z, list[i + 1], p[4].x, p[4].y, p[4].z, 0.15 if splinter else 1.0, p[5].x, p[5].y, p[5].z, colour.r,
				u.x, u.y, u.z, colour.g, v.x, v.y, v.z, colour.b]:
			_torn[to] = value
			to += 1
	_torn_changed = true
	_corner_changed = true


## New holes: plate, place on it, radius, time. A plate shows its four widest.
func pierce(list: PackedFloat32Array) -> void:
	if _holes.is_empty():
		_holes.resize(ceili(_looks.size() / 4 / 64.0) * 64 * 16)
	for i in range(0, list.size(), 5):
		var plate := int(list[i]) * 16
		var hole := [list[i + 1], list[i + 2], list[i + 3], list[i + 4]]
		for n in range(plate, plate + 16, 4):
			if hole[2] > _holes[n + 2]:
				var old := [_holes[n], _holes[n + 1], _holes[n + 2], _holes[n + 3]]
				for k in 4:
					_holes[n + k] = hole[k]
				hole = old
	_holes_changed = true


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
	if name_of.begins_with("cut"):
		things.look(name_of, value)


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
	if _holes_changed:
		_holes_changed = false
		var image := Image.create_from_data(256, _holes.size() / 1024, false, Image.FORMAT_RGBAF, _holes.to_byte_array())
		if _holes_picture == null:
			_holes_picture = ImageTexture.create_from_image(image)
			_material.set_shader_parameter("holes", _holes_picture)
			_material.set_shader_parameter("pierced", true)
		else:
			_holes_picture.update(image)
	_material.set_shader_parameter("at_time", time)
	_material.set_shader_parameter("slide", slide)
	_material.set_shader_parameter("clock", Time.get_ticks_msec() / 1000.0)
	things.look("slide", slide)
	_debris_material.set_shader_parameter("now", time)
	if _torn_changed:
		_torn_changed = false
		var image := Image.create_from_data(5, DEBRIS, false, Image.FORMAT_RGBAF, _torn.to_byte_array())
		if _torn_picture == null:
			_torn_picture = ImageTexture.create_from_image(image)
			_debris_material.set_shader_parameter("list", _torn_picture)
		else:
			_torn_picture.update(image)
		_debris.multimesh.visible_instance_count = mini(_torn_total, DEBRIS)


## Whether anything has shot through it.
func pierced() -> bool:
	return not _holes.is_empty()


func torn_count() -> int:
	return _torn_total
