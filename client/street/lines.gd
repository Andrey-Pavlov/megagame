extends Node3D
## Debug lines: the path of each bullet coloured by speed, what it went through,
## and how much energy each layer took.

const PATHS := 110
const LABELS := 16
const FASTEST := 720.0

var on := false
var spent := 0.0
var eye := Vector3.ZERO
var _paths := {}          # bullet -> [[point, speed], ...]
var _hits := {}           # bullet -> [hit, ...]
var _order: Array[int] = []
var _mesh := ArrayMesh.new()
var _node := MeshInstance3D.new()
var _labels: Array[Label3D] = []
var _stale := false


func _ready() -> void:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.vertex_color_use_as_albedo = true
	m.no_depth_test = true
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_node.mesh = _mesh
	_node.material_override = m
	_node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_node)
	for i in LABELS:
		var l := Label3D.new()
		l.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		l.no_depth_test = true
		l.pixel_size = 0.0007
		l.font_size = 40
		l.outline_size = 12
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
		l.visible = false
		add_child(l)
		_labels.append(l)


func clear() -> void:
	_paths.clear()
	_hits.clear()
	_order.clear()
	_stale = true


func point(bullet: int, at: Vector3, speed: float) -> void:
	if not _paths.has(bullet):
		_paths[bullet] = []
		_order.append(bullet)
		if _order.size() > PATHS:
			var old: int = _order.pop_front()
			_paths.erase(old)
			_hits.erase(old)
	var path: Array = _paths[bullet]
	# A straight stretch needs only its two ends.
	if path.size() > 1:
		var a: Vector3 = path[-2][0]
		var b: Vector3 = path[-1][0]
		if a.distance_to(b) < 6.0 and (b - a).angle_to(at - b) < 0.004:
			path.pop_back()
	path.append([at, speed])
	_stale = true


func hit(bullet: int, h: Dictionary) -> void:
	_hits.get_or_add(bullet, []).append(h)
	_stale = true


## For a moment: one line with a label, here.
func sample(at: Vector3) -> void:
	show_lines(true)
	point(-1, at, 700.0)
	point(-1, at + Vector3(1, 0.5, 0), 300.0)
	hit(-1, {entry = at, exit = at, before = 1000.0, after = 500.0, stuck = false, name = "0123456789", stuff = "abcdefghijklmnopqrstuvwxyz"})


func show_lines(yes: bool) -> void:
	on = yes
	visible = yes
	_stale = true


static func tint(speed: float) -> Color:
	var s := clampf(speed / FASTEST, 0.0, 1.0)
	return Color.from_hsv(lerpf(0.62, 0.0, s), 0.9, 1.0)


const READABLE := 5.0


func _process(_delta: float) -> void:
	if on:
		# From further away the list on the right of the screen is easier to read.
		for l in _labels:
			l.visible = l.text != "" and l.position.distance_to(eye) < READABLE
	spent = 0.0
	if not on or not _stale:
		return
	var begun := Time.get_ticks_usec()
	_stale = false
	var points := PackedVector3Array()
	var colours := PackedColorArray()
	var add := func(a: Vector3, b: Vector3, ca: Color, cb: Color):
		points.append_array([a, b])
		colours.append_array([ca, cb])
	for bullet in _order:
		var path: Array = _paths[bullet]
		for i in path.size() - 1:
			add.call(path[i][0], path[i + 1][0], tint(path[i][1]), tint(path[i + 1][1]))
		for h in _hits.get(bullet, []):
			for p in [h.entry, h.exit]:
				var c := Color.WHITE if p == h.entry else Color("ff50d0")
				for axis in [Vector3.RIGHT, Vector3.UP, Vector3.BACK]:
					add.call(p - axis * 0.02, p + axis * 0.02, c, c)
	_mesh.clear_surfaces()
	if points.size() > 1:
		var data := []
		data.resize(Mesh.ARRAY_MAX)
		data[Mesh.ARRAY_VERTEX] = points
		data[Mesh.ARRAY_COLOR] = colours
		_mesh.add_surface_from_arrays(Mesh.PRIMITIVE_LINES, data)
	var last: Array = _hits.get(_order.back(), []) if _order.size() else []
	for i in LABELS:
		_labels[i].text = ""
		if i < last.size():
			var h: Dictionary = last[i]
			_labels[i].position = h.entry + Vector3.UP * (0.04 + 0.035 * (i % 4))
			_labels[i].text = "%s  %s J" % [h.stuff, "stopped," if h.stuck else "-%d" % (h.before - h.after)]
			if h.stuck:
				_labels[i].text = "%s  stopped, -%d J" % [h.stuff, h.before]
	spent = (Time.get_ticks_usec() - begun) / 1000.0
