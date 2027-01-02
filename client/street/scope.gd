extends ColorRect
## The view through a telescopic sight. Where the weapon points comes from the simulation;
## here it only becomes a round picture that moves with it.

var _paint := ShaderMaterial.new()
var _eye := Vector2.ZERO
var _was := Vector2(0.5, 0.5)


func _ready() -> void:
	_paint.shader = preload("res://street/scope.gdshader")
	material = _paint
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE
	visible = false


## There: how far the eye is behind the scope. Mark: where it points, in the picture. Back: how far
## the kick pushed it towards the eye (m).
func show_view(there: float, mark: Vector2, back: float, delta: float) -> void:
	visible = there > 0.35
	if not visible:
		_was = mark / size
		return
	var at := mark / size
	# The head follows the weapon a moment later, and until then it looks past the lens.
	var speed := (at - _was) / maxf(delta, 1e-3)
	_was = at
	_eye = _eye.lerp((speed * 0.10).limit_length(0.55), 1.0 - exp(-9.0 * delta))
	_eye += ((at - Vector2(0.5, 0.5)) * 0.5 - _eye * 0.2) * minf(6.0 * delta, 1.0)
	_paint.set_shader_parameter("centre", at)
	_paint.set_shader_parameter("eye", _eye)
	_paint.set_shader_parameter("radius", lerpf(0.30, 0.45, there) * (1.0 + 3.0 * back))
	_paint.set_shader_parameter("there", there)
	_paint.set_shader_parameter("wide", size.x / maxf(size.y, 1.0))
