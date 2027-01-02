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
var _plates := PackedInt32Array()
var _body := MeshInstance3D.new()
## The same metal, seen through.
var _glass := ShaderMaterial.new()
var _bow_joint := 0
var _holes := PackedFloat32Array()
var _holes_changed := false
var _holes_picture: ImageTexture


func setup(paint: Color, stripe: Color, can: bool) -> void:
	_material.shader = preload("res://ships/thin_metal.gdshader")
	_glass.shader = _glass_shader()
	_both("paint", paint)
	_both("stripe", stripe)
	_both("can", can)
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


func _both(name_of: String, value: Variant) -> void:
	_material.set_shader_parameter(name_of, value)
	_glass.set_shader_parameter(name_of, value)


## The metal's own shader with another way of blending and another last step.
func _glass_shader() -> Shader:
	var made := Shader.new()
	made.code = preload("res://ships/thin_metal.gdshader").code \
		.replace("render_mode cull_disabled;", "render_mode cull_disabled, blend_add, depth_draw_never, unshaded, shadows_disabled;\n#define GLASS")
	return made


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


## Many rooms have the same name, so it also says where the room is.
func place_name(r: int) -> String:
	var b: Array = boxes[r]
	var long := 1.0
	for n in boxes:
		long = maxf(long, boxes[n][0].x + boxes[n][1].x * 0.5)
	return "%s, deck %d %s" % [String(names[r]).capitalize(), int(b[0].y - b[1].y * 0.5) + 1, ["stern", "middle", "bow"][clampi(int(b[0].x / long * 3.0), 0, 2)]]


func homes() -> PackedVector3Array:
	return _homes


func looks() -> PackedInt32Array:
	return _looks


## Four corner numbers per plate, as built.
func plates() -> PackedInt32Array:
	return _plates


## Leaves out the metal and its splinters, when only the plan of the rooms counts.
func bare(on: bool) -> void:
	_body.visible = not on
	_debris.visible = not on


## Draws the metal as thin glass, so that one can look inside.
func see_through(on: bool) -> void:
	_body.material_override = _glass if on else _material


func shape(plate_list: PackedInt32Array, look_list: PackedInt32Array, home_list: PackedVector3Array) -> void:
	_homes = home_list
	_looks = look_list
	_plates = plate_list
	for i in home_list.size():
		if home_list[i].x > home_list[_bow_joint].x + 0.01:
			_bow_joint = i
	var count := plate_list.size() / 4
	for i in count:
		if look_list[i * 4] == 1 and look_list[i * 4 + 1] == 0:
			armoured[mini(look_list[i * 4 + 2], look_list[i * 4 + 3])] = true
	var points := PackedVector3Array()
	var ids := PackedVector2Array()
	var patches := PackedVector2Array()
	var kind := PackedFloat32Array()
	var lengths := PackedFloat32Array()
	var index := PackedInt32Array()
	var square := [Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 1)]
	for i in count:
		var c := plate_list.slice(i * 4, i * 4 + 4)
		var long := home_list[c[0]].distance_to(home_list[c[2]])
		var wide := home_list[c[1]].distance_to(home_list[c[3]])
		for k in 4:
			points.append(home_list[c[k]])
			ids.append(Vector2(i, k))
			patches.append(square[k])
			for n in 4:
				kind.append(look_list[i * 4 + n])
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
	_body.mesh = mesh
	_body.material_override = _material
	add_child(_body)
	_corner_list.resize(ceili(count / float(WIDTH)) * WIDTH * 4)
	for i in plate_list.size():
		_corner_list[i] = plate_list[i]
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
	_both("now_points", _now)
	_both("old_points", _old if _old != null else _now)
	_both("old_count", _count)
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
		_both("rooms", _rooms)
	else:
		_rooms.update(image)


func look(name_of: String, value: Variant) -> void:
	_both(name_of, value)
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
			_both("corners", _corners)
		else:
			_corners.update(image)
	if _holes_changed:
		_holes_changed = false
		var image := Image.create_from_data(256, _holes.size() / 1024, false, Image.FORMAT_RGBAF, _holes.to_byte_array())
		if _holes_picture == null:
			_holes_picture = ImageTexture.create_from_image(image)
			_both("holes", _holes_picture)
			_both("pierced", true)
		else:
			_holes_picture.update(image)
	_both("at_time", time)
	_both("slide", slide)
	_both("clock", Time.get_ticks_msec() / 1000.0)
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
