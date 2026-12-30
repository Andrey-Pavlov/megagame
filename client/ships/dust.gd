extends MeshInstance3D
## A ring of flying specks: air, drops, burning gas and sparks. New ones replace
## the oldest. Costs almost nothing per speck, because they are never moved here.

const MANY := 3000

var _list := PackedFloat32Array()
var _next := 0
var _texture: ImageTexture
var _material := ShaderMaterial.new()
var _changed := true


func _ready() -> void:
	_list.resize(MANY * 12)
	var points := PackedVector3Array()
	var ids := PackedVector2Array()
	var index := PackedInt32Array()
	for i in MANY:
		for p in [Vector3(-0.5, -0.5, 0), Vector3(0.5, -0.5, 0), Vector3(0.5, 0.5, 0), Vector3(-0.5, 0.5, 0)]:
			points.append(p)
			ids.append(Vector2(i, 0))
		for k in [0, 1, 2, 0, 2, 3]:
			index.append(i * 4 + k)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_TEX_UV] = ids
	arrays[Mesh.ARRAY_INDEX] = index
	var shape := ArrayMesh.new()
	shape.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	shape.custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
	mesh = shape
	_material.shader = preload("res://ships/dust.gdshader")
	material_override = _material


func clear() -> void:
	_list.fill(0.0)
	_changed = true


func add(at: Vector3, speed: Vector3, time: float, life: float, what: int, size: float, strength: float) -> void:
	var i := _next * 12
	_next = (_next + 1) % MANY
	for v in [at.x, at.y, at.z, time, speed.x, speed.y, speed.z, life, what, size, strength]:
		_list[i] = v
		i += 1
	_changed = true


func draw_at(time: float) -> void:
	_material.set_shader_parameter("now", time)
	if not _changed:
		return
	_changed = false
	var image := Image.create_from_data(3, MANY, false, Image.FORMAT_RGBAF, _list.to_byte_array())
	if _texture == null:
		_texture = ImageTexture.create_from_image(image)
		_material.set_shader_parameter("specks", _texture)
	else:
		_texture.update(image)
