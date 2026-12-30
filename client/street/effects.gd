extends Node3D
## Dust, splinters, steam, smoke, streams and puddles. The simulation says where,
## how much and how fast; these are only the pictures of it.

const BURSTS := 14
const STREAM_POINTS := 14
const GRAVITY := 9.81

var slower := 1.0
## Hanging dust, steam and smoke may be left out.
var foggy := true

var _soft: GradientTexture2D
var _dust: Array[CPUParticles3D] = []
var _bits: Array[CPUParticles3D] = []
var _next := 0
var _steam: CPUParticles3D
var _smoke: CPUParticles3D
var _streams := {}
var _rings: Array[MeshInstance3D] = []
var _ring: ArrayMesh
var _flash_quad: MeshInstance3D
var _flash_left := 0.0
var _beam: MeshInstance3D
var _glow: MeshInstance3D
var _ball: MeshInstance3D
var _light := OmniLight3D.new()
var _ball_age := 9.0
var _blast_dust: CPUParticles3D
var _blast_smoke: CPUParticles3D
var _spark_at := 0
## Shakes the camera after a blast; fades by itself.
var shake := 0.0


func _ready() -> void:
	_soft = GradientTexture2D.new()
	_soft.fill = GradientTexture2D.FILL_RADIAL
	_soft.fill_from = Vector2(0.5, 0.5)
	_soft.fill_to = Vector2(0.5, 0.0)
	_soft.width = 64
	_soft.height = 64
	_soft.gradient = Gradient.new()
	_soft.gradient.colors = PackedColorArray([Color(1, 1, 1, 0.9), Color(1, 1, 1, 0.35), Color(1, 1, 1, 0)])
	_soft.gradient.offsets = PackedFloat32Array([0.0, 0.5, 1.0])
	for i in BURSTS:
		_dust.append(_cloud(10, 0.9, true))
		_bits.append(_splinters())
	_steam = _cloud(46, 2.4, false)
	_smoke = _cloud(46, 3.4, false)
	for p in [_steam, _smoke]:
		p.position = Vector3(1.40, 0.86, 0.12)
		p.emission_shape = CPUParticles3D.EMISSION_SHAPE_BOX
		p.emission_box_extents = Vector3(0.25, 0.04, 0.3)
		p.direction = Vector3(0.25, 1, 0.1)
		p.gravity = Vector3(0.3, 0.7, 0)
	_flash_quad = MeshInstance3D.new()
	var q := QuadMesh.new()
	q.size = Vector2(0.30, 0.30)
	q.material = _sprite(Color("ffd080"))
	q.material.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	_flash_quad.mesh = q
	_flash_quad.visible = false
	add_child(_flash_quad)
	_beam = _rod(0.004, Color(1.0, 0.75, 0.7))
	_glow = _rod(0.016, Color(1.0, 0.08, 0.05, 0.35))
	_ball = MeshInstance3D.new()
	var b := QuadMesh.new()
	b.size = Vector2(2, 2)
	b.material = _sprite(Color("ffb050"))
	b.material.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	b.material.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	b.material.billboard_keep_scale = true
	_ball.mesh = b
	_ball.visible = false
	add_child(_ball)
	_light.light_color = Color("ffc070")
	_light.omni_range = 14.0
	_light.light_energy = 0.0
	add_child(_light)
	_blast_dust = _cloud(40, 1.6, true)
	_blast_smoke = _cloud(26, 4.0, true)
	for p in [_blast_dust, _blast_smoke]:
		p.spread = 88.0
		p.explosiveness = 1.0


func _rod(radius: float, colour: Color) -> MeshInstance3D:
	var c := CylinderMesh.new()
	c.top_radius = radius
	c.bottom_radius = radius
	c.height = 1.0
	c.radial_segments = 6
	c.rings = 0
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = colour
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	c.material = m
	var n := MeshInstance3D.new()
	n.mesh = c
	n.visible = false
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	return n


## The cutting beam. It has no end, so it is drawn as far as anyone can see.
func beam(on: bool, from: Vector3, way: Vector3) -> void:
	for n: MeshInstance3D in [_beam, _glow]:
		n.visible = on
		if on:
			var side := way.cross(Vector3.UP).normalized()
			n.transform = Transform3D(Basis(side, way * 400.0, side.cross(way)), from + way * 200.0)


## Where the beam goes into something: glowing drops fly off.
func burned(at: Vector3, way: Vector3) -> void:
	_flash_quad.position = at + way * 0.02
	_flash_left = 0.05
	var now := Time.get_ticks_msec()
	if now - _spark_at < 60:
		return
	_spark_at = now
	burst(at, way, 0.25, Color(1.0, 0.65, 0.2))


func blast(at: Vector3, distance: float) -> void:
	_ball.position = at + Vector3.UP * 0.3
	_ball_age = 0.0
	_light.position = at + Vector3.UP * 0.8
	shake = clampf(5.0 / maxf(distance, 2.0), 0.0, 1.2)
	for p in [] if not foggy else [[_blast_dust, Color(0.62, 0.56, 0.47), 9.0, 3.0], [_blast_smoke, Color(0.30, 0.29, 0.28), 3.0, 4.5]]:
		var c: CPUParticles3D = p[0]
		c.position = at + Vector3.UP * 0.1
		c.direction = Vector3.UP
		c.color = p[1]
		c.initial_velocity_min = 0.3 * p[2]
		c.initial_velocity_max = p[2]
		c.scale_amount_min = 0.5 * p[3]
		c.scale_amount_max = p[3]
		c.restart()


## For a moment: everything at once, here.
func sample(at: Vector3) -> void:
	burst(at, Vector3.UP, 5.0, Color.GRAY)
	shot(at, Vector3.UP)
	chipped(at, Vector3.UP)
	stream(-1, Color.GRAY, at, Vector3.UP, 1.0, 1e-5, 1.0)
	engine(1e-3, 1e-3)
	blast(at, 1e6)
	beam(true, at, Vector3.LEFT)


## Ends the samples at once.
func end_sample() -> void:
	clear()
	for p in _dust + _bits + [_steam, _smoke, _blast_dust, _blast_smoke]:
		p.restart()
		p.emitting = false
	_ball_age = 9.0
	_flash_left = 0.0
	shake = 0.0


func _sprite(colour: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_texture = _soft
	m.albedo_color = colour
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	m.vertex_color_use_as_albedo = true
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	return m


func _cloud(amount: int, life: float, once: bool) -> CPUParticles3D:
	var p := CPUParticles3D.new()
	var q := QuadMesh.new()
	q.size = Vector2(0.3, 0.3)
	q.material = _sprite(Color.WHITE)
	p.mesh = q
	p.amount = amount
	p.lifetime = life
	p.one_shot = once
	p.explosiveness = 0.95 if once else 0.0
	p.emitting = false
	p.spread = 28.0
	p.damping_min = 1.5
	p.damping_max = 3.0
	p.gravity = Vector3(0, -0.4, 0)
	var grow := Curve.new()
	grow.add_point(Vector2(0, 0.25))
	grow.add_point(Vector2(1, 1))
	p.scale_amount_curve = grow
	var fade := Gradient.new()
	fade.colors = PackedColorArray([Color(1, 1, 1, 0.0), Color(1, 1, 1, 0.55), Color(1, 1, 1, 0)])
	fade.offsets = PackedFloat32Array([0.0, 0.1, 1.0])
	p.color_ramp = fade
	p.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(p)
	return p


func _splinters() -> CPUParticles3D:
	var p := CPUParticles3D.new()
	var b := BoxMesh.new()
	b.size = Vector3(0.012, 0.008, 0.01)
	var m := StandardMaterial3D.new()
	m.vertex_color_use_as_albedo = true
	b.material = m
	p.mesh = b
	p.amount = 26
	p.lifetime = 1.3
	p.one_shot = true
	p.explosiveness = 1.0
	p.emitting = false
	p.spread = 42.0
	p.gravity = Vector3(0, -GRAVITY, 0)
	p.scale_amount_min = 0.35
	p.scale_amount_max = 1.5
	p.angular_velocity_max = 400.0
	add_child(p)
	return p


func shot(at: Vector3, way: Vector3) -> void:
	_flash_quad.position = at + way * 0.07
	_flash_quad.rotation.z = randf() * TAU
	_flash_left = 0.045


## Material flew off. `size` is in cubic centimetres.
func burst(at: Vector3, way: Vector3, size: float, colour: Color, box := Vector3.ZERO) -> void:
	_next = (_next + 1) % BURSTS
	var strength := clampf(pow(maxf(size, 0.02), 0.33), 0.35, 3.2)
	var solid := Color(colour, 1.0)
	var d := _dust[_next]
	if size > 0.3 and foggy:
		d.position = at
		d.direction = way
		d.color = solid.lightened(0.35)
		d.initial_velocity_min = 0.5
		d.initial_velocity_max = 2.4
		d.scale_amount_min = 0.5 * strength
		d.scale_amount_max = 1.0 * strength
		d.restart()
	var b := _bits[_next]
	b.position = at
	b.direction = way
	b.color = solid
	b.emission_shape = CPUParticles3D.EMISSION_SHAPE_BOX if box != Vector3.ZERO else CPUParticles3D.EMISSION_SHAPE_POINT
	b.emission_box_extents = box
	b.initial_velocity_min = 0.3 if box != Vector3.ZERO else 1.0
	b.initial_velocity_max = 1.4 if box != Vector3.ZERO else 6.0
	b.scale_amount_max = clampf(strength * 1.1, 0.5, 3.0)
	b.restart()


## Rates in kilograms per second.
func engine(steam: float, smoke: float) -> void:
	for pair in [[_steam, steam, Color(0.95, 0.96, 0.97), 0.0016], [_smoke, smoke, Color(0.24, 0.23, 0.22), 0.0006]]:
		var p: CPUParticles3D = pair[0]
		var share := clampf(sqrt(pair[1] / pair[3]), 0.0, 1.6)
		p.emitting = share > 0.03 and foggy
		p.color = Color(pair[2], clampf(share, 0.12, 1.0))
		p.scale_amount_min = 1.0 + 1.6 * share
		p.scale_amount_max = 2.0 + 3.2 * share
		p.initial_velocity_min = 0.4 + share
		p.initial_velocity_max = 0.8 + 2.0 * share


func stream(id: int, colour: Color, at: Vector3, way: Vector3, speed: float, flow: float, free: float) -> void:
	if not _streams.has(id):
		var n := MeshInstance3D.new()
		n.mesh = ArrayMesh.new()
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var m := StandardMaterial3D.new()
		m.albedo_color = colour.lightened(0.15)
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		m.cull_mode = BaseMaterial3D.CULL_DISABLED
		m.roughness = 0.1
		n.material_override = m
		add_child(n)
		_streams[id] = n
		n.add_child(_drops(m.albedo_color))
	var drops: CPUParticles3D = _streams[id].get_node("drops")
	drops.emitting = flow >= 2e-7
	var mesh: ArrayMesh = _streams[id].mesh
	mesh.clear_surfaces()
	if flow < 2e-7:
		return
	# The path of a falling stream; it gets thinner as it speeds up.
	var v := way * speed
	var fall := (v.y + sqrt(v.y * v.y + 2.0 * GRAVITY * at.y)) / GRAVITY
	var flat := Vector3(v.x, 0, v.z) * fall
	var short := 1.0 / (1.0 + 0.45 * flat.length())
	var line: Array[Vector3] = []
	if free < 2.0:
		# Something is in the way: it runs down from there.
		var stop := at + way * free
		line.append(at)
		for i in STREAM_POINTS - 1:
			line.append(Vector3(stop.x, stop.y * (1.0 - float(i) / (STREAM_POINTS - 2)), stop.z))
	for i in 0 if free < 2.0 else STREAM_POINTS:
		var t := fall * i / (STREAM_POINTS - 1)
		var s := lerpf(1.0, short, float(i) / (STREAM_POINTS - 1))
		line.append(Vector3(at.x + v.x * t * s, maxf(at.y + v.y * t - 0.5 * GRAVITY * t * t, 0.0), at.z + v.z * t * s))
	drops.position = Vector3(line[-1].x, 0.02, line[-1].z)
	var points := PackedVector3Array()
	var side := way.cross(Vector3.UP).normalized()
	if side.length() < 0.5:
		side = Vector3.RIGHT
	for i in STREAM_POINTS - 1:
		for turn in 2:
			var ring := func(k: int) -> Vector3:
				var quick := sqrt(speed * speed + 2.0 * GRAVITY * (at.y - line[k].y) + 0.01)
				# A stream breaks up into drops the further it falls.
				var r := maxf(sqrt(flow / quick / PI), 0.0010) * (1.0 + 0.7 * float(k) / STREAM_POINTS * sin(k * 2.7 + Time.get_ticks_msec() * 0.03))
				return (side if turn == 0 else (line[mini(k + 1, STREAM_POINTS - 1)] - line[maxi(k - 1, 0)]).cross(side).normalized()) * r
			var a: Vector3 = ring.call(i)
			var b: Vector3 = ring.call(i + 1)
			points.append_array([line[i] - a, line[i] + a, line[i + 1] + b, line[i] - a, line[i + 1] + b, line[i + 1] - b])
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)


func _drops(colour: Color) -> CPUParticles3D:
	var p := CPUParticles3D.new()
	p.name = "drops"
	var b := SphereMesh.new()
	b.radius = 0.0035
	b.height = 0.007
	b.radial_segments = 5
	b.rings = 3
	var m := StandardMaterial3D.new()
	m.albedo_color = Color(colour, 1.0)
	m.roughness = 0.1
	b.material = m
	p.mesh = b
	p.amount = 12
	p.lifetime = 0.28
	p.direction = Vector3.UP
	p.spread = 50.0
	p.initial_velocity_min = 0.3
	p.initial_velocity_max = 1.1
	p.gravity = Vector3(0, -GRAVITY, 0)
	p.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return p


## A ring of bare metal around a hole.
func chipped(at: Vector3, facing: Vector3) -> void:
	if _rings.size() >= 400:
		_rings.pop_front().queue_free()
	if _ring == null:
		_ring = _ring_mesh()
	var n := MeshInstance3D.new()
	n.mesh = _ring
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var side := facing.cross(Vector3.UP if absf(facing.y) < 0.9 else Vector3.RIGHT).normalized()
	n.transform = Transform3D(Basis(side, facing.cross(side), facing).rotated(facing, randf() * TAU), at + facing * 0.0008)
	add_child(n)
	_rings.append(n)


func _ring_mesh() -> ArrayMesh:
	const SIDES := 11
	var points := PackedVector3Array()
	var outer := []
	for i in SIDES:
		outer.append(randf_range(0.0065, 0.0115))
	for i in SIDES:
		var a := TAU * i / SIDES
		var b := TAU * (i + 1) / SIDES
		var ia := Vector3(cos(a), sin(a), 0) * 0.0042
		var ib := Vector3(cos(b), sin(b), 0) * 0.0042
		var oa: Vector3 = Vector3(cos(a), sin(a), 0) * outer[i]
		var ob: Vector3 = Vector3(cos(b), sin(b), 0) * outer[(i + 1) % SIDES]
		points.append_array([ia, oa, ob, ia, ob, ib])
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	var m := StandardMaterial3D.new()
	m.albedo_color = Color(0.62, 0.63, 0.64)
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	mesh.surface_set_material(0, m)
	return mesh


func clear() -> void:
	for r in _rings:
		r.queue_free()
	_rings.clear()
	for d in [_streams]:
		for id in d:
			d[id].queue_free()
		d.clear()
	engine(0, 0)


func _process(delta: float) -> void:
	for p in _dust + _bits + [_steam, _smoke, _blast_dust, _blast_smoke]:
		p.speed_scale = 1.0 / slower
	_flash_left -= delta / minf(slower, 6.0)
	_flash_quad.visible = _flash_left > 0.0
	_ball_age += delta / minf(slower, 12.0)
	var left := clampf(1.0 - _ball_age / 0.16, 0.0, 1.0)
	_ball.visible = left > 0.0
	_ball.scale = Vector3.ONE * lerpf(1.7, 0.4, left)
	_ball.transparency = 1.0 - left
	_light.light_energy = 14.0 * left
	shake = maxf(shake - delta * 2.2, 0.0)
