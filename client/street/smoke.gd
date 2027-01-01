extends MeshInstance3D
## Draws everything that hangs in the air as one cloud with depth.

var low := Vector3.ZERO
var cell := 0.35
var count := Vector3i.ONE
var _blank: Image
var _air: ImageTexture3D
var _paint := ShaderMaterial.new()
var _drift := 0.0
var slower := 1.0
var spent := 0.0


func _ready() -> void:
	var b := BoxMesh.new()
	b.size = Vector3.ONE
	_paint.shader = preload("res://street/smoke.gdshader")
	_paint.render_priority = 5
	b.material = _paint
	mesh = b
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	visible = false


## Smooth random numbers in space, for the curls that are smaller than a box.
func _whirls() -> ImageTexture3D:
	const N := 24
	var luck := RandomNumberGenerator.new()
	luck.seed = 11
	var layers: Array[Image] = []
	for z in N:
		var bytes := PackedByteArray()
		bytes.resize(N * N * 4)
		for i in bytes.size():
			bytes[i] = luck.randi() % 256
		layers.append(Image.create_from_data(N, N, false, Image.FORMAT_RGBA8, bytes))
	var t := ImageTexture3D.new()
	t.create(Image.FORMAT_RGBA8, N, N, N, false, layers)
	return t


func space(w: PackedStringArray) -> void:
	low = Vector3(float(w[1]), float(w[2]), float(w[3]))
	cell = float(w[4])
	var size := Vector3i(int(w[5]), int(w[6]), int(w[7]))
	# First this: `unpack` runs next to it.
	_blank = Image.create(size.x, size.z, false, Image.FORMAT_RGB8)
	count = size
	_air = ImageTexture3D.new()
	var layers: Array[Image] = []
	for y in count.y:
		layers.append(_blank)
	_air.create(Image.FORMAT_RGB8, count.x, count.z, count.y, false, layers)
	_paint.set_shader_parameter("air", _air)
	_paint.set_shader_parameter("whirls", _whirls())
	_paint.set_shader_parameter("low", low)
	_paint.set_shader_parameter("size", Vector3(count) * cell)
	visible = false


## For a moment: a cloud from here to there, so that the graphics card has seen one.
func sample(a: Vector3, b: Vector3) -> void:
	position = (a + b) * 0.5
	scale = b - a
	_paint.set_shader_parameter("from", a)
	_paint.set_shader_parameter("to", b)
	visible = true


## The slow part of `fill`. Runs next to the drawing, so it only reads things
## that never change after `space`.
func unpack(w: PackedStringArray) -> Array[Image]:
	var a := Vector3i(int(w[1]), int(w[2]), int(w[3]))
	var n := Vector3i(int(w[4]), int(w[5]), int(w[6]))
	var layers: Array[Image] = []
	# The first air can be here before its space is known: `fill` does it then.
	if n.x <= 0 or _blank == null:
		return layers
	var bytes := Marshalls.base64_to_raw(w[7])
	var layer := n.x * n.z * 3
	for y in count.y:
		if y < a.y or y >= a.y + n.y:
			layers.append(_blank)
			continue
		var part := Image.create_from_data(n.x, n.z, false, Image.FORMAT_RGB8, bytes.slice((y - a.y) * layer, (y - a.y + 1) * layer))
		var all: Image = _blank.duplicate()
		all.blit_rect(part, Rect2i(0, 0, n.x, n.z), Vector2i(a.x, a.z))
		layers.append(all)
	return layers


func fill(w: PackedStringArray, unpacked: Variant = null) -> void:
	var begun := Time.get_ticks_usec()
	var a := Vector3i(int(w[1]), int(w[2]), int(w[3]))
	var n := Vector3i(int(w[4]), int(w[5]), int(w[6]))
	visible = n.x > 0
	if not visible:
		return
	_air.update(unpacked if unpacked else unpack(w))
	var from := low + Vector3(a) * cell
	var size := Vector3(n) * cell
	position = from + size * 0.5
	scale = size
	_paint.set_shader_parameter("from", from)
	_paint.set_shader_parameter("to", from + size)
	spent = (Time.get_ticks_usec() - begun) / 1000.0


func quality(level: int) -> void:
	_paint.set_shader_parameter("steps", [14, 12, 10, 8, 7, 6][level])


func _process(delta: float) -> void:
	_drift += delta / slower
	_paint.set_shader_parameter("drift", _drift * 0.25)
