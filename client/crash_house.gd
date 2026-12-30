extends Node3D
## Draws all solid pieces the simulation reports: the standing house and curb in
## chunks, and everything that broke off as separate things that move.

const SOLID := preload("res://solid.gdshader")
const CHUNK := 2.6     ## Standing parts are drawn in chunks of this size, in metres.
const GLASS := "glass"

## piece number -> {body, glass, points, normals, colours, chunk}
var pieces := {}
var _first := {}
var _first_bodies := {}
var _homes := {}      ## body number -> {node, chunks: {place: {pieces, solid, glass}}}
var _stale := {}      ## chunks to draw again: [body, place] -> true
var _names := {}
var _paint := ShaderMaterial.new()
var _glass := StandardMaterial3D.new()


func _ready() -> void:
	_paint.shader = SOLID
	_glass.albedo_color = Color(0.62, 0.80, 0.88, 0.38)
	_glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_glass.roughness = 0.1
	_glass.cull_mode = BaseMaterial3D.CULL_DISABLED


## Opens a view through the walls to the car, or closes it.
func see_inside(on: bool, eye: Vector3, car: Vector3) -> void:
	_paint.set_shader_parameter("see_inside", on)
	_paint.set_shader_parameter("eye", eye)
	_paint.set_shader_parameter("car", car)


func name_stuff(id: int, text: String) -> void:
	_names[id] = text


func add_piece(id: int, body: int, stuff: int, faces: PackedFloat32Array) -> void:
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var colours := PackedColorArray()
	var middle := Vector3.ZERO
	var at := 0
	while at < faces.size():
		var count := int(faces[at])
		var colour := Color8(stuff, 255 if faces[at + 1] > 0.5 else 0, 0)
		at += 2
		var a := Vector3(faces[at], faces[at + 1], faces[at + 2])
		var b := Vector3(faces[at + 3], faces[at + 4], faces[at + 5])
		middle = a
		var normal := Vector3.ZERO
		var start := points.size()
		for i in range(2, count):
			var c := Vector3(faces[at + i * 3], faces[at + i * 3 + 1], faces[at + i * 3 + 2])
			normal += (b - a).cross(c - a)
			# Godot wants the front clockwise.
			points.append(a)
			points.append(c)
			points.append(b)
			b = c
		normal = normal.normalized()
		for i in points.size() - start:
			normals.append(normal)
			colours.append(colour)
		at += count * 3
	var place := Vector3i((middle / CHUNK).floor())
	pieces[id] = {body = body, glass = _names.get(stuff, "") == GLASS, points = points,
		normals = normals, colours = colours, place = place}
	_put(id, body)


## Remember the finished house, to go back to at each new crash.
func keep_first() -> void:
	_first = pieces.duplicate()
	for id in _first:
		_first_bodies[id] = _first[id].body


func restart() -> void:
	for home in _homes.values():
		home.node.free()
	_homes.clear()
	_stale.clear()
	pieces = _first.duplicate()
	for id in pieces:
		pieces[id].body = _first_bodies[id]
		_put(id, pieces[id].body)


func _put(id: int, body: int) -> void:
	var piece: Dictionary = pieces[id]
	piece.body = body
	if not _homes.has(body):
		var node := Node3D.new()
		add_child(node)
		_homes[body] = {node = node, chunks = {}}
	var chunks: Dictionary = _homes[body].chunks
	# Loose things are drawn whole; only what stands is big enough to divide.
	var place: Vector3i = piece.place if body < 2 else Vector3i.ZERO
	if not chunks.has(place):
		chunks[place] = {pieces = {}, solid = null, glass = null}
	chunks[place].pieces[id] = true
	_stale[[body, place]] = true


func _take(id: int) -> void:
	var piece: Dictionary = pieces[id]
	if not _homes.has(piece.body):
		return
	var place: Vector3i = piece.place if piece.body < 2 else Vector3i.ZERO
	var home: Dictionary = _homes[piece.body]
	home.chunks[place].pieces.erase(id)
	_stale[[piece.body, place]] = true


func remove_pieces(ids: PackedInt32Array) -> void:
	for id in ids:
		if pieces.has(id):
			_take(id)
			pieces.erase(id)


func break_off(body: int, ids: PackedInt32Array) -> void:
	for id in ids:
		if pieces.has(id):
			_take(id)
			_put(id, body)


func move(list: PackedFloat32Array) -> void:
	for i in range(0, list.size(), 8):
		var body := int(list[i])
		if _homes.has(body):
			_homes[body].node.transform = Transform3D(
				Basis(Quaternion(list[i + 4], list[i + 5], list[i + 6], list[i + 7]).normalized()),
				Vector3(list[i + 1], list[i + 2], list[i + 3]))


## Draw again what changed. Called once per drawn frame.
func refresh() -> void:
	for key in _stale:
		if not _homes.has(key[0]):
			continue
		var home: Dictionary = _homes[key[0]]
		var chunk: Dictionary = home.chunks[key[1]]
		for glass in [false, true]:
			_draw(home, chunk, glass)
		if chunk.pieces.is_empty():
			home.chunks.erase(key[1])
			if home.chunks.is_empty() and key[0] > 1:
				home.node.free()
				_homes.erase(key[0])
	_stale.clear()


func _draw(home: Dictionary, chunk: Dictionary, glass: bool) -> void:
	var slot := "glass" if glass else "solid"
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var colours := PackedColorArray()
	for id in chunk.pieces:
		var piece: Dictionary = pieces[id]
		if piece.glass == glass:
			points.append_array(piece.points)
			normals.append_array(piece.normals)
			colours.append_array(piece.colours)
	if points.is_empty():
		if chunk[slot] != null:
			chunk[slot].free()
			chunk[slot] = null
		return
	if chunk[slot] == null:
		chunk[slot] = MeshInstance3D.new()
		chunk[slot].mesh = ArrayMesh.new()
		chunk[slot].material_override = _glass if glass else _paint
		home.node.add_child(chunk[slot])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colours
	var mesh: ArrayMesh = chunk[slot].mesh
	mesh.clear_surfaces()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
