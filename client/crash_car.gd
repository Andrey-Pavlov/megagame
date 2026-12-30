extends Node3D
## Draws the car from its joints, so every dent the simulation reports is visible.

const PAINT := Color("d8431f")
const WINDOW := Color("1d2a33")
const LAMP := Color("fff3cf")
const REAR := Color("8f1010")
const UNDER := Color("2a2c2f")

var joints := PackedVector3Array()
var _panels: Array[Dictionary] = []
var _wheels: Array[Dictionary] = []
var _lost := {}
var _mesh := ArrayMesh.new()


func _ready() -> void:
	var body := MeshInstance3D.new()
	body.mesh = _mesh
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	paint.roughness = 0.35
	paint.metallic_specular = 0.6
	paint.cull_mode = BaseMaterial3D.CULL_DISABLED
	body.material_override = paint
	add_child(body)


static func _points(list: PackedFloat32Array) -> PackedVector3Array:
	var points := PackedVector3Array()
	points.resize(list.size() / 3)
	for i in points.size():
		points[i] = Vector3(list[i * 3], list[i * 3 + 1], list[i * 3 + 2])
	return points


func shape(rest: PackedFloat32Array, panels: PackedInt32Array, wheels: PackedFloat32Array) -> void:
	var at := _points(rest)
	var low := at[0]
	var high := at[0]
	for p in at:
		low = low.min(p)
		high = high.max(p)
	for i in range(0, panels.size(), 5):
		var four := [panels[i], panels[i + 1], panels[i + 2], panels[i + 3]]
		var middle: Vector3 = (at[four[0]] + at[four[1]] + at[four[2]] + at[four[3]]) / 4
		var normal: Vector3 = (at[four[1]] - at[four[0]]).cross(at[four[2]] - at[four[0]]).normalized()
		var outer := absf(middle.z - (low.z + high.z) / 2) > (high.z - low.z) * 0.22
		var colour := PAINT
		if panels[i + 4] == 1:
			colour = WINDOW
		elif normal.y < -0.6:
			colour = UNDER
		elif absf(normal.x) > 0.8 and outer and middle.y > low.y + 0.35:
			colour = LAMP if normal.x > 0 else REAR
		elif absf(normal.x) > 0.8 and not outer and middle.y < low.y + 0.4:
			colour = UNDER
		_panels.append({corners = four, colour = colour})
	var rubber := preload("res://models.gd").paint(Color("1b1b1d"), 0.9)
	var steel := preload("res://models.gd").paint(Color("b9bec2"), 0.35, 0.6)
	for i in range(0, wheels.size(), 3):
		var node := Node3D.new()
		for part in [[wheels[i + 1], wheels[i + 2], rubber, 20], [wheels[i + 1] * 0.62, wheels[i + 2] * 1.06, steel, 6]]:
			var tube := CylinderMesh.new()
			tube.top_radius = part[0]
			tube.bottom_radius = part[0]
			tube.height = part[1]
			tube.radial_segments = part[3]
			tube.rings = 0
			var m := MeshInstance3D.new()
			m.mesh = tube
			m.material_override = part[2]
			node.add_child(m)
		add_child(node)
		_wheels.append({joint = int(wheels[i]), node = node})


func restart() -> void:
	_lost.clear()


func lose_panel(id: int) -> void:
	_lost[id] = true


func update(list: PackedFloat32Array, wheels: PackedFloat32Array) -> void:
	joints = _points(list)
	for i in _wheels.size():
		var axle := Vector3(wheels[i * 4], wheels[i * 4 + 1], wheels[i * 4 + 2]).normalized()
		var side := axle.cross(Vector3.UP if absf(axle.y) < 0.9 else Vector3.RIGHT).normalized()
		var turned := Basis(side, axle, side.cross(axle)) * Basis(Vector3.UP, -wheels[i * 4 + 3])
		_wheels[i].node.transform = Transform3D(turned, joints[_wheels[i].joint])


func middle() -> Vector3:
	var sum := Vector3.ZERO
	for p in joints:
		sum += p
	return sum / maxi(joints.size(), 1)


func refresh() -> void:
	if joints.is_empty():
		return
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var colours := PackedColorArray()
	for i in _panels.size():
		if _lost.has(i):
			continue
		var c: Array = _panels[i].corners
		var a := joints[c[0]]
		var b := joints[c[1]]
		var d := joints[c[2]]
		var e := joints[c[3]]
		var colour: Color = _panels[i].colour
		for t in [[a, d, b], [a, e, d]]:
			var normal: Vector3 = (t[2] - t[0]).cross(t[1] - t[0]).normalized()
			for p in t:
				points.append(p)
				normals.append(normal)
				colours.append(colour)
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colours
	_mesh.clear_surfaces()
	if not points.is_empty():
		_mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
