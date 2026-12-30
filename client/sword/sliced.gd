extends Node3D
## Draws anything made of bending boxes full of parts, whole or cut. The
## graphics card bends the shapes, so a slow processor has little to do.

const Solid := preload("res://sword/solid.gdshader")
const Glass := preload("res://sword/glass.gdshader")
const EVERYWHERE := AABB(Vector3(-500, -50, -500), Vector3(1000, 200, 1000))

var _paints: Array[ShaderMaterial] = [ShaderMaterial.new(), ShaderMaterial.new()]
var _looks: Array[PackedColorArray] = [PackedColorArray(), PackedColorArray()]
var _groups := {}
var _corners: ImageTexture
var triangles := 0


func _init() -> void:
	_paints[0].shader = Solid
	_paints[1].shader = Glass
	for l in _looks:
		l.resize(128)


func name_stuff(id: int, colour: Color, rough: float, shiny: bool, metal: bool, fresh: Color) -> void:
	# Seen by the shader as plain numbers, so turn them into light first.
	var worn := colour.srgb_to_linear()
	fresh = fresh.srgb_to_linear()
	_looks[0][id * 2] = Color(worn.r, worn.g, worn.b, clampf(rough, 0.02, 0.98) + (1.0 if shiny else 0.0))
	_looks[0][id * 2 + 1] = Color(fresh.r, fresh.g, fresh.b, 1.3 if metal else clampf(rough, 0.02, 0.98))
	_looks[1][id * 2] = Color(worn.r, worn.g, worn.b, colour.a)
	_looks[1][id * 2 + 1] = _looks[1][id * 2]
	for i in 2:
		_paints[i].set_shader_parameter("looks", _looks[i])


func clear() -> void:
	for node in _groups.values():
		node.queue_free()
	_groups.clear()


func shape(group: int, clear_glass: int, points: PackedByteArray, codes: PackedByteArray, corners: PackedByteArray) -> void:
	var key := group * 2 + clear_glass
	if not _groups.has(key):
		var node := MeshInstance3D.new()
		node.custom_aabb = EVERYWHERE
		node.material_override = _paints[clear_glass]
		if clear_glass:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
		_groups[key] = node
	if points.is_empty():
		_groups[key].mesh = null
		return
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points.to_vector3_array()
	data[Mesh.ARRAY_TEX_UV] = codes.to_vector2_array()
	data[Mesh.ARRAY_INDEX] = corners.to_int32_array()
	triangles += corners.size() / 12
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	mesh.custom_aabb = EVERYWHERE
	_groups[key].mesh = mesh


func place(rows: int, corners: PackedByteArray) -> void:
	var image := Image.create_from_data(8, rows, false, Image.FORMAT_RGBAF, corners)
	if _corners == null or _corners.get_height() != rows:
		_corners = ImageTexture.create_from_image(image)
		for p in _paints:
			p.set_shader_parameter("corners", _corners)
	else:
		_corners.update(image)
