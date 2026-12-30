extends MultiMeshInstance3D
## Draws flames where the simulation says something burns. All flames together
## are one thing to draw, and only the strongest few give light.

const MOST := 240
const LIGHTS := 3

var slower := 1.0
var _paint := ShaderMaterial.new()
var _lights: Array[OmniLight3D] = []
var _bright: Array[float] = [0.0, 0.0, 0.0]
var _places := PackedVector3Array()
var _leans := PackedVector2Array()
var _powers := PackedFloat32Array()
var _time := 0.0


func _ready() -> void:
	var q := QuadMesh.new()
	q.size = Vector2.ONE
	q.center_offset = Vector3(0, 0.5, 0)
	_paint.shader = preload("res://street/fire.gdshader")
	# After the smoke; the shader itself dims flames that stand in smoke.
	_paint.render_priority = 6
	_paint.set_shader_parameter("noise", _noise())
	q.material = _paint
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = q
	multimesh.instance_count = MOST
	multimesh.visible_instance_count = 0
	custom_aabb = AABB(Vector3(-200, -5, -200), Vector3(400, 60, 400))
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	for i in LIGHTS:
		var l := OmniLight3D.new()
		l.light_color = Color(1.0, 0.55, 0.22)
		l.omni_attenuation = 1.4
		l.visible = false
		add_child(l)
		_lights.append(l)


func _noise() -> ImageTexture:
	const N := 32
	var luck := RandomNumberGenerator.new()
	luck.seed = 5
	var bytes := PackedByteArray()
	bytes.resize(N * N * 2)
	for i in bytes.size():
		bytes[i] = luck.randi() % 256
	return ImageTexture.create_from_image(Image.create_from_data(N, N, false, Image.FORMAT_RG8, bytes))


func air(from: ShaderMaterial) -> void:
	for p in ["air", "low", "size"]:
		_paint.set_shader_parameter(p, from.get_shader_parameter(p))


func quality(level: int) -> void:
	for i in LIGHTS:
		_lights[i].set_meta("off", i >= [3, 3, 2, 1, 1, 0][level])


func clear() -> void:
	_places.clear()
	_powers.clear()
	_leans.clear()
	multimesh.visible_instance_count = 0


func burn(w: PackedStringArray) -> void:
	clear()
	for i in range(1, w.size() - 5, 6):
		_places.append(Vector3(float(w[i]), float(w[i + 1]), float(w[i + 2])))
		_powers.append(float(w[i + 3]))
		_leans.append(Vector2(float(w[i + 4]), float(w[i + 5])))
	var n := mini(_places.size(), MOST)
	multimesh.visible_instance_count = n
	for i in n:
		var at := _places[i]
		# Everything that stays in one place keeps its own way to flicker.
		var phase := fposmod(sin(at.snapped(Vector3.ONE * 0.35).dot(Vector3(12.9, 78.2, 37.7))) * 43758.5, 1.0)
		var tall := clampf(0.27 * pow(_powers[i], 0.4), 0.12, 3.0)
		var wide := clampf(tall * 0.62, 0.14, 0.75)
		multimesh.set_instance_transform(i, Transform3D(Basis.IDENTITY, at - Vector3(0, tall * 0.08, 0)))
		multimesh.set_instance_custom_data(i, Color(phase + 2.0 * roundf(_leans[i].x * 20.0 + 40.0), wide, tall, _leans[i].y))


## For a moment: flames here, with all their light.
func sample(at: Vector3) -> void:
	var w := PackedStringArray(["fires"])
	for i in LIGHTS:
		w.append_array([str(at.x + 3.0 * (i - 1)), str(at.y), str(at.z), "400", "0", "0"])
		_bright[i] = 1.0
	burn(w)


## How well the fire is heard from here.
func loud(from: Vector3) -> float:
	var all := 0.0
	for i in _places.size():
		all += _powers[i] / maxf(4.0, _places[i].distance_squared_to(from))
	return 0.045 * sqrt(all)


func _process(delta: float) -> void:
	_time += delta / slower
	_paint.set_shader_parameter("time", _time)
	var taken := []
	for i in LIGHTS:
		var l := _lights[i]
		var best := -1
		if not l.get_meta("off", false):
			for k in mini(_places.size(), 60):
				if taken.all(func(t: int) -> bool: return _places[t].distance_squared_to(_places[k]) > 6.0):
					best = k
					break
		var goal := 0.0
		if best >= 0:
			taken.append(best)
			var near := 0.0
			for k in mini(_places.size(), 120):
				if _places[k].distance_squared_to(_places[best]) < 6.0:
					near += _powers[k]
			goal = clampf(0.35 * sqrt(near / 10.0), 0.0, 3.0)
			var to := _places[best] + Vector3(0, 0.5, 0)
			l.position = to if _bright[i] < 0.05 else l.position.lerp(to, 1.0 - exp(-4.0 * delta))
		_bright[i] = lerpf(_bright[i], goal, 1.0 - exp(-5.0 * delta))
		l.visible = _bright[i] > 0.03
		l.light_energy = _bright[i] * (1.0 + 0.12 * sin(_time * 17.0 + i * 2.0) + 0.1 * sin(_time * 29.0 + i))
		l.omni_range = 3.0 + 2.2 * _bright[i]
