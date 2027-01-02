extends Mesh
## Loose triangles that never go to the graphics card: only something that listens to
## shapes, such as the sound library, reads them.

var points := PackedVector3Array()


func _get_surface_count() -> int:
	return 1 if points.size() else 0


func _surface_get_array_len(_surface: int) -> int:
	return points.size()


func _surface_get_array_index_len(_surface: int) -> int:
	return 0


func _surface_get_arrays(_surface: int) -> Array:
	var all := []
	all.resize(Mesh.ARRAY_MAX)
	all[Mesh.ARRAY_VERTEX] = points
	return all


func _surface_get_primitive_type(_surface: int) -> int:
	return Mesh.PRIMITIVE_TRIANGLES


func _surface_get_format(_surface: int) -> int:
	return Mesh.ARRAY_FORMAT_VERTEX


func _surface_get_blend_shape_arrays(_surface: int) -> Array[Array]:
	return []


func _surface_get_lods(_surface: int) -> Dictionary:
	return {}


func _surface_get_material(_surface: int) -> Material:
	return null


func _get_blend_shape_count() -> int:
	return 0


func _get_aabb() -> AABB:
	return AABB(Vector3(-500, -500, -500), Vector3(1000, 1000, 1000))
