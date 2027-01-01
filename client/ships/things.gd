extends MultiMeshInstance3D
## Draws all solid objects of a ship: crates, furniture, machines. Hundreds cost
## one drawing order, and nothing here goes through them one by one.

var _material := ShaderMaterial.new()
var _now: ImageTexture
var _old: ImageTexture
var _count := 0
## As the simulation sent it: 32 bytes per object.
var raw := PackedByteArray()


func _init() -> void:
	_material.shader = preload("res://ships/things.gdshader")
	material_override = _material
	custom_aabb = AABB(Vector3.ONE * -2000, Vector3.ONE * 4000)
	var many := MultiMesh.new()
	many.transform_format = MultiMesh.TRANSFORM_3D
	var box := BoxMesh.new()
	box.size = Vector3.ONE
	many.mesh = box
	many.instance_count = 4096
	many.visible_instance_count = 0
	# Newly made copies have no size, so give each one a plain place.
	var plain := PackedFloat32Array()
	for i in many.instance_count:
		plain.append_array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0])
	many.buffer = plain
	multimesh = many


## `table` has size and colour for each kind, `homes` x y z for each object.
func setup(table: PackedFloat32Array, homes: PackedByteArray) -> void:
	_material.set_shader_parameter("kinds", ImageTexture.create_from_image(
		Image.create_from_data(2, table.size() / 8, false, Image.FORMAT_RGBAF, table.to_byte_array())))
	_material.set_shader_parameter("homes", ImageTexture.create_from_image(
		Image.create_from_data(1, homes.size() / 12, false, Image.FORMAT_RGBF, homes)))
	_material.set_shader_parameter("home_count", homes.size() / 12)


func move(list: PackedByteArray) -> void:
	raw = list
	var count := raw.size() / 32
	if count == 0:
		return
	var image := Image.create_from_data(2, count, false, Image.FORMAT_RGBAF, raw)
	var spare := _old
	_old = _now
	if spare != null and spare.get_height() == count:
		spare.update(image)
		_now = spare
	else:
		_now = ImageTexture.create_from_image(image)
	_material.set_shader_parameter("now_list", _now)
	_material.set_shader_parameter("old_list", _old if _old != null else _now)
	_material.set_shader_parameter("old_count", _count)
	_count = count
	multimesh.visible_instance_count = mini(count, multimesh.instance_count)


func look(name_of: String, value: Variant) -> void:
	_material.set_shader_parameter(name_of, value)
