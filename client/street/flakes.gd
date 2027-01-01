extends Node3D
## Draws the light bits that break off walls and panes. The simulation tells the
## whole flight of each one once; here it is only followed. Four shapes, four things
## to draw, however many there are.

const SHAPES := 4
const EACH := 120
const GRAVITY := 9.81
const AWAY := Transform3D(Basis(Vector3.ZERO, Vector3.ZERO, Vector3.ZERO), Vector3.ZERO)

var _many: Array[MultiMesh] = []
var _flying := {}          # place -> how it flies
var _luck := RandomNumberGenerator.new()


func _ready() -> void:
	_luck.seed = 11
	for k in SHAPES:
		var m := MultiMesh.new()
		m.transform_format = MultiMesh.TRANSFORM_3D
		m.use_colors = true
		m.mesh = _shape(5 + k % 3)
		m.instance_count = EACH
		m.custom_aabb = AABB(Vector3(-60, -3, -60), Vector3(120, 40, 120))
		for i in EACH:
			m.set_instance_transform(i, AWAY)
		var n := MultiMeshInstance3D.new()
		n.multimesh = m
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(n)
		_many.append(m)


## A flat flake with an uneven edge, one metre wide before it is scaled.
func _shape(sides: int) -> ArrayMesh:
	var top := PackedVector3Array()
	var low := PackedVector3Array()
	for i in sides:
		var a := TAU * (i + _luck.randf_range(-0.3, 0.3)) / sides
		var far := _luck.randf_range(0.40, 0.60)
		top.append(Vector3(cos(a) * far * 0.86, 0.5, sin(a) * far * 0.86))
		low.append(Vector3(cos(a + 0.12) * far, -0.5, sin(a + 0.12) * far))
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	for i in sides:
		var j := (i + 1) % sides
		for p in [Vector3(0, 0.5, 0), top[i], top[j], Vector3(0, -0.5, 0), low[j], low[i], top[i], low[i], low[j], top[i], low[j], top[j]]:
			tool.add_vertex(p)
	tool.generate_normals()
	var m := StandardMaterial3D.new()
	m.vertex_color_use_as_albedo = true
	m.vertex_color_is_srgb = true
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	m.roughness = 0.9
	tool.set_material(m)
	return tool.commit()


func clear() -> void:
	_flying.clear()
	for m in _many:
		for i in EACH:
			m.set_instance_transform(i, AWAY)


## Packed numbers, see protocol/messages.txt.
func receive(data: PackedFloat32Array, stuffs: Dictionary) -> void:
	var i := 0
	while i < data.size():
		var place := int(data[i])
		var stuff: Dictionary = stuffs[int(data[i + 1])]
		var f := {began = data[i + 2], size = Vector3(data[i + 3], data[i + 4], data[i + 5]),
			turn = Basis(Quaternion(data[i + 6], data[i + 7], data[i + 8], data[i + 9]).normalized()),
			axis = Vector3(data[i + 10], data[i + 11], data[i + 12]), rate = 0.0, arcs = []}
		f.rate = f.axis.length()
		f.axis = f.axis.normalized() if f.rate > 0.001 else Vector3.UP
		var count := int(data[i + 13])
		i += 14
		for k in count:
			f.arcs.append([data[i], Vector3(data[i + 1], data[i + 2], data[i + 3]), Vector3(data[i + 4], data[i + 5], data[i + 6])])
			i += 7
		_flying[place] = f
		var c: Color = stuff.fresh if _luck.randf() < 0.6 else stuff.colour
		_many[place % SHAPES].set_instance_color(place / SHAPES, Color(c * _luck.randf_range(0.82, 1.12), 1.0))


func follow(now: float) -> void:
	for place: int in _flying.keys():
		var f: Dictionary = _flying[place]
		var last: float = f.arcs[-1][0]
		var t := clampf(now - f.began, 0.0, last)
		var k: int = f.arcs.size() - 1
		while k > 0 and f.arcs[k][0] > t:
			k -= 1
		var s: float = t - f.arcs[k][0]
		var at: Vector3 = f.arcs[k][1] + f.arcs[k][2] * s
		if k < f.arcs.size() - 1:
			at.y -= 0.5 * GRAVITY * s * s
		var b: Basis = Basis(f.axis, f.rate * t) * f.turn
		_many[place % SHAPES].set_instance_transform(place / SHAPES, Transform3D(b * Basis.from_scale(f.size), at))
		if now - f.began >= last:
			_flying.erase(place)
