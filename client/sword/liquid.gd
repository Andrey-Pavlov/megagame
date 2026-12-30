extends Node3D
## Draws flying drops, puddles and crumbs of glass exactly where the simulation has them.

const MOST_DROPS := 1500
const MOST_PUDDLES := 400

var _drops := MultiMesh.new()
var _puddles := MultiMesh.new()
var _crumbs := MultiMesh.new()
var _colours := {}


func _init() -> void:
	var ball := SphereMesh.new()
	ball.radius = 0.5
	ball.height = 1.0
	ball.radial_segments = 8
	ball.rings = 4
	var disc := CylinderMesh.new()
	disc.top_radius = 1.0
	disc.bottom_radius = 1.0
	disc.height = 0.002
	disc.radial_segments = 24
	disc.rings = 0
	for part in [[_drops, ball, MOST_DROPS], [_puddles, disc, MOST_PUDDLES]]:
		var many: MultiMesh = part[0]
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.use_colors = true
		many.mesh = part[1]
		many.instance_count = part[2]
		many.visible_instance_count = 0
		var wet := StandardMaterial3D.new()
		wet.vertex_color_use_as_albedo = true
		wet.vertex_color_is_srgb = true
		wet.roughness = 0.08
		wet.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		var node := MultiMeshInstance3D.new()
		node.multimesh = many
		node.material_override = wet
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		node.custom_aabb = AABB(Vector3(-500, -50, -500), Vector3(1000, 200, 1000))
		add_child(node)

	var crumb := BoxMesh.new()
	_crumbs.transform_format = MultiMesh.TRANSFORM_3D
	_crumbs.mesh = crumb
	var glass := StandardMaterial3D.new()
	glass.albedo_color = Color(0.72, 0.88, 0.86)
	glass.roughness = 0.05
	var bits := MultiMeshInstance3D.new()
	bits.multimesh = _crumbs
	bits.material_override = glass
	bits.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	bits.custom_aabb = AABB(Vector3(-500, -50, -500), Vector3(1000, 200, 1000))
	add_child(bits)


func show_crumbs(count: int, places: PackedFloat32Array) -> void:
	if _crumbs.instance_count != count:
		_crumbs.instance_count = count
	if count > 0:
		_crumbs.buffer = places


func name_stuff(id: int, colour: Color) -> void:
	_colours[id] = colour


func show_drops(drops: PackedFloat32Array) -> void:
	var count := mini(drops.size() / 8, MOST_DROPS)
	_drops.visible_instance_count = count
	for i in count:
		var n := i * 8
		var speed := Vector3(drops[n + 3], drops[n + 4], drops[n + 5])
		var size := drops[n + 6]
		# A fast drop looks like a streak.
		var long := size * (1.0 + minf(speed.length() * 0.35, 4.0))
		var up := speed.normalized() if speed.length() > 0.1 else Vector3.UP
		var side := up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.BACK).normalized()
		var thin := size * 0.6
		_drops.set_instance_transform(i, Transform3D(Basis(side * thin, up * long, side.cross(up) * thin), Vector3(drops[n], drops[n + 1], drops[n + 2])))
		_drops.set_instance_color(i, _colours.get(int(drops[n + 7]), Color.WHITE))


func show_puddles(puddles: PackedFloat32Array) -> void:
	var count := mini(puddles.size() / 4, MOST_PUDDLES)
	_puddles.visible_instance_count = count
	for i in count:
		var n := i * 4
		var r := puddles[n + 2]
		_puddles.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3(r, 1, r)), Vector3(puddles[n], 0.001 + 0.00002 * i, puddles[n + 1])))
		_puddles.set_instance_color(i, _colours.get(int(puddles[n + 3]), Color.WHITE))
