extends RefCounted
## Low-poly shapes, built once from simple pieces. Sizes in metres.


static func paint(colour: Color, rough := 0.7, metal := 0.0) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = colour
	m.roughness = rough
	m.metallic = metal
	if colour.a < 1.0:
		m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return m


static func _box(tool: SurfaceTool, centre: Vector3, size: Vector3, tilt := 0.0) -> void:
	var box := BoxMesh.new()
	box.size = size
	tool.append_from(box, 0, Transform3D(Basis(Vector3.BACK, deg_to_rad(tilt)), centre))


static func _pipe(tool: SurfaceTool, from: float, to: float, y: float, radius: float) -> void:
	var pipe := CylinderMesh.new()
	pipe.top_radius = radius
	pipe.bottom_radius = radius
	pipe.height = to - from
	pipe.radial_segments = 10
	pipe.rings = 0
	tool.append_from(pipe, 0, Transform3D(Basis(Vector3.BACK, PI / 2), Vector3((from + to) / 2, y, 0)))


## AK-103, about 94 cm long. The muzzle is at zero and it points along +x.
static func rifle() -> ArrayMesh:
	var steel := SurfaceTool.new()
	steel.begin(Mesh.PRIMITIVE_TRIANGLES)
	_pipe(steel, -0.50, 0.0, 0.0, 0.008)                                     # barrel
	_pipe(steel, -0.075, 0.0, 0.0, 0.013)                                    # muzzle brake
	_pipe(steel, -0.42, -0.19, 0.026, 0.009)                                 # gas tube
	_box(steel, Vector3(-0.195, 0.013, 0), Vector3(0.03, 0.042, 0.022))      # gas block
	_box(steel, Vector3(-0.10, 0.008, 0), Vector3(0.028, 0.028, 0.022))      # sight base
	_box(steel, Vector3(-0.10, 0.038, 0), Vector3(0.012, 0.042, 0.008))      # front sight
	_box(steel, Vector3(-0.565, 0.005, 0), Vector3(0.27, 0.052, 0.034))      # receiver
	_box(steel, Vector3(-0.575, 0.036, 0), Vector3(0.235, 0.022, 0.030))     # top cover
	_box(steel, Vector3(-0.425, 0.045, 0), Vector3(0.05, 0.022, 0.024))      # rear sight
	_box(steel, Vector3(-0.590, -0.052, 0), Vector3(0.065, 0.005, 0.010))    # trigger guard
	_box(steel, Vector3(-0.585, -0.034, 0), Vector3(0.006, 0.026, 0.006), 15)
	_box(steel, Vector3(-0.51, 0.018, 0.024), Vector3(0.012, 0.010, 0.022))  # bolt handle
	var plastic := SurfaceTool.new()
	plastic.begin(Mesh.PRIMITIVE_TRIANGLES)
	_box(plastic, Vector3(-0.335, -0.008, 0), Vector3(0.18, 0.036, 0.042))   # handguard
	_box(plastic, Vector3(-0.325, 0.026, 0), Vector3(0.15, 0.028, 0.034))
	_box(plastic, Vector3(-0.468, -0.055, 0), Vector3(0.062, 0.085, 0.026), 8)   # magazine
	_box(plastic, Vector3(-0.450, -0.120, 0), Vector3(0.060, 0.075, 0.026), 22)
	_box(plastic, Vector3(-0.415, -0.178, 0), Vector3(0.058, 0.070, 0.026), 38)
	_box(plastic, Vector3(-0.655, -0.065, 0), Vector3(0.036, 0.100, 0.028), -20) # grip
	_box(plastic, Vector3(-0.820, -0.012, 0), Vector3(0.250, 0.040, 0.030), 5)   # stock
	_box(plastic, Vector3(-0.905, -0.045, 0), Vector3(0.075, 0.085, 0.032))
	steel.set_material(paint(Color("3a444a"), 0.45, 0.3))
	plastic.set_material(paint(Color("1d2225"), 0.8))
	var mesh: ArrayMesh = steel.commit()
	return plastic.commit(mesh)


## The bullet, 26.8 mm long, pointing along +x with its middle at zero.
static func bullet() -> ArrayMesh:
	const PROFILE := [[-0.5, 0.0], [-0.5, 0.78], [-0.36, 1.0], [0.02, 1.0], [0.18, 0.83],
		[0.36, 0.43], [0.48, 0.13], [0.5, 0.0]]
	const SIDES := 14
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var at := func(ring: int, side: int) -> Vector3:
		var a := TAU * side / SIDES
		var r: float = PROFILE[ring][1] * 0.00396
		return Vector3(PROFILE[ring][0] * 0.0268, cos(a) * r, sin(a) * r)
	for ring in PROFILE.size() - 1:
		for side in SIDES:
			var a: Vector3 = at.call(ring, side)
			var b: Vector3 = at.call(ring + 1, side)
			var c: Vector3 = at.call(ring + 1, side + 1)
			var d: Vector3 = at.call(ring, side + 1)
			for v in [a, b, c, a, c, d]:
				tool.add_vertex(v)
	tool.generate_normals()
	var m := paint(Color("c8713c"), 0.35, 0.4)
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	tool.set_material(m)
	return tool.commit()


## A plain tube with one ring per slice. The shader gives it its real shape.
static func tube(count: int, half: float, slice_size: float) -> ArrayMesh:
	const SIDES := 20
	var points := PackedVector3Array()
	var order := PackedInt32Array()
	for i in count:
		for side in SIDES:
			var a := TAU * side / SIDES
			points.append(Vector3(i, cos(a), sin(a)))
	for i in count - 1:
		for side in SIDES:
			var n := i * SIDES + side
			var m := i * SIDES + (side + 1) % SIDES
			order.append_array([n, n + SIDES, m, m, n + SIDES, m + SIDES])
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	data[Mesh.ARRAY_INDEX] = order
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	mesh.custom_aabb = AABB(Vector3(0, -half, -half), Vector3(count * slice_size, half * 2, half * 2))
	return mesh


## The twelve edges of a block, so its shape stays readable through the gel.
static func edges(size: Vector3, colour: Color) -> ArrayMesh:
	var points := PackedVector3Array()
	for a in [0.0, 1.0]:
		for b in [0.0, 1.0]:
			points.append_array([Vector3(0, a, b), Vector3(1, a, b), Vector3(a, 0, b), Vector3(a, 1, b),
				Vector3(a, b, 0), Vector3(a, b, 1)])
	for i in points.size():
		points[i] = (points[i] - Vector3(0, 0.5, 0.5)) * size
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, data)
	var m := paint(colour)
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mesh.surface_set_material(0, m)
	return mesh
