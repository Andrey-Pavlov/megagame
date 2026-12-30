extends Node3D
## The blade itself, drawn exactly where the simulation cuts.

const Models := preload("res://models.gd")

var _steel := Models.paint(Color("dfe6ea"), 0.18, 0.75)
var _gold := Models.paint(Color("b08a3a"), 0.35, 0.6)
var _grip := Models.paint(Color("3a2419"), 0.85)


func build(low: Vector3, high: Vector3, width: float, thick: float) -> void:
	for c in get_children():
		c.queue_free()
	var way := (high - low).normalized()
	var upright := absf(way.y) > 0.5
	var long := (high - low).length()
	var turn := Basis(Vector3.LEFT, way, Vector3.LEFT.cross(way))
	var body := MeshInstance3D.new()
	body.mesh = _blade(long, width, thick)
	body.material_override = _steel
	body.transform = Transform3D(turn, low)
	add_child(body)
	var hilt := Node3D.new()
	hilt.transform = Transform3D(turn, high)
	add_child(hilt)
	_box(hilt, Vector3(0.62, 0.07, 0.09), Vector3.ZERO, _gold)
	_box(hilt, Vector3(0.06, 0.42, 0.05), Vector3(0, 0.24, 0), _grip)
	_box(hilt, Vector3(0.11, 0.11, 0.09), Vector3(0, 0.5, 0), _gold)
	if not upright:
		# Two posts beside the road hold it.
		for end in [low, high]:
			var post := Vector3(end.x + 0.16, 0, end.z)
			_box(self, Vector3(0.16, end.y + 0.12, 0.16), post + Vector3.UP * (end.y + 0.12) / 2, _grip)


func _box(parent: Node3D, size: Vector3, at: Vector3, paint: Material) -> void:
	var mesh := BoxMesh.new()
	mesh.size = size
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.position = at
	node.material_override = paint
	parent.add_child(node)


## A diamond section with a flat middle, and a point at the low end.
func _blade(long: float, width: float, thick: float) -> ArrayMesh:
	var w := width / 2
	var t := thick / 2
	var ring := [Vector3(w, 0, 0), Vector3(w * 0.4, 0, t), Vector3(-w * 0.4, 0, t), Vector3(-w, 0, 0), Vector3(-w * 0.4, 0, -t), Vector3(w * 0.4, 0, -t)]
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	for i in 6:
		var a: Vector3 = ring[i]
		var b: Vector3 = ring[(i + 1) % 6]
		var up := Vector3(0, long, 0)
		for p in [a, a + up, b, b, a + up, b + up, a, b, Vector3(0, -0.2, 0)]:
			tool.add_vertex(p)
	tool.generate_normals()
	_steel.cull_mode = BaseMaterial3D.CULL_DISABLED
	return tool.commit()
