extends MultiMeshInstance3D
## Draws all solid objects of a ship: crates, furniture, machines. Hundreds cost
## one drawing order, and nothing here goes through them one by one.

var _material := ShaderMaterial.new()
var _now: ImageTexture
var _old: ImageTexture
var _ways: ImageTexture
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


## Which room each object was built in, for the straight plan.
func rooms(list: PackedInt32Array) -> void:
	var out := PackedFloat32Array()
	for r in list:
		out.append(r)
	_material.set_shader_parameter("room_of", ImageTexture.create_from_image(
		Image.create_from_data(1, list.size(), false, Image.FORMAT_RF, out.to_byte_array())))


## Objects go along with their rooms from where those are to where the plan draws them.
func follow(real: Dictionary, drawn: Dictionary, straight: float) -> void:
	_material.set_shader_parameter("straight", straight)
	if straight <= 0.0 or real.is_empty():
		return
	var many: int = real.keys().max() + 1
	var out := PackedFloat32Array()
	out.resize(many * 28)
	for r in real:
		var a: Transform3D = real[r]
		if absf(a.basis.determinant()) < 0.01:
			continue
		var back := a.affine_inverse()
		var to: Transform3D = drawn[r]
		var turn := (to.basis.orthonormalized() * a.basis.orthonormalized().inverse()).get_rotation_quaternion()
		var n: int = r * 28
		for t in [back, to]:
			for v in [t.basis.x, t.basis.y, t.basis.z]:
				out[n] = v.x
				out[n + 1] = v.y
				out[n + 2] = v.z
				n += 4
			out[n - 9] = t.origin.x
			out[n - 5] = t.origin.y
			out[n - 1] = t.origin.z
		for v in [turn.x, turn.y, turn.z, turn.w]:
			out[n] = v
			n += 1
	var image := Image.create_from_data(7, many, false, Image.FORMAT_RGBAF, out.to_byte_array())
	if _ways == null or _ways.get_height() != many:
		_ways = ImageTexture.create_from_image(image)
		_material.set_shader_parameter("ways", _ways)
	else:
		_ways.update(image)


func look(name_of: String, value: Variant) -> void:
	_material.set_shader_parameter(name_of, value)
