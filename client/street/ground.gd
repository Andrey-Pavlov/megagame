extends Node3D
## The ground, with the holes that explosions dig in it, scars in what is too hard
## to dig, and small pits where bullets and fragments hit it.

const LOW := Vector2(-42, -26)
const SIZE := Vector2(84, 60)
const DOTS := 10            # per metre
const RINGS := 9
const SIDES := 22
const RIM := 1.7
const HIGH := 0.16

const PITS := 400
## Shallower than this it is a scar and not a hole.
const SCAR := 0.02

var _dug: Image
var _picture: ImageTexture
var _bowls: Array[MeshInstance3D] = []
var _pieces: Array[MeshInstance3D] = []
var _pits := MultiMesh.new()
var _pit := 0
var _soil := StandardMaterial3D.new()


func _init() -> void:
	_dug = Image.create(int(SIZE.x) * DOTS, int(SIZE.y) * DOTS, false, Image.FORMAT_RG8)
	_picture = ImageTexture.create_from_image(_dug)
	_soil.vertex_color_use_as_albedo = true
	_soil.vertex_color_is_srgb = true
	_soil.roughness = 1.0
	_soil.cull_mode = BaseMaterial3D.CULL_DISABLED
	var flat := PlaneMesh.new()
	flat.size = Vector2.ONE
	var m := ShaderMaterial.new()
	m.shader = preload("res://street/pit.gdshader")
	flat.material = m
	_pits.transform_format = MultiMesh.TRANSFORM_3D
	_pits.use_colors = true
	_pits.mesh = flat
	_pits.instance_count = PITS
	_pits.visible_instance_count = 0
	_pits.custom_aabb = AABB(Vector3(-450, -1, -450), Vector3(900, 2, 900))
	var n := MultiMeshInstance3D.new()
	n.multimesh = _pits
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)


func piece(x0: float, z0: float, x1: float, z1: float, colour: Color, slabs := 0.0) -> void:
	var p := PlaneMesh.new()
	p.size = Vector2(x1 - x0, z1 - z0)
	var m := ShaderMaterial.new()
	m.shader = preload("res://street/ground.gdshader")
	m.set_shader_parameter("colour", colour)
	m.set_shader_parameter("dug", _picture)
	m.set_shader_parameter("field", Vector4(LOW.x, LOW.y, SIZE.x, SIZE.y))
	m.set_shader_parameter("slabs", slabs)
	p.material = m
	var n := MeshInstance3D.new()
	n.mesh = p
	n.position = Vector3((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5)
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	_pieces.append(n)


func clear() -> void:
	for p in _pieces:
		p.queue_free()
	_pieces.clear()
	_pit = 0
	_pits.visible_instance_count = 0
	for b in _bowls:
		b.queue_free()
	_bowls.clear()
	_dug.fill(Color.BLACK)
	_picture.update(_dug)


## Where a bullet or fragment hit the ground. size: cubic centimetres.
func pit(at: Vector3, way: Vector3, size: float, colour: Color) -> void:
	var wide := clampf(pow(maxf(size, 0.0), 0.333) * 0.045, 0.012, 0.16)
	# A flat hit leaves a long scratch.
	var flat := Vector3(way.x, 0, way.z)
	var long := 1.0 + 2.5 * flat.length()
	var turn := Basis(Vector3.UP, atan2(-flat.z, flat.x))
	_pits.set_instance_transform(_pit % PITS, Transform3D(turn * Basis.from_scale(Vector3(wide * long, 1, wide)), Vector3(at.x, 0.004, at.z)))
	_pits.set_instance_color(_pit % PITS, colour)
	_pit += 1
	_pits.visible_instance_count = mini(_pit, PITS)


func crater(x: float, z: float, radius: float, deep: float, from: float, colour: Color) -> void:
	if deep < SCAR:
		_scar(x, z, radius, from, colour)
		return
	var c := (Vector2(x, z) - LOW) * DOTS
	var far := radius * 3.2 * DOTS
	for v in range(maxi(int(c.y - far), 0), mini(int(c.y + far) + 1, _dug.get_height())):
		for u in range(maxi(int(c.x - far), 0), mini(int(c.x + far) + 1, _dug.get_width())):
			var d := Vector2(u + 0.5, v + 0.5).distance_to(c) / (radius * DOTS)
			var old := _dug.get_pixel(u, v)
			var dirt := clampf((3.2 - d) / 1.9, 0.0, 1.0) * randf_range(0.55, 1.0)
			_dug.set_pixel(u, v, Color(maxf(old.r, clampf(0.5 + (1.02 - d) * radius * DOTS, 0.0, 1.0)), maxf(old.g, dirt), 0))
	_picture.update(_dug)
	_bowl(x, z, radius, deep, from, colour)


func _scar(x: float, z: float, radius: float, from: float, colour: Color) -> void:
	var flat := PlaneMesh.new()
	flat.size = Vector2.ONE * radius * 7.5
	var m := ShaderMaterial.new()
	m.shader = preload("res://street/scar.gdshader")
	m.set_shader_parameter("fresh", colour.lightened(0.15))
	flat.material = m
	var n := MeshInstance3D.new()
	n.mesh = flat
	n.position = Vector3(x, from + 0.005, z)
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	_bowls.append(n)


func _bowl(x: float, z: float, radius: float, deep: float, from: float, colour: Color) -> void:
	var rings: Array[PackedVector3Array] = []
	for i in RINGS + 1:
		var d := RIM * i / RINGS
		var ring := PackedVector3Array()
		for k in SIDES:
			var a := TAU * k / SIDES
			var bump := randf_range(-0.035, 0.035) * radius if i > 0 and i < RINGS else 0.0
			var y := from - deep * (1.0 - d * d)
			if d >= 1.0:
				var t := (d - 1.0) / (RIM - 1.0)
				y = deep * HIGH * 4.0 * t * (1.0 - t) * (1.0 - 0.4 * t) + 0.003
			ring.append(Vector3(cos(a) * d * radius, y + bump, sin(a) * d * radius))
		rings.append(ring)
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(0)
	for i in RINGS:
		var tone := colour.darkened(0.62).lerp(colour.darkened(0.12), float(i) / RINGS)
		for k in SIDES:
			var n := (k + 1) % SIDES
			for p in [rings[i][k], rings[i + 1][k], rings[i + 1][n], rings[i][k], rings[i + 1][n], rings[i][n]]:
				tool.set_color(tone * randf_range(0.85, 1.1))
				tool.add_vertex(p)
	tool.generate_normals()
	tool.set_material(_soil)
	var n := MeshInstance3D.new()
	n.mesh = tool.commit()
	n.position = Vector3(x, 0, z)
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	_bowls.append(n)
