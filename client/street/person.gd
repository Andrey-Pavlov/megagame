extends Node3D
## A low-poly person with a rifle. Only draws: the simulation says where the
## feet, the shoulder and the barrel are.

const Models := preload("res://models.gd")

## Per weapon, from the muzzle back: where the right and the left hand go.
const HOLDS := [
	{shape = "rifle", right = Vector2(-0.655, -0.065), left = Vector2(-0.33, -0.03)},
	{shape = "vector", right = Vector2(-0.335, -0.075), left = Vector2(-0.135, -0.085)},
	{shape = "cutter", right = Vector2(-0.56, -0.10), left = Vector2(-0.27, -0.09)},
	{shape = "pistol", right = Vector2(-0.15, -0.055), left = Vector2(-0.145, -0.075)},
	{shape = "barrett", right = Vector2(-1.07, -0.085), left = Vector2(-0.76, -0.06)},
	{shape = "sniper", right = Vector2(-0.84, -0.075), left = Vector2(-0.52, -0.045)},
]

var _rifle: MeshInstance3D
var _gun := 0
var _shapes := {}
var _parts := {}
var _stride := 0.0


func _ready() -> void:
	_rifle = MeshInstance3D.new()
	add_child(_rifle)
	_shapes = {rifle = Models.rifle(), vector = Models.vector(), cutter = Models.cutter(), pistol = Models.pistol(), barrett = Models.barrett(), sniper = Models.sniper()}
	hold(0)
	var cloth := Models.paint(Color("4b5540"), 0.95)
	var vest := Models.paint(Color("33382d"), 0.95)
	var skin := Models.paint(Color("c69a78"), 0.8)
	var boots := Models.paint(Color("231f1c"), 0.9)
	_limb("chest", 0.17, vest, 1.15)
	_limb("hips", 0.15, cloth, 1.1)
	_limb("head", 0.105, skin)
	_limb("cap", 0.112, vest)
	for s in ["left", "right"]:
		_limb(s + " thigh", 0.082, cloth)
		_limb(s + " shin", 0.062, cloth)
		_limb(s + " foot", 0.05, boots)
		_limb(s + " upper arm", 0.055, cloth)
		_limb(s + " lower arm", 0.045, cloth)
		_limb(s + " hand", 0.045, skin)


func hold(gun: int) -> void:
	_gun = clampi(gun, 0, HOLDS.size() - 1)
	_rifle.mesh = _shapes[HOLDS[_gun].shape]


func _limb(title: String, radius: float, m: Material, wide := 1.0) -> void:
	var c := CapsuleMesh.new()
	c.radius = radius
	c.height = 1.0
	c.radial_segments = 10
	c.rings = 3
	c.material = m
	var n := MeshInstance3D.new()
	n.mesh = c
	n.set_meta("radius", radius)
	n.set_meta("wide", wide)
	add_child(n)
	_parts[title] = n


## Stretch a part from a to b.
func _span(title: String, a: Vector3, b: Vector3, side: Vector3) -> void:
	var n: MeshInstance3D = _parts[title]
	var r: float = n.get_meta("radius")
	var tall := maxf(a.distance_to(b) + 2.0 * r, 2.05 * r)
	# Making a new shape is slow, so small changes are left alone.
	if absf(n.mesh.height - tall) > 0.02:
		n.mesh.height = tall
	var up := (b - a).normalized() if a.distance_to(b) > 0.001 else Vector3.UP
	var z := side.cross(up).normalized()
	var x := up.cross(z)
	n.global_transform = Transform3D(Basis(x * float(n.get_meta("wide")), up, z), (a + b) / 2)


## Where the elbow or knee is: two lengths between two points, bent this way.
func _joint(a: Vector3, b: Vector3, upper: float, lower: float, bend: Vector3) -> Vector3:
	var d := clampf(a.distance_to(b), 0.05, upper + lower - 0.002)
	var way := (b - a).normalized()
	var along := (upper * upper - lower * lower + d * d) / (2.0 * d)
	var out := (bend - way * bend.dot(way)).normalized()
	return a + way * along + out * sqrt(maxf(upper * upper - along * along, 0.0))


func pose(feet: Vector3, low: float, speed: float, shoulder: Vector3, barrel: Vector3, muzzle: Vector3, delta: float) -> void:
	var flat := Vector3(barrel.x, 0, barrel.z).normalized()
	var right := flat.cross(Vector3.UP).normalized()
	var up := right.cross(barrel).normalized()
	_rifle.global_transform = Transform3D(Basis(barrel, up, barrel.cross(up)), muzzle)

	var hip := feet + Vector3.UP * lerpf(0.93, 0.55, low) - flat * 0.04 * (1.0 + 2.0 * low)
	var neck := feet + Vector3.UP * lerpf(1.46, 1.02, low) + flat * 0.05
	_span("hips", hip + Vector3.UP * 0.02, hip + Vector3.UP * 0.14, right)
	_span("chest", hip + Vector3.UP * 0.22, neck - Vector3.UP * 0.12, right)
	var head := neck + Vector3.UP * 0.15 + right * 0.05 + flat * 0.07
	_span("head", head - Vector3.UP * 0.02, head + Vector3.UP * 0.05, right)
	_span("cap", head + Vector3.UP * 0.05, head + Vector3.UP * 0.075, right)

	_stride += speed * delta * 3.4
	var swing := clampf(speed / 3.4, 0.0, 1.5) * 0.24
	for i in 2:
		var name := "left" if i == 0 else "right"
		var s := -1.0 if i == 0 else 1.0
		var phase := _stride + PI * i
		var rest := flat * (0.14 if i == 0 else -0.14) * (1.0 - minf(speed, 1.0)) * (1.0 + low)
		var foot := feet + right * s * 0.12 + rest + flat * sin(phase) * swing \
			+ Vector3.UP * (0.09 + maxf(0.0, cos(phase)) * swing * 0.6)
		var top := hip + right * s * 0.09
		var knee := _joint(top, foot, 0.44, 0.44, flat + right * s * 0.15)
		_span(name + " thigh", top, knee, right)
		_span(name + " shin", knee, foot, right)
		_span(name + " foot", foot - Vector3.UP * 0.04 - flat * 0.04, foot - Vector3.UP * 0.04 + flat * 0.12, right)
		# Right hand on the grip, left hand under the handguard.
		var spot: Vector2 = HOLDS[_gun].right if i else HOLDS[_gun].left
		var hand := muzzle + barrel * spot.x + up * spot.y
		var joint := neck - Vector3.UP * 0.08 + right * s * 0.2
		var elbow := _joint(joint, hand, 0.31, 0.30, Vector3.DOWN + right * s * 0.45)
		_span(name + " upper arm", joint, elbow, right)
		_span(name + " lower arm", elbow, hand - (hand - elbow).normalized() * 0.05, right)
		_span(name + " hand", hand, hand - up * 0.02, right)


## Only the weapon and the hands are left when the camera is this close.
## Nothing: also the weapon is out of the picture, because the eye is behind its scope.
func see_through(on: bool, nothing := false) -> void:
	_rifle.visible = not nothing
	for title in _parts:
		_parts[title].visible = not nothing and (not on or title.ends_with("hand") or title.ends_with("lower arm"))
