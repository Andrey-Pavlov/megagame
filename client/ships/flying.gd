extends Node3D
## Draws what flies at a ship: rocks, shots and splinters. The simulation sends
## where they are and how fast they go; in between they are drawn on that line.

const MOST_ROCKS := 100
const MOST_SHOTS := 800
const COLOURS := [Color(1.0, 0.86, 0.55), Color(1.0, 0.45, 0.2), Color(1.0, 0.7, 0.35)]

var _rocks := MultiMeshInstance3D.new()
var _shots := MultiMeshInstance3D.new()
var _stone := StandardMaterial3D.new()
var _rock_list := PackedFloat32Array()
var _shot_list := PackedFloat32Array()


var _pods := MultiMeshInstance3D.new()
var _pod_list := PackedFloat32Array()
## Numbers per pod.
const POD := 16
## The rooms of the ship while it is drawn as a plan, else nothing.
var rooms: Node3D


func _ready() -> void:
	_pods.multimesh = _many(_pod(), 60, true)
	_rocks.multimesh = _many(_lump(), MOST_ROCKS, false)
	_shots.multimesh = _many(_streak(), MOST_SHOTS, true)
	for m in [_rocks, _shots, _pods]:
		m.custom_aabb = AABB(Vector3.ONE * -4000, Vector3.ONE * 8000)
		add_child(m)


func _many(mesh: Mesh, most: int, colours: bool) -> MultiMesh:
	var m := MultiMesh.new()
	m.transform_format = MultiMesh.TRANSFORM_3D
	m.use_colors = colours
	m.mesh = mesh
	m.instance_count = most
	m.visible_instance_count = 0
	return m


## A lumpy ball with flat faces, radius 1.
func _lump() -> Mesh:
	var ball := SphereMesh.new()
	ball.radial_segments = 14
	ball.rings = 8
	ball.radius = 1.0
	ball.height = 2.0
	var noise := FastNoiseLite.new()
	noise.seed = 4
	noise.frequency = 0.9
	var a := ball.get_mesh_arrays()
	var points: PackedVector3Array = a[Mesh.ARRAY_VERTEX]
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	for i in a[Mesh.ARRAY_INDEX]:
		var p := points[i]
		tool.add_vertex(p * (1.0 + 0.45 * noise.get_noise_3dv(p)))
	tool.generate_normals()
	_stone.albedo_color = Color("6e625a")
	_stone.roughness = 1.0
	tool.set_material(_stone)
	return tool.commit()


## An escape pod: a rounded can of 3 metres, lying along z.
func _pod() -> Mesh:
	var tool := SurfaceTool.new()
	var body := CapsuleMesh.new()
	body.radius = 0.95
	body.height = 3.0
	body.radial_segments = 12
	body.rings = 3
	tool.append_from(body, 0, Transform3D(Basis(Vector3.RIGHT, PI * 0.5), Vector3.ZERO))
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.emission_enabled = true
	paint.emission = Color("ff7a30")
	paint.emission_energy_multiplier = 0.08
	paint.roughness = 0.5
	tool.set_material(paint)
	return tool.commit()


func _streak() -> Mesh:
	var box := BoxMesh.new()
	box.size = Vector3.ONE
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.vertex_color_use_as_albedo = true
	glow.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	box.material = glow
	return box


## Rocks turn to glass too, or a big one would hide the ship.
func see_through(on: bool) -> void:
	var mode := BaseMaterial3D.TRANSPARENCY_ALPHA if on else BaseMaterial3D.TRANSPARENCY_DISABLED
	if _stone.transparency != mode:
		_stone.transparency = mode
		_stone.albedo_color.a = 0.38 if on else 1.0


func clear() -> void:
	_rock_list.clear()
	_shot_list.clear()
	_pod_list.clear()


func rocks(list: PackedFloat32Array) -> void:
	_rock_list = list


func pods(list: PackedFloat32Array) -> void:
	_pod_list = list


func shots(list: PackedFloat32Array) -> void:
	_shot_list = list


## `late` is how far the picture is behind the simulation, `long` how much time
## one picture takes: a fast shot is as long as its way in that time.
func draw_at(time: float, late: float, long: float) -> void:
	# The plan pulls the decks apart; that must not stretch what flies around it.
	var back := (get_parent() as Node3D).transform.basis.inverse() if rooms != null else Basis.IDENTITY
	var count := mini(_rock_list.size() / 10, MOST_ROCKS)
	_rocks.multimesh.visible_instance_count = count
	for n in count:
		var i := n * 10
		var speed := Vector3(_rock_list[i + 4], _rock_list[i + 5], _rock_list[i + 6])
		var at := Vector3(_rock_list[i], _rock_list[i + 1], _rock_list[i + 2]) - speed * late
		var turn := Vector3(_rock_list[i + 7], _rock_list[i + 8], _rock_list[i + 9])
		var basis := Basis.IDENTITY
		if turn.length() > 0.001:
			basis = Basis(turn.normalized(), turn.length() * time)
		_rocks.multimesh.set_instance_transform(n, Transform3D(back * basis.scaled(Vector3.ONE * _rock_list[i + 3]), at))
	count = mini(_shot_list.size() / 8, MOST_SHOTS)
	_shots.multimesh.visible_instance_count = count
	for n in count:
		var i := n * 8
		var speed := Vector3(_shot_list[i + 4], _shot_list[i + 5], _shot_list[i + 6])
		var fast := maxf(speed.length(), 0.1)
		var way := speed / fast
		var what := int(_shot_list[i + 7])
		var length := clampf(fast * long, 0.4, 5.0) if what == 2 else clampf(fast * long, 3.0, 60.0)
		var wide := 0.07 if what == 2 else maxf(_shot_list[i + 3], 0.3)
		var at := Vector3(_shot_list[i], _shot_list[i + 1], _shot_list[i + 2]) - speed * late - way * length * 0.5
		var up := Vector3.UP if absf(way.y) < 0.95 else Vector3.RIGHT
		_shots.multimesh.set_instance_transform(n, Transform3D(Basis.looking_at(way, up) * Basis.from_scale(Vector3(wide, wide, length)), at))
		_shots.multimesh.set_instance_color(n, COLOURS[what])
	count = 0
	for i in range(0, _pod_list.size(), POD):
		if _pod_list[i + 9] > 1.5 or count >= 60:
			continue
		var way := Vector3(_pod_list[i + 3], _pod_list[i + 4], _pod_list[i + 5])
		var at := Vector3(_pod_list[i], _pod_list[i + 1], _pod_list[i + 2]) - Vector3(_pod_list[i + 6], _pod_list[i + 7], _pod_list[i + 8]) * late
		if way.length() < 0.5:
			continue
		if rooms != null:
			# A docked pod hangs on the outer wall of its room, as on the real ship.
			var r := int(_pod_list[i + 12])
			if _pod_list[i + 9] < 0.5 and rooms.has(r):
				var berth: Array = rooms.berth(r, Vector3(_pod_list[i + 13], _pod_list[i + 14], _pod_list[i + 15]))
				at = at.lerp(berth[0], rooms.straight)
				way = way.slerp(berth[1], rooms.straight)
		_pods.multimesh.set_instance_transform(count, Transform3D(back * Basis.looking_at(way, Vector3.UP if absf(way.y) < 0.95 else Vector3.RIGHT), at))
		# Orange with people, white and empty while it waits.
		_pods.multimesh.set_instance_color(count, Color("ff7a1a") if _pod_list[i + 10] > 0.0 else Color("b8a888"))
		count += 1
	_pods.multimesh.visible_instance_count = count
