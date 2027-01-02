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


## A round body from its outline: length:radius pairs from base to tip, in
## metres. The middle is at zero and it points along +x.
static func lathe(outline: PackedStringArray) -> ArrayMesh:
	const SIDES := 14
	var line: Array[Vector2] = []
	for p in outline:
		line.append(Vector2(float(p.get_slice(":", 0)), float(p.get_slice(":", 1))))
	var long := line[-1].x
	line.push_front(Vector2(0, 0))
	line.append(Vector2(long, 0))
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	for i in line.size() - 1:
		for k in SIDES:
			var ring := func(p: Vector2, n: int) -> Vector3:
				var a := TAU * n / SIDES
				return Vector3(p.x - long * 0.5, cos(a) * p.y, sin(a) * p.y)
			var a: Vector3 = ring.call(line[i], k)
			var b: Vector3 = ring.call(line[i], k + 1)
			var c: Vector3 = ring.call(line[i + 1], k + 1)
			var d: Vector3 = ring.call(line[i + 1], k)
			for p in [a, b, c, a, c, d]:
				tool.add_vertex(p)
	tool.generate_normals()
	var m := paint(Color("b5713c"), 0.35, 0.6)
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	tool.set_material(m)
	return tool.commit()


## The same body after hits: flat and bent on the side of +y, wider at the base.
static func dented(whole: ArrayMesh, flank: float, base: float) -> ArrayMesh:
	if whole == null or flank < 0.02 and base < 0.02:
		return whole
	var box := whole.get_aabb()
	var long := box.size.x
	var wide := box.size.y * 0.5
	var data := whole.surface_get_arrays(0)
	var points: PackedVector3Array = data[Mesh.ARRAY_VERTEX]
	for i in points.size():
		var p := points[i]
		var t := p.x / long            # from the base (-0.5) to the tip (0.5)
		# The base flares and gets shorter.
		var flare := clampf(-t * 4.0 - 1.0, 0.0, 1.0) * base
		p.y *= 1.0 + 0.5 * flare
		p.z *= 1.0 + 0.5 * flare
		p.x += flare * 0.12 * long
		# What is pressed in on one side comes out beside it.
		var limit := wide * (1.0 - 0.75 * flank)
		if p.y > limit:
			p.y = limit + (p.y - limit) * 0.1
		p.z *= 1.0 + 0.45 * flank
		# Its middle is pushed in, so the ends bend round what it hit.
		p.y += flank * (t * t * 4.0 - 0.33) * minf(long * 0.12, wide)
		points[i] = p
	data[Mesh.ARRAY_VERTEX] = points
	var tool := SurfaceTool.new()
	var raw := ArrayMesh.new()
	raw.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	tool.create_from(raw, 0)
	tool.generate_normals()
	tool.set_material(whole.surface_get_material(0))
	return tool.commit()


## A set of boxes and pipes in two materials. The muzzle is at zero, +x is forward.
static func _gun(steel_parts: Array, other_parts: Array, steel_colour: Color, other_colour: Color) -> ArrayMesh:
	var mesh: ArrayMesh = null
	for half in [[steel_parts, paint(steel_colour, 0.45, 0.3)], [other_parts, paint(other_colour, 0.8)]]:
		var tool := SurfaceTool.new()
		tool.begin(Mesh.PRIMITIVE_TRIANGLES)
		for p in half[0]:
			if p.size() == 4 and p[0] is float:
				_pipe(tool, p[0], p[1], p[2], p[3])
			else:
				_box(tool, p[0], p[1], p[2] if p.size() > 2 else 0.0)
		tool.set_material(half[1])
		mesh = tool.commit(mesh) if mesh else tool.commit()
	return mesh


## KRISS Vector: the barrel lies low, the bolt weight goes down in front of the
## magazine, and the stock is in line with the barrel.
static func vector() -> ArrayMesh:
	return _gun([
		[-0.16, 0.0, 0.0, 0.009],
		[-0.03, 0.0, 0.0, 0.014],
		[Vector3(-0.27, 0.083, 0), Vector3(0.30, 0.010, 0.022)],                  # rail
		[Vector3(-0.150, 0.098, 0), Vector3(0.012, 0.024, 0.010)],
		[Vector3(-0.390, 0.098, 0), Vector3(0.012, 0.024, 0.014)],
		[Vector3(-0.300, -0.095, 0), Vector3(0.060, 0.005, 0.010)],
	], [
		[Vector3(-0.255, 0.045, 0), Vector3(0.310, 0.068, 0.044)],                # upper
		[Vector3(-0.190, -0.005, 0), Vector3(0.150, 0.075, 0.046), 12],           # weight housing
		[Vector3(-0.215, -0.060, 0), Vector3(0.080, 0.085, 0.042), 14],
		[Vector3(-0.235, -0.150, 0), Vector3(0.036, 0.170, 0.026), 6],            # magazine
		[Vector3(-0.335, -0.060, 0), Vector3(0.036, 0.110, 0.030), -16],          # grip
		[Vector3(-0.300, -0.012, 0), Vector3(0.140, 0.036, 0.040)],
		[Vector3(-0.500, 0.030, 0), Vector3(0.190, 0.028, 0.024)],                # stock
		[Vector3(-0.590, -0.005, 0), Vector3(0.022, 0.115, 0.032)],
	], Color("30363a"), Color("23282b"))


## The endless laser: a cutting tool, not a real weapon.
static func cutter() -> ArrayMesh:
	return _gun([
		[-0.10, 0.0, 0.0, 0.016],
		[-0.16, -0.08, 0.0, 0.028],
		[-0.44, -0.16, 0.0, 0.036],
		[-0.30, -0.27, 0.0, 0.044],
		[-0.38, -0.35, 0.0, 0.044],
	], [
		[Vector3(-0.560, 0.0, 0), Vector3(0.260, 0.110, 0.080)],
		[Vector3(-0.270, -0.075, 0), Vector3(0.040, 0.090, 0.034)],
		[Vector3(-0.560, -0.095, 0), Vector3(0.040, 0.100, 0.032), -14],
		[Vector3(-0.740, -0.030, 0), Vector3(0.110, 0.090, 0.050)],
	], Color("8a9298"), Color("c8891f"))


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


## A .45 pistol, 22 cm long. The muzzle is at zero, +x is forward.
static func pistol() -> ArrayMesh:
	return _gun([
		[-0.03, 0.002, 0.0, 0.0075],
		[Vector3(-0.108, 0.004, 0), Vector3(0.212, 0.030, 0.026)],                 # slide
		[Vector3(-0.012, 0.022, 0), Vector3(0.006, 0.008, 0.004)],
		[Vector3(-0.205, 0.022, 0), Vector3(0.008, 0.008, 0.014)],
	], [
		[Vector3(-0.115, -0.018, 0), Vector3(0.180, 0.016, 0.024)],                # frame
		[Vector3(-0.172, -0.070, 0), Vector3(0.050, 0.105, 0.028), -14],           # grip
		[Vector3(-0.128, -0.045, 0), Vector3(0.050, 0.005, 0.010)],
	], Color("2c3134"), Color("1c2022"))


## Barrett M82: a heavy barrel with an arrowhead brake, a long box of a receiver, a scope and
## two folded legs.
static func barrett() -> ArrayMesh:
	return _gun([
		[-0.74, 0.0, 0.0, 0.016],                                                 # barrel
		[Vector3(-0.045, 0, 0), Vector3(0.075, 0.030, 0.085)],                    # brake
		[Vector3(-0.105, 0, 0), Vector3(0.040, 0.026, 0.060)],
		[Vector3(-0.90, 0.030, 0), Vector3(0.62, 0.050, 0.052)],                  # upper
		[Vector3(-0.96, 0.060, 0), Vector3(0.40, 0.010, 0.024)],                  # rail
		[-1.10, -0.80, 0.105, 0.017],                                            # scope
		[-0.83, -0.74, 0.105, 0.027],
		[-1.14, -1.08, 0.105, 0.022],
		[Vector3(-0.88, 0.080, 0), Vector3(0.025, 0.040, 0.020)],
		[Vector3(-1.05, 0.080, 0), Vector3(0.025, 0.040, 0.020)],
		[Vector3(-0.88, 0.020, 0.036), Vector3(0.018, 0.014, 0.026)],            # bolt handle
		[Vector3(-0.52, -0.025, 0.032), Vector3(0.270, 0.016, 0.012), 4],        # legs, folded
		[Vector3(-0.52, -0.025, -0.032), Vector3(0.270, 0.016, 0.012), 4],
	], [
		[Vector3(-0.99, -0.014, 0), Vector3(0.62, 0.040, 0.046)],                 # lower
		[Vector3(-0.895, -0.085, 0), Vector3(0.125, 0.130, 0.036), 3],            # magazine
		[Vector3(-1.075, -0.085, 0), Vector3(0.042, 0.115, 0.032), -18],          # grip
		[Vector3(-1.00, -0.050, 0), Vector3(0.080, 0.006, 0.012)],
		[Vector3(-1.345, -0.010, 0), Vector3(0.050, 0.135, 0.044)],               # shoulder pad
		[Vector3(-1.235, 0.075, 0), Vector3(0.110, 0.014, 0.034)],                # cheek piece
	], Color("2f3437"), Color("202427"))


## Accuracy International AWM: a green stock with a hole for the thumb, a long barrel with
## a brake, a big scope and a bolt on the right.
static func sniper() -> ArrayMesh:
	return _gun([
		[-0.66, 0.0, 0.0, 0.012],                                                 # barrel
		[-0.075, 0.0, 0.0, 0.019],                                                # brake
		[-0.90, -0.63, 0.0, 0.019],                                               # receiver
		[-0.90, -0.60, 0.070, 0.016],                                             # scope
		[-0.64, -0.53, 0.070, 0.029],
		[-0.95, -0.88, 0.070, 0.022],
		[Vector3(-0.745, 0.096, 0), Vector3(0.030, 0.030, 0.026)],
		[Vector3(-0.67, 0.040, 0), Vector3(0.024, 0.034, 0.022)],
		[Vector3(-0.83, 0.040, 0), Vector3(0.024, 0.034, 0.022)],
		[Vector3(-0.800, -0.010, 0.036), Vector3(0.014, 0.014, 0.052)],           # bolt handle
		[Vector3(-0.800, -0.024, 0.064), Vector3(0.022, 0.022, 0.022)],
		[Vector3(-0.44, -0.058, 0.028), Vector3(0.230, 0.012, 0.010), 3],         # legs, folded
		[Vector3(-0.44, -0.058, -0.028), Vector3(0.230, 0.012, 0.010), 3],
	], [
		[Vector3(-0.585, -0.034, 0), Vector3(0.330, 0.042, 0.050)],               # fore-end
		[Vector3(-0.790, -0.034, 0), Vector3(0.200, 0.046, 0.046)],
		[Vector3(-0.735, -0.075, 0), Vector3(0.080, 0.062, 0.030)],               # magazine
		[Vector3(-0.855, -0.088, 0), Vector3(0.045, 0.110, 0.036), -12],          # grip
		[Vector3(-0.985, -0.018, 0), Vector3(0.240, 0.042, 0.040), 2],            # stock
		[Vector3(-0.985, -0.110, 0), Vector3(0.200, 0.024, 0.034), 8],
		[Vector3(-1.100, -0.060, 0), Vector3(0.036, 0.145, 0.044)],
		[Vector3(-0.985, 0.014, 0), Vector3(0.140, 0.020, 0.034)],                # cheek piece
	], Color("2b3033"), Color("4d5638"))
