extends Node3D
## Draws cloth. The simulation says where every point is; pictures in between
## are blended.

const PICTURE := 128

var _all := {}


func clear() -> void:
	for d in _all.values():
		d.node.queue_free()
	_all.clear()


func add(w: PackedStringArray, colour: Color) -> void:
	var paint := ShaderMaterial.new()
	paint.shader = preload("res://street/cloth.gdshader")
	paint.set_shader_parameter("colour", colour)
	var holes := Image.create(PICTURE, PICTURE, false, Image.FORMAT_L8)
	holes.fill(Color.WHITE)
	var texture := ImageTexture.create_from_image(holes)
	paint.set_shader_parameter("holes", texture)
	var n := Vector2i(int(w[2]), int(w[3]))
	var uv := PackedVector2Array()
	for y in n.y:
		for x in n.x:
			uv.append(Vector2(x / float(n.x - 1), y / float(n.y - 1)))
	var node := MeshInstance3D.new()
	node.mesh = ArrayMesh.new()
	node.material_override = paint
	add_child(node)
	var there := Marshalls.base64_to_raw(w[6])
	_all[int(w[1])] = {node = node, size = n, uv = uv, holes = holes, texture = texture, there = there,
		wide = Vector2(float(w[4]), float(w[5])), index = PackedInt32Array(), to = PackedVector3Array(), at = PackedVector3Array(), left = 0}
	_weave(_all[int(w[1])])


func _weave(d: Dictionary) -> void:
	var index := PackedInt32Array()
	for y in d.size.y - 1:
		for x in d.size.x - 1:
			var i: int = y * d.size.x + x
			if d.there[i]:
				index.append_array([i, i + 1, i + d.size.x, i + 1, i + d.size.x + 1, i + d.size.x])
	d.index = index


func move(w: PackedStringArray) -> void:
	var d: Dictionary = _all[int(w[1])]
	d.to = Marshalls.base64_to_raw(w[2]).to_vector3_array()
	if d.at.is_empty():
		d.at = d.to
	d.left = 6


func tear(w: PackedStringArray) -> void:
	var d: Dictionary = _all[int(w[1])]
	for i in range(2, w.size()):
		d.there[int(w[i])] = 0
	_weave(d)
	d.left = maxi(d.left, 1)


func hole(w: PackedStringArray) -> void:
	var d: Dictionary = _all[int(w[1])]
	var i := int(w[2])
	var middle: Vector2 = (Vector2(i % d.size.x + float(w[3]), i / d.size.x + float(w[4])) / Vector2(d.size - Vector2i.ONE)) * PICTURE
	var r: Vector2 = Vector2.ONE * float(w[5]) / d.wide * PICTURE
	r = r.max(Vector2(0.9, 0.9))
	for y in range(int(middle.y - r.y) - 1, int(middle.y + r.y) + 2):
		for x in range(int(middle.x - r.x) - 1, int(middle.x + r.x) + 2):
			if x >= 0 and y >= 0 and x < PICTURE and y < PICTURE:
				var far := ((Vector2(x, y) + Vector2(0.5, 0.5) - middle) / r).length()
				var c := minf(d.holes.get_pixel(x, y).r, clampf((far - 0.6) * 1.2, 0.0, 1.0))
				d.holes.set_pixel(x, y, Color(c, c, c))
	d.texture.update(d.holes)


func _process(delta: float) -> void:
	var near := 1.0 - exp(-28.0 * delta)
	for d in _all.values():
		if d.left <= 0:
			continue
		d.left -= 1
		var at: PackedVector3Array = d.at
		var to: PackedVector3Array = d.to
		if d.left == 0:
			at = to
		else:
			for i in at.size():
				at[i] = at[i].lerp(to[i], near)
		d.at = at
		_draw(d)


func _draw(d: Dictionary) -> void:
	var mesh: ArrayMesh = d.node.mesh
	mesh.clear_surfaces()
	if d.index.is_empty():
		return
	var at: PackedVector3Array = d.at
	var n: Vector2i = d.size
	var normals := PackedVector3Array()
	normals.resize(at.size())
	for y in n.y:
		var up: int = maxi(y - 1, 0) * n.x
		var low: int = mini(y + 1, n.y - 1) * n.x
		for x in n.x:
			var i := y * n.x + x
			normals[i] = (at[mini(x + 1, n.x - 1) + y * n.x] - at[maxi(x - 1, 0) + y * n.x]).cross(at[up + x] - at[low + x]).normalized()
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = at
	data[Mesh.ARRAY_NORMAL] = normals
	data[Mesh.ARRAY_TEX_UV] = d.uv
	data[Mesh.ARRAY_INDEX] = d.index
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
