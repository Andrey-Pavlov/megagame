extends Node3D
## The people of a battle: their bodies, weapons, blood and calls. The simulation
## says where every part of every body is; this only draws it.

const Models := preload("res://models.gd")
const PARTS := 13
const WEAPONS := ["rifle", "vector", "cutter", "pistol", "barrett", "sniper"]
const SIDES := [Color("3f7fd0"), Color("c8452c")]
const SKINS := ["d8ad8c", "c69a78", "a87a58", "8a5d40", "6b4630"]
const HAIRS := ["1c1613", "3a2a1c", "5a4430", "2a2422", "6e5a3c"]
const FLESH := Color(0.36, 0.035, 0.03)
const SPLATS := 900
const SPRAYS := 12
const FLASHES := 8
## What people call, in every language, and where it is in the recordings.
const Words := preload("res://street/words.gd")

## line: language, voice, where it begins and how long it takes.
signal called(who: int, what: String, line: Array, clear: float, calm: bool)

## Which language each side speaks.
var speaks := ["en", "ru"]
var _last_line := {}

var all: Array[Dictionary] = []
var limbs := {}            # body -> [who, part]
var slower := 1.0
var eye := Vector3.ZERO
## What the player hears, 0 to 1.
var hears := 1.0
var solids: Node3D

var _weapons := {}
var _splats: MultiMesh
var _next_splat := 0
var _pools := {}           # place -> its stain and how far it grew
var _is_pool := {}         # stain -> place
var _on_solid := {}        # solid -> splat numbers
var _sprays: Array[CPUParticles3D] = []
var _next_spray := 0
var _flashes: Array[MeshInstance3D] = []
var _flash_left := PackedFloat32Array()
var _next_flash := 0
var _turn := 0
var _shader := preload("res://street/person.gdshader")
var _luck := RandomNumberGenerator.new()


func _ready() -> void:
	_weapons = {rifle = Models.rifle(), vector = Models.vector(), cutter = Models.cutter(), pistol = Models.pistol(), barrett = Models.barrett(), sniper = Models.sniper()}
	_splats = MultiMesh.new()
	_splats.transform_format = MultiMesh.TRANSFORM_3D
	_splats.use_colors = true
	var q := QuadMesh.new()
	q.size = Vector2(2, 2)
	var m := ShaderMaterial.new()
	m.shader = preload("res://street/splat.gdshader")
	q.material = m
	_splats.mesh = q
	_splats.instance_count = SPLATS
	for i in SPLATS:
		_splats.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ZERO), Vector3.ZERO))
	var n := MultiMeshInstance3D.new()
	n.multimesh = _splats
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	n.custom_aabb = AABB(Vector3(-60, -1, -40), Vector3(120, 12, 100))
	add_child(n)
	for i in SPRAYS:
		_sprays.append(_spray())
	for i in FLASHES:
		var f := MeshInstance3D.new()
		f.mesh = _flash_mesh()
		f.visible = false
		f.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(f)
		_flashes.append(f)
		_flash_left.append(0.0)


func _flash_mesh() -> ArrayMesh:
	# Two crossed stars along the barrel: seen from any side.
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for turn in 3:
		var b := Basis(Vector3.RIGHT, PI * turn / 3.0)
		for p in [Vector3(0, -0.05, 0), Vector3(0.34, 0, 0), Vector3(0, 0.05, 0), Vector3(0.02, -0.15, 0), Vector3(0.10, 0, 0), Vector3(0.02, 0.15, 0)]:
			tool.add_vertex(b * p)
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = Color("ffd98a")
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	m.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	tool.set_material(m)
	return tool.commit()


func _spray() -> CPUParticles3D:
	var p := CPUParticles3D.new()
	var b := SphereMesh.new()
	b.radius = 0.006
	b.height = 0.012
	b.radial_segments = 4
	b.rings = 2
	var m := StandardMaterial3D.new()
	m.albedo_color = Color(0.45, 0.012, 0.01)
	m.roughness = 0.2
	b.material = m
	p.mesh = b
	p.amount = 28
	p.lifetime = 0.7
	p.one_shot = true
	p.explosiveness = 0.92
	p.emitting = false
	p.spread = 24.0
	p.gravity = Vector3(0, -9.81, 0)
	p.scale_amount_min = 0.3
	p.scale_amount_max = 1.3
	p.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(p)
	return p


func clear() -> void:
	for f in all:
		f.node.queue_free()
		f.gun_node.queue_free()
		f.mark.queue_free()
	all.clear()
	limbs.clear()
	_on_solid.clear()
	_pools.clear()
	_is_pool.clear()
	for i in SPLATS:
		_splats.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ZERO), Vector3.ZERO))


func receive(w: PackedStringArray) -> bool:
	match w[0]:
		"fighter": _add(int(w[1]), int(w[2]), w[3], Vector4(float(w[5]), float(w[6]), float(w[7]), float(w[8])))
		"limb":
			var limb := [int(w[2]), int(w[3])]
			var old = limbs.find_key(limb) if solids._bodies.has(int(w[1])) else null
			if old != null:
				limbs.erase(old)
			limbs[int(w[1])] = limb
			if old != null:
				solids.moved_limb(old, int(w[1]))
		"parts": _place(Marshalls.base64_to_raw(w[1]).to_vector4_array())
		"people": _hold(Marshalls.base64_to_raw(w[1]).to_float32_array())
		"wound":
			var f: Dictionary = all[int(w[1])]
			var flow := float(w[7])
			f.wounds[int(w[2])] = {part = int(w[3]), at = Vector3(float(w[4]), float(w[5]), float(w[6])),
				most = clampf(0.06 + 0.13 * sqrt(flow), 0.05, 0.28), size = f.wounds.get(int(w[2]), {size = 0.03}).size, bound = w[9] == "1", flow = flow}
		"voice":
			all[int(w[1])].voice = w[2]
			all[int(w[1])].clear = float(w[3])
			all[int(w[1])].moan_at = minf(all[int(w[1])].moan_at, 0.05)
		"shout": _call(int(w[1]), w[2], w[3] == "calm")
		_: return false
	return true


func _add(who: int, side: int, kind: String, build: Vector4) -> void:
	_luck.seed = who * 31 + 5
	var m := ShaderMaterial.new()
	m.shader = _shader
	m.set_shader_parameter("side_colour", SIDES[side])
	m.set_shader_parameter("skin", Color(SKINS[_luck.randi() % SKINS.size()]))
	m.set_shader_parameter("hair", Color(HAIRS[_luck.randi() % HAIRS.size()]))
	_dress(m, who, kind, build)
	var n := MeshInstance3D.new()
	n.custom_aabb = AABB(Vector3(-1.6, -1.0, -1.6), Vector3(3.2, 3.4, 3.2))
	add_child(n)
	var g := MeshInstance3D.new()
	g.visible = false
	add_child(g)
	var l := Label3D.new()
	l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	l.no_depth_test = true
	l.fixed_size = true
	l.pixel_size = 0.0011
	l.font_size = 30
	l.outline_size = 9
	l.modulate = SIDES[side].lightened(0.45)
	add_child(l)
	all.append({who = who, side = side, kind = kind, build = build, extras = {}, node = n, paint = m, pieces = {}, hurt = {}, dirty = true, was = PackedVector4Array(), now = PackedVector4Array(),
		gun_node = g, gun = -1, muzzle = Vector3.ZERO, barrel = Vector3.FORWARD, to_muzzle = Vector3.ZERO, to_barrel = Vector3.FORWARD, state = 0, feet = Vector3.ZERO, glow = 0.0,
		wounds = {}, voice = "calm", clear = 1.0, moan_at = 1.0, mark = l, said = 0.0, pitch = _luck.randf_range(0.86, 1.14)})


## Everybody looks different: clothes, beards, gloves, glasses.
func _dress(m: ShaderMaterial, who: int, kind: String, build: Vector4) -> void:
	m.set_shader_parameter("build", build)
	if who == 0:
		m.set_shader_parameter("wear", Vector4(8.0, 0.75, 1, 1))
		m.set_shader_parameter("spots", Color("6b6247"))
		return
	var tidy := kind in ["elite", "guard"]
	var sleeves: float = [0.86, 0.86, 1.06, 1.21][_luck.randi() % (2 if tidy else 4)]
	var beard: float = [0, 0, 1, 1, 2, 3][_luck.randi() % 6]
	var face: float = ([1, 1, 2, 0] if tidy else [0, 0, 0, 0, 1, 2])[_luck.randi() % (4 if tidy else 6)]
	m.set_shader_parameter("look", Vector4(sleeves, beard, face, 1.0 if _luck.randf() < 0.25 else 0.0))
	var pattern: Array = [[9.0, 0.85], [14.0, 0.7], [6.0, 0.8], [9.0, 0.0]][_luck.randi() % 4]
	m.set_shader_parameter("wear", Vector4(pattern[0], pattern[1], 1.0 if _luck.randf() < (0.8 if tidy else 0.4) else 0.0, 1.0 if _luck.randf() < (0.7 if tidy else 0.25) else 0.0))
	m.set_shader_parameter("spots", Color(["6b6247", "54603a", "7a7058", "4a4436"][_luck.randi() % 4]))


# ---- shapes ----

## Small things that only the eye needs: nose, ears, pouches, a bag. They hang on a
## part of the body and go where it goes.
func _extras(f: Dictionary, who: int) -> Dictionary:
	_luck.seed = who * 77 + 13
	var b: Vector4 = f.build
	var vest := false
	for p in f.pieces.values():
		vest = vest or p.part == 1 and p.worn
	var out := {face = _bits(), gear = _bits()}
	var at := func(x: float, y: float, z: float) -> Vector3: return Vector3(x * b.w, 0.08 + 1.39 * b.x + (y - 1.47) * b.w, z * b.w)
	# A nose, and two ears.
	var tip: Vector3 = at.call(0, 1.628, -0.119)
	var top: Vector3 = at.call(0, 1.668, -0.096)
	var left: Vector3 = at.call(-0.015, 1.619, -0.095)
	var right: Vector3 = at.call(0.015, 1.619, -0.095)
	for t in [[top, left, tip], [top, tip, right], [tip, left, right]]:
		_face(out.face, 2, t, Color.WHITE)
	for s in [-1.0, 1.0]:
		_box(out.face, 2, at.call(s * 0.083, 1.650, 0.006), Vector3(0.007, 0.030, 0.017) * b.w, Color.WHITE, 0.75)
	var high := func(y: float) -> float: return 0.08 + (y - 0.08) * b.x
	var front := (0.141 if vest else 0.122) * b.y
	var cloth := Color(["3c3a2c", "2c3026", "4a4232", "26282a"][_luck.randi() % 4])
	for k in [-1, 0, 1]:
		_box(out.gear, 1, Vector3(k * 0.082, high.call(1.235), -front - 0.016), Vector3(0.037, 0.066, 0.017), cloth.darkened(0.08 * absf(k)), 0.9)
	# What is on the belt, and for some a bag on the back.
	_box(out.gear, 0, Vector3(-0.166 * b.y, high.call(1.0), 0.03), Vector3(0.030, 0.062, 0.050), cloth, 0.9)
	_box(out.gear, 0, Vector3(0.10 * b.y, high.call(1.005), 0.115 * b.y), Vector3(0.055, 0.050, 0.030), cloth.darkened(0.15), 0.9)
	if f.kind in ["medic", "heavy"] or who > 0 and _luck.randf() < 0.35:
		var big := 1.15 if f.kind in ["medic", "heavy"] else _luck.randf_range(0.75, 1.0)
		_box(out.gear, 1, Vector3(0, high.call(1.30), (0.140 if vest else 0.118) * b.y + 0.062 * big), Vector3(0.135, 0.17, 0.064) * big, cloth.lightened(0.05), 0.82)
		if f.kind == "medic":
			for arm in [Vector3(0.045, 0.014, 0.003), Vector3(0.014, 0.045, 0.003)]:
				_box(out.gear, 1, Vector3(0, high.call(1.31), 0.140 * b.y + 0.128 * big), arm, Color(0.75, 0.05, 0.05), 1.0)
	return out


func _bits() -> Dictionary:
	return {points = PackedVector3Array(), normals = PackedVector3Array(), colours = PackedColorArray(), parts = PackedVector2Array()}


func _face(to: Dictionary, part: int, corners: Array, colour: Color) -> void:
	var n: Vector3 = (corners[2] - corners[0]).cross(corners[1] - corners[0]).normalized()
	for p in corners:
		to.points.append(p)
		to.normals.append(n)
		to.colours.append(colour)
		to.parts.append(Vector2(part, 0))


## A box that gets narrower away from the body, half as big as `half` says to each side.
func _box(to: Dictionary, part: int, at: Vector3, half: Vector3, colour: Color, narrow: float) -> void:
	var out := signf(at.z) if absf(at.z) > absf(at.x) * 0.6 else 0.0
	var corner := func(x: float, y: float, z: float) -> Vector3:
		var s := narrow if out != 0.0 and z * out > 0.0 else 1.0
		return at + Vector3(x * half.x * s, y * half.y * s, z * half.z)
	for axis in 3:
		for side in [-1.0, 1.0]:
			var c := []
			for k in [[-1, -1], [-1, 1], [1, 1], [1, -1]]:
				var v := Vector3.ZERO
				v[axis] = side
				v[(axis + 1) % 3] = k[0]
				v[(axis + 2) % 3] = k[1] * side
				c.append(corner.call(v.x, v.y, v.z))
			_face(to, part, [c[0], c[1], c[2]], colour)
			_face(to, part, [c[0], c[2], c[3]], colour)


func _add_bits(b: Dictionary, worn: float, points: PackedVector3Array, normals: PackedVector3Array, colours: PackedColorArray, parts: PackedVector2Array, looks: PackedVector2Array) -> void:
	points.append_array(b.points)
	normals.append_array(b.normals)
	colours.append_array(b.colours)
	parts.append_array(b.parts)
	var mine := PackedVector2Array()
	mine.resize(b.points.size())
	mine.fill(Vector2(0, worn))
	looks.append_array(mine)


## A solid of the body has this shape now.
func put(id: int, body: int, data: Dictionary, stuff: String, hurt: bool) -> void:
	var limb: Array = limbs[body]
	var f: Dictionary = all[limb[0]]
	f.pieces[id] = {part = limb[1], data = data, bone = stuff == "bone", worn = stuff.contains("steel") or stuff == "vest"}
	if hurt:
		f.hurt[limb[1]] = true
	f.dirty = true


func take(id: int, body: int) -> void:
	if limbs.has(body):
		all[limbs[body][0]].pieces.erase(id)
	for f in all:
		if f.pieces.erase(id):
			f.dirty = true
	if limbs.has(body):
		var limb: Array = limbs[body]
		var f: Dictionary = all[limb[0]]
		f.hurt[limb[1]] = true
		f.dirty = true


func _shape(f: Dictionary) -> void:
	f.dirty = false
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var colours := PackedColorArray()
	var parts := PackedVector2Array()
	var looks := PackedVector2Array()
	for p in f.pieces.values():
		# Whole flesh hides the bone in it.
		if p.bone and not f.hurt.has(p.part):
			continue
		var d: Dictionary = p.data
		points.append_array(d.points)
		normals.append_array(d.normals)
		colours.append_array(d.colours)
		var mine := PackedVector2Array()
		mine.resize(d.points.size())
		mine.fill(Vector2(p.part, 0))
		parts.append_array(mine)
		var worn := 1.0 if p.worn or p.bone else 0.0
		mine.fill(Vector2(1, worn))
		var old := PackedVector2Array()
		old.resize(d.old)
		old.fill(Vector2(0, worn))
		old.append_array(mine.slice(d.old))
		looks.append_array(old)
	if points.is_empty():
		f.node.mesh = null
		return
	if f.extras.is_empty():
		f.extras = _extras(f, f.who)
	if not f.hurt.has(2):
		_add_bits(f.extras.face, 0.0, points, normals, colours, parts, looks)
	_add_bits(f.extras.gear, 1.0, points, normals, colours, parts, looks)
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = points
	data[Mesh.ARRAY_NORMAL] = normals
	data[Mesh.ARRAY_COLOR] = colours
	data[Mesh.ARRAY_TEX_UV] = parts
	data[Mesh.ARRAY_TEX_UV2] = looks
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data)
	mesh.surface_set_material(0, f.paint)
	f.node.mesh = mesh


# ---- where they are ----

func _place(list: PackedVector4Array) -> void:
	for i in all.size():
		var f: Dictionary = all[i]
		f.was = f.now
		f.now = list.slice(i * PARTS * 2, (i + 1) * PARTS * 2)
		if f.was.is_empty():
			f.was = f.now
		f.paint.set_shader_parameter("was", f.was)
		f.paint.set_shader_parameter("now", f.now)


func _hold(list: PackedFloat32Array) -> void:
	for i in all.size():
		var f: Dictionary = all[i]
		var k := i * 13
		f.muzzle = f.to_muzzle
		f.barrel = f.to_barrel
		f.to_muzzle = Vector3(list[k], list[k + 1], list[k + 2])
		f.to_barrel = Vector3(list[k + 4], list[k + 5], list[k + 6])
		if f.muzzle == Vector3.ZERO:
			f.muzzle = f.to_muzzle
			f.barrel = f.to_barrel
		if f.gun != int(list[k + 3]):
			f.gun = int(list[k + 3])
			f.gun_node.visible = f.gun >= 0
			if f.gun >= 0:
				f.gun_node.mesh = _weapons[WEAPONS[f.gun]]
		f.state = int(list[k + 7])
		f.feet = Vector3(list[k + 8], list[k + 9], list[k + 10])
		f.glow = list[k + 11]
		f.paint.set_shader_parameter("pale", list[k + 12])


## Where a point of somebody's body is now.
func on_body(who: int, part: int, built: Vector3) -> Vector3:
	var f: Dictionary = all[who]
	if f.now.is_empty():
		return built
	var a: Vector4 = f.now[part * 2]
	var q: Vector4 = f.now[part * 2 + 1]
	return Vector3(a.x, a.y, a.z) + Quaternion(q.x, q.y, q.z, q.w).normalized() * built


## near: how far on the way from the last state to the newest one.
func draw(near: float, delta: float) -> void:
	var rebuilt := 0
	_turn += 1
	var time := delta / maxf(slower, 1.0)
	for i in all.size():
		var f: Dictionary = all[i]
		if f.now.is_empty():
			continue
		if f.dirty and (rebuilt < 2 or f.node.mesh == null):
			rebuilt += 1
			_shape(f)
		f.paint.set_shader_parameter("near", near)
		var a: Vector4 = f.now[0]
		var q: Vector4 = f.now[1]
		f.node.position = Vector3(a.x, a.y, a.z) + Quaternion(q.x, q.y, q.z, q.w).normalized() * Vector3(0, 1.0, 0)
		if f.gun >= 0:
			var way: Vector3 = f.barrel.lerp(f.to_barrel, near).normalized()
			var right := way.cross(Vector3.UP).normalized()
			f.gun_node.transform = Transform3D(Basis(way, right.cross(way), right), f.muzzle.lerp(f.to_muzzle, near))
		# Stains grow slowly: a few people per picture is enough.
		f.time = f.get("time", 0.0) + time
		if (i + _turn) % 6 == 0:
			_bleed(f, f.time)
			f.time = 0.0
		_mark(f, i, delta)


func _bleed(f: Dictionary, time: float) -> void:
	if f.wounds.is_empty():
		return
	var spots := PackedVector4Array()
	var parts := PackedFloat32Array()
	var keys: Array = f.wounds.keys()
	keys.sort_custom(func(a, b): return f.wounds[a].flow > f.wounds[b].flow)
	for k in keys:
		var w: Dictionary = f.wounds[k]
		if w.size < w.most and not w.bound:
			w.size = minf(w.size + time * (0.012 + w.flow * 0.05), w.most)
		if spots.size() < 8:
			spots.append(Vector4(w.at.x, w.at.y, w.at.z, w.size))
			parts.append(w.part + (0.5 if w.bound else 0.0))
	f.paint.set_shader_parameter("wound_count", spots.size())
	while spots.size() < 8:
		spots.append(Vector4.ZERO)
		parts.append(-1.0)
	f.paint.set_shader_parameter("wounds", spots)
	f.paint.set_shader_parameter("wound_part", parts)


## Friends carry a small sign; what people call stands above them for a moment.
func _mark(f: Dictionary, who: int, delta: float) -> void:
	f.said = maxf(f.said - delta, 0.0)
	var l: Label3D = f.mark
	var talks: bool = f.said > 0.0
	l.visible = who > 0 and f.state < 2 and (talks or f.side == 0)
	if not l.visible:
		return
	# As large as always, also through a scope.
	l.pixel_size = 0.0011 * tan(deg_to_rad(minf(get_viewport().get_camera_3d().fov, 65.0) * 0.5)) / tan(deg_to_rad(32.5))
	if not talks:
		l.text = "▼" if f.state == 0 else "✚"
	l.position = on_body(who, 2, Vector3(0, 1.98, 0)) if f.state else f.feet + Vector3.UP * (on_body(who, 2, Vector3(0, 1.75, 0)).y - f.feet.y + 0.28)


# ---- what they call ----

func _call(who: int, what: String, calm: bool) -> void:
	var f: Dictionary = all[who]
	var far := eye.distance_to(f.feet)
	if far > 55.0 * hears:
		return
	# Trained people report a wound, others scream it.
	var tongue: String = speaks[f.side]
	var words: Dictionary = Words.WORDS[tongue]
	var options: Array = words[what + " calm" if calm and words.has(what + " calm") else what]
	# Not the same line twice in a row.
	var n := randi() % options.size()
	if n == _last_line.get(what, -1):
		n = (n + 1) % options.size()
	_last_line[what] = n
	var text: String = options[n][0]
	var voice := who % 2
	if f.clear < 0.9:
		# With a broken jaw or an open throat words fall apart.
		var broken := ""
		for c in text:
			broken += c if randf() < f.clear or c in " !," else ["h", "g", "…", "u"].pick_random()
		text = broken
	f.mark.text = text
	# Long words stay longer.
	f.said = maxf(1.7, options[n][1][voice][1] + 0.4)
	called.emit(who, what, [tongue, voice] + options[n][1][voice], f.clear, calm)


# ---- blood and fire ----

func shot(at: Vector3, way: Vector3) -> void:
	_next_flash = (_next_flash + 1) % FLASHES
	var f := _flashes[_next_flash]
	var right := way.cross(Vector3.UP).normalized()
	f.transform = Transform3D(Basis(way, right.cross(way), right).rotated(way, randf() * TAU).scaled(Vector3.ONE * randf_range(0.7, 1.2)), at + way * 0.03)
	f.visible = true
	_flash_left[_next_flash] = 0.05


func spray(at: Vector3, way: Vector3, ml: float) -> void:
	_next_spray = (_next_spray + 1) % SPRAYS
	var p := _sprays[_next_spray]
	p.position = at
	p.direction = way if way.length() > 0.1 else Vector3.UP
	# Filmed drops leave a wound at up to 24 m/s backwards and 47 m/s forwards, and
	# the air stops the small ones within a metre or two.
	p.initial_velocity_min = 0.8
	p.initial_velocity_max = clampf(2.0 + ml * 1.1, 2.0, 22.0)
	p.damping_min = p.initial_velocity_max * 2.0
	p.damping_max = p.initial_velocity_max * 4.0
	p.scale_amount_max = clampf(0.6 + ml * 0.09, 0.7, 2.4)
	p.speed_scale = 1.0 / slower
	p.restart()


func splat(at: Vector3, facing: Vector3, ml: float, solid: int) -> void:
	_free_splat()
	var n := facing.normalized() if facing.length() > 0.1 else Vector3.UP
	var side := n.cross(Vector3.UP if absf(n.y) < 0.9 else Vector3.RIGHT).normalized()
	var size := clampf(sqrt(ml * 1e-6 / 0.0005 / PI) * 2.1, 0.03, 0.5) * _luck.randf_range(0.8, 1.25)
	var b := Basis(side, n.cross(side), n).rotated(n, _luck.randf() * TAU).scaled(Vector3.ONE * size)
	_splats.set_instance_transform(_next_splat, Transform3D(b, at + n * (0.004 + 0.003 * _luck.randf())))
	_splats.set_instance_color(_next_splat, Color(_luck.randf(), _luck.randf(), 0, 1))
	if solid >= 0:
		_on_solid.get_or_add(solid, []).append(_next_splat)


## The next free stain. The oldest ones go first, but never a pool.
func _free_splat() -> int:
	for i in 40:
		_next_splat = (_next_splat + 1) % SPLATS
		if not _is_pool.has(_next_splat):
			break
	_is_pool.erase(_next_splat)
	return _next_splat


func _lay(n: int, at: Vector3, along: Vector3, long: float, wide: float, shape: float, strong: float) -> void:
	var x := Vector3(along.x, 0, along.z).normalized()
	_splats.set_instance_transform(n, Transform3D(Basis(x * long, Vector3.UP.cross(x) * wide, Vector3.UP), at + Vector3.UP * (0.004 + 0.003 * _luck.randf())))
	_splats.set_instance_color(n, Color(_luck.randf(), _luck.randf(), shape, strong))


## Drops that ran together: one stain that grows.
func pool(at: Vector3, ml: float) -> void:
	var key := at.snapped(Vector3.ONE * 0.01)
	var p: Dictionary = _pools.get_or_add(key, {n = -1, size = 0.08, turn = _luck.randf() * TAU, luck = Color(_luck.randf(), _luck.randf(), 0, 1)})
	if p.n < 0:
		p.n = _free_splat()
		_is_pool[p.n] = key
	p.at = at
	p.most = clampf(sqrt(ml * 1e-6 / 0.0008 / PI) * 1.9, 0.08, 1.3)


func smear(at: Vector3, way: Vector3, ml: float) -> void:
	_lay(_free_splat(), at, way, way.length() * 0.75, clampf(0.05 + ml * 0.0022, 0.06, 0.18), 0.5, clampf(0.35 + ml * 0.012, 0.4, 0.95))


func footprint(at: Vector3, way: Vector3, wet: float) -> void:
	_lay(_free_splat(), at, way, 0.16, 0.062, 1.0, clampf(wet, 0.15, 0.95))


## What carried these stains is gone or moved.
func lost(solid: int) -> void:
	for i in _on_solid.get(solid, []):
		_splats.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ZERO), Vector3.ZERO))
	_on_solid.erase(solid)


func _process(delta: float) -> void:
	for i in FLASHES:
		if _flash_left[i] > 0.0:
			_flash_left[i] -= delta / minf(slower, 8.0)
			_flashes[i].visible = _flash_left[i] > 0.0
	for p in _sprays:
		p.speed_scale = 1.0 / slower
	# A pool creeps outwards.
	for p in _pools.values():
		if p.size < p.most - 0.002:
			p.size = move_toward(p.size, p.most, delta / maxf(slower, 1.0) * (0.02 + 0.25 * (p.most - p.size)))
			var side := Vector3(cos(p.turn), 0, sin(p.turn))
			_splats.set_instance_transform(p.n, Transform3D(Basis(side * p.size, Vector3.UP.cross(side) * p.size, Vector3.UP), p.at + Vector3.UP * 0.006))
			_splats.set_instance_color(p.n, p.luck)


## One of everything, for the graphics card to get used to.
func sample(show: Node3D) -> void:
	for f in all:
		_shape(f)
	var n := MeshInstance3D.new()
	n.mesh = all[0].node.mesh
	n.custom_aabb = AABB(Vector3(-50, -5, -50), Vector3(100, 20, 100))
	show.add_child(n)
	var at := show.global_position
	shot(at, Vector3.RIGHT)
	_flash_left[_next_flash] = 1.0
	spray(at, Vector3.UP, 10.0)
	for m in _weapons.values():
		var g := MeshInstance3D.new()
		g.mesh = m
		show.add_child(g)
