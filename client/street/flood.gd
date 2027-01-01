extends MeshInstance3D
## Draws liquid on the ground from one small picture of how deep it is.

var _all: Image
var _picture: ImageTexture
var _paint := ShaderMaterial.new()


func _ready() -> void:
	_paint.shader = preload("res://street/flood.gdshader")
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


func space(w: PackedStringArray) -> void:
	var cell := float(w[3])
	var n := Vector2i(int(w[4]), int(w[5]))
	var plane := PlaneMesh.new()
	plane.size = Vector2(n) * cell
	plane.material = _paint
	mesh = plane
	position = Vector3(float(w[1]) + plane.size.x * 0.5, 0.004, float(w[2]) + plane.size.y * 0.5)
	_all = Image.create(n.x, n.y, false, Image.FORMAT_RGBA8)
	_all.fill(Color(0, 0, 0, 0))
	_picture = ImageTexture.create_from_image(_all)
	_paint.set_shader_parameter("wet", _picture)
	_paint.set_shader_parameter("count", Vector2(n))


func fill(w: PackedStringArray) -> void:
	var n := Vector2i(int(w[3]), int(w[4]))
	var part := Image.create_from_data(n.x, n.y, false, Image.FORMAT_RGBA8, Marshalls.base64_to_raw(w[5]))
	_all.blit_rect(part, Rect2i(Vector2i.ZERO, n), Vector2i(int(w[1]), int(w[2])))
	_picture.update(_all)
