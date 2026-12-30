extends Node3D
## The 3D view. Draws what the simulation reports, at true scale. It never
## works anything out for itself. x runs from the rifle to the gel, y is up.

const Models := preload("res://models.gd")
const TUBE := preload("res://tube.gdshader")
const TABLE := 0.75          ## Height of the lowest gel block's underside.
const LANE_SIDE := 0.40      ## Each farther lane stands this much further back...
const LANE_UP := 0.22        ## ...and this much higher, like seats in a stadium.
const EVENT_TEXT := {"started_tumbling": "starts to tumble", "turned_sideways": "sideways",
	"left_block": "leaves", "stopped_in_block": "stops"}

var state: Node
var _lanes: Array[Dictionary] = []
var _round := -1
var _rifle := Models.rifle()
var _bullet := Models.bullet()
var _camera := Camera3D.new()
var _range := Node3D.new()

var _turn := 0.0
var _tilt := 0.0
var _away := 3.0
var _look_at := Vector3.ZERO
var _focus := -1


func _ready() -> void:
	add_child(_range)
	_camera.fov = 40
	_camera.near = 0.04
	_camera.far = 1600
	add_child(_camera)

	var sky := Environment.new()
	sky.background_mode = Environment.BG_COLOR
	sky.background_color = Color("cfd9dc")
	sky.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	sky.ambient_light_color = Color("dfe8ec")
	sky.ambient_light_energy = 0.55
	sky.fog_enabled = true
	sky.fog_light_color = Color("cfd9dc")
	sky.fog_density = 0.0015
	var world := WorldEnvironment.new()
	world.environment = sky
	add_child(world)

	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-52, 28, 0)
	sun.light_energy = 0.9
	add_child(sun)

	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(2400, 800)
	ground.mesh = plane
	ground.material_override = Models.paint(Color("8b9a86"), 1.0)
	add_child(ground)


## Bring the picture up to date. Called at most once per drawn frame.
func refresh() -> void:
	if _round != state.round_number or _lanes.size() != state.blocks.size():
		_build()
	for i in _lanes.size():
		_update_lane(_lanes[i], state.blocks[i])


func _build() -> void:
	var same_layout: bool = _lanes.size() == state.blocks.size() and not _lanes.is_empty() \
		and is_equal_approx(_lanes[0].thickness, state.blocks[0].thickness)
	_round = state.round_number
	for child in _range.get_children():
		child.free()
	_lanes = []
	for i in state.blocks.size():
		_lanes.append(_build_lane(state.blocks[i], i, state.blocks.size()))
	if not same_layout:
		reset_camera()


func _part(parent: Node3D, mesh: Mesh, pos := Vector3.ZERO, material: Material = null) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.position = pos
	part.material_override = material
	parent.add_child(part)
	return part


func _box(size: Vector3) -> BoxMesh:
	var mesh := BoxMesh.new()
	mesh.size = size
	return mesh


func _label(parent: Node3D, text: String, pos: Vector3, size := 0.05) -> Label3D:
	var label := Label3D.new()
	label.text = text
	label.position = pos
	label.font_size = 48
	label.pixel_size = size / 48
	label.outline_size = 14
	label.modulate = Color("1b2529")
	label.outline_modulate = Color("f1f5f4")
	label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.render_priority = 6
	label.outline_render_priority = 5
	parent.add_child(label)
	return label


func _build_lane(b: Dictionary, index: int, count: int) -> Dictionary:
	var h: float = b.height
	var place := count - 1 - index   # the nearest shot stands in front
	var root := Node3D.new()
	root.position = Vector3(0, TABLE + h / 2 + place * LANE_UP, -place * LANE_SIDE)
	_range.add_child(root)

	var floor_y := -root.position.y
	var stand := h / 2 + floor_y
	_part(root, _box(Vector3(b.thickness + 0.12, -h / 2 - floor_y, LANE_SIDE)),
		Vector3(b.thickness / 2, (floor_y - h / 2) / 2, 0), Models.paint(Color("6d7b80").lightened(place * 0.05)))
	assert(stand < 0)

	_part(root, _rifle, Vector3(-b.distance, 0, 0))
	_part(root, _box(Vector3(0.03, -floor_y - 0.03, 0.03)),
		Vector3(-b.distance - 0.33, (floor_y - 0.03) / 2, 0), Models.paint(Color("55666c")))

	var count_slices := roundi(b.thickness / b.slice)
	var image := Image.create(count_slices, 1, false, Image.FORMAT_RGBAF)
	var texture := ImageTexture.create_from_image(image)
	var tube := Models.tube(count_slices, h / 2, b.slice)
	# Drawn from the inside out, so everything shows through the gel.
	_part(root, tube, Vector3.ZERO, _tube_paint(texture, b, 3, Color(0.72, 0.36, 0.08, 0.20), 1))
	_part(root, tube, Vector3.ZERO, _tube_paint(texture, b, 2, Color(1.0, 0.95, 0.84, 0.55), 2, 0.25))
	_part(root, tube, Vector3.ZERO, _tube_paint(texture, b, 1, Color(0.52, 0.13, 0.07, 0.75), 3))

	var gel := Models.paint(Color(1.0, 0.72, 0.26, 0.34), 0.15)
	gel.render_priority = 4
	var size := Vector3(b.thickness, h, h)
	_part(root, _box(size), Vector3(b.thickness / 2, 0, 0), gel)
	_part(root, Models.edges(size, Color("a06c1c")))

	var bullet := _part(root, _bullet)
	bullet.visible = false
	var spark_mesh := SphereMesh.new()
	spark_mesh.radius = 1.0
	spark_mesh.height = 2.0
	spark_mesh.radial_segments = 10
	spark_mesh.rings = 5
	var spark_paint := Models.paint(Color("c02a12"))
	spark_paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var spark := _part(root, spark_mesh, Vector3.ZERO, spark_paint)
	spark.visible = false
	var trail_paint := Models.paint(Color("b8683a"))
	trail_paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var trail := _part(root, ImmediateMesh.new(), Vector3.ZERO, trail_paint)

	if count > 1:
		_label(root, state.distance_name(b), Vector3(b.thickness + 0.11, 0, h / 2), 0.075)
	else:
		for cm in range(0, roundi(b.thickness * 100) + 1, 10):
			_label(root, "%d cm" % cm, Vector3(cm / 100.0, -h / 2 - 0.025, h / 2 + 0.01), 0.022)
	return {root = root, image = image, texture = texture, bullet = bullet, spark = spark,
		trail = trail, trail_size = 0, last = -1, thickness = b.thickness, events = 0, single = count == 1}


func _tube_paint(texture: Texture2D, b: Dictionary, channel: int, colour: Color, order: int, glow := 0.0) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = TUBE
	m.render_priority = order
	m.set_shader_parameter("slices", texture)
	m.set_shader_parameter("channel", channel)
	m.set_shader_parameter("slice_size", b.slice)
	# A hair inside the block, so the two surfaces never flicker.
	m.set_shader_parameter("half_block", Vector2.ONE * (b.height / 2 - 0.0005))
	m.set_shader_parameter("colour", colour)
	m.set_shader_parameter("glow", glow)
	return m


func _update_lane(lane: Dictionary, b: Dictionary) -> void:
	if not b.fresh.is_empty():
		var image: Image = lane.image
		for i in b.fresh:
			var s: Dictionary = b.slices[i]
			image.set_pixel(i, 0, Color(s.centre, s.cut, s.radius, s.widest))
			lane.last = maxi(lane.last, i)
		# Slices not reached yet wait at the height of the newest one.
		for i in range(lane.last + 1, image.get_width()):
			image.set_pixel(i, 0, Color(b.slices[lane.last].centre, 0, 0, 0))
		lane.texture.update(image)
		b.fresh.clear()

	var known: bool = not b.bullet.is_empty() and b.bullet.flight != "gone"
	var far: bool = known and b.bullet.x < -b.distance * 0.02 - 0.3 and not lane.single
	lane.bullet.visible = known
	lane.spark.visible = far
	if known:
		var pos := Vector3(b.bullet.x, b.bullet.y, 0)
		lane.bullet.position = pos
		lane.bullet.rotation.z = b.bullet.angle
		lane.spark.position = pos
		# Far away a bullet is too small to see, so a marker takes its place.
		lane.spark.scale = Vector3.ONE * maxf(0.006, _camera.global_position.distance_to(lane.root.position + pos) * 0.004)

	if lane.trail_size != b.trail.size() and b.trail.size() > 1:
		lane.trail_size = b.trail.size()
		var line: ImmediateMesh = lane.trail.mesh
		line.clear_surfaces()
		line.surface_begin(Mesh.PRIMITIVE_LINE_STRIP)
		for p in b.trail:
			line.surface_add_vertex(Vector3(p.x, p.y, 0))
		line.surface_end()

	while lane.single and lane.events < b.events.size():
		var e: Dictionary = b.events[lane.events]
		lane.events += 1
		if EVENT_TEXT.has(e.kind):
			var up: float = b.height / 2 + {"started_tumbling": 0.16, "turned_sideways": 0.10}.get(e.kind, 0.04)
			_label(lane.root, "%s\n%.0f cm, %.0f m/s" % [EVENT_TEXT[e.kind], e.depth * 100, e.speed],
				Vector3(clampf(e.depth, 0, b.thickness), up, 0), 0.022)


func reset_camera() -> void:
	look_at_lane(-1)


## Look at one lane, or at all of them with -1.
func look_at_lane(index: int) -> void:
	if _lanes.is_empty():
		return
	_focus = index
	if _lanes.size() == 1:
		_look_at = _lanes[0].root.position + Vector3(_lanes[0].thickness / 2 - 0.16, 0.0, 0)
		_turn = -22
		_tilt = 16
		_away = 1.15 + _lanes[0].thickness
	elif index < 0:
		_look_at = (_lanes[0].root.position + _lanes[-1].root.position) / 2
		_look_at += Vector3(_lanes[0].thickness / 2, 0.0, 0)
		_turn = -30
		_tilt = 20
		_away = 3.1 + _lanes[0].thickness * 0.9
	else:
		_look_at = _lanes[index].root.position + Vector3(_lanes[index].thickness / 2, 0.08, 0)
		_turn = -20
		_tilt = 18
		_away = 0.75 + _lanes[index].thickness
	_place_camera()


func turn(by: Vector2) -> void:
	_turn -= by.x * 0.3
	_tilt = clampf(_tilt + by.y * 0.3, -5, 88)
	_place_camera()


func zoom(factor: float) -> void:
	_away = clampf(_away * factor, 0.25, 40)
	_place_camera()


func _place_camera() -> void:
	var back := Vector3(0, 0, _away).rotated(Vector3.RIGHT, -deg_to_rad(_tilt)).rotated(Vector3.UP, deg_to_rad(_turn))
	var pos := _look_at + back
	pos.y = maxf(pos.y, 0.1)
	_camera.look_at_from_position(pos, _look_at)
	# Centre the picture in the part of the window that no panel covers.
	_camera.h_offset = -0.23 * _away if _lanes.size() > 1 else 0.0
	_camera.v_offset = -0.045 * _away if _lanes.size() > 1 else 0.0


## For the self-test: does the picture hold exactly what the simulation sent?
func matches_state() -> bool:
	refresh()
	for i in _lanes.size():
		var b: Dictionary = state.blocks[i]
		if b.slices.is_empty():
			return false
		for n in b.slices:
			var shown: Color = _lanes[i].image.get_pixel(n, 0)
			var sent: Dictionary = b.slices[n]
			if absf(shown.r - sent.centre) > 1e-5 or absf(shown.g - sent.cut) > 1e-5 or absf(shown.a - sent.widest) > 1e-5:
				return false
	return true
