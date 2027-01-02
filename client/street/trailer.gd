extends RefCounted
## Records a film of the battle: one scene per run, chosen with TAKE. Every scene is
## the real simulation; only the camera and the player's keys follow a script.

const FPS := 30.0

var s: Node
var a: Node
var title: Label
var frame := 0


func _init(street: Node, autoplay: Node) -> void:
	s = street
	a = autoplay


func play() -> void:
	s.hud.show_help = false
	s.hud.visible = false
	title = Label.new()
	title.add_theme_font_size_override("font_size", 30)
	title.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
	title.add_theme_constant_override("outline_size", 10)
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	s.hud.get_parent().add_child(title)
	title.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	title.grow_horizontal = Control.GROW_DIRECTION_BOTH
	title.position.y -= 46
	s.automatic(true)
	# What the player feels belongs in the player's own view only.
	if OS.get_environment("TAKE") != "sense":
		s.senses.visible = OS.get_environment("TAKE") == "nade"
		s.link.send("sense 0")
	await call("_" + OS.get_environment("TAKE"))
	print("CUT end %.3f" % (Engine.get_process_frames() / FPS))
	a._end("film done", 0)


func _begin(text: String) -> void:
	title.text = text
	s._script.erase("eye")
	RenderingServer.render_loop_enabled = true
	await _go(3)
	print("CUT begin %.3f" % (Engine.get_process_frames() / FPS))


## Some frames; `each` gets how far along it is, 0 to 1, and the seconds.
func _go(frames: int, each := Callable()) -> void:
	for i in frames:
		if each.is_valid():
			each.call(float(i) / maxf(frames - 1, 1), i / FPS)
		await s.get_tree().process_frame


## Goes on without drawing until the battle is this old.
func _skip(seconds: float) -> void:
	RenderingServer.render_loop_enabled = false
	while s._now.time < seconds:
		await s.get_tree().process_frame


func _look(eye: Vector3, at: Vector3, more := {}) -> void:
	var d := {eye = eye, at = at}
	d.merge(more)
	s._script = d


func _ease(t: float) -> float:
	return t * t * (3.0 - 2.0 * t)


func _feet() -> Vector3:
	return s._shown.feet


func _turn(yaw: float, pitch: float, firm := 0.15) -> void:
	s.turn(angle_difference(s._yaw, yaw) * firm, (pitch - s._pitch) * firm)


func _face(at: Vector3, firm := 0.2) -> void:
	var d: Vector3 = (at - s._me.camera).normalized()
	_turn(atan2(-d.x, -d.z), asin(d.y), firm)


func _chest(who: int) -> Vector3:
	return s.crowd.on_body(who, 1, Vector3(0, 1.3, 0))


## The whole street from above while both sides spread out.
func _start() -> void:
	_look(Vector3(-41, 10, 24), Vector3(-26, 0, 6))
	await _skip(0.6)
	await _begin("10 against 10. Everybody thinks for themselves")
	await _go(190, func(t, _s): _look(Vector3(-41, 9, 24).lerp(Vector3(-24, 4.5, 15), _ease(t)), Vector3(-26, 0, 6).lerp(Vector3(-8, 0.5, 4), _ease(t))))


## Over a barrier, seen from the side and then from behind.
func _vault() -> void:
	await _skip(0.3)
	await _begin("Climbing by force: jump, arms, weight of gear")
	s._script = {ahead = 1}
	await _go(26, func(_t, _s): _look(Vector3(-25.6, 1.3, 11.6), Vector3(_feet().x * 0.5 - 13.1, 1.0, 7.8), {ahead = 1}))
	s.link.send("jump")
	await _go(75, func(_t, _s): _look(Vector3(-25.6, 1.3, 11.6), Vector3(_feet().x * 0.5 - 13.1, 1.0, 7.8), {ahead = 1, stance = [1, 0, 0]}))
	s._script = {ahead = 1, stance = [1, 0, 0]}
	await _go(60)


## Through a window, and the camera in the room.
func _window() -> void:
	s._yaw = 0.0
	await _skip(0.4)
	await _begin("Through the window. The camera follows inside")
	s._script = {ahead = 1}
	await _go(14)
	s.link.send("jump")
	await _go(70)
	await _go(60, func(_t, _s):
		_turn(-PI * 0.62, -0.03, 0.08)
		s._script = {ahead = 1})
	await _go(50, func(_t, _s):
		_turn(-PI * 1.0, -0.03, 0.10)
		s._script = {stance = [0, 0, 1]})


## Bullets on their way: marks, slow time, a leap aside.
func _sense() -> void:
	s.hud.visible = true
	await _skip(0.5)
	await _begin("Danger sense: time slows before a bullet arrives")
	s._script = {stance = [0, 0, 1]}
	var dodged := 0
	await _go(230, func(_t, secs):
		if s.crowd.all[1].state == 0:
			_face(_chest(2), 0.12)
		var near: bool = s.senses.dangers.any(func(d): return d.kind == 0 and d.miss < 0.5)
		s._script = {side = 1 if int(secs / 1.6) % 2 else -1, stance = [0, 0, 0]}
		if near:
			s.link.send("dodge"))
	dodged += 1


## A grenade, slowly, and what it leaves.
func _grenade() -> void:
	await _skip(0.4)
	_turn(s._yaw, -0.04, 1.0)
	await _skip(0.8)
	await _begin("Grenades: they shout and run, and the ground keeps the crater")
	s._script = {}
	await _go(18)
	s.link.send("throw")
	var bowls: int = s.ground._bowls.size()
	await _go(25)
	var eye := Vector3(-8.5, 2.2, 14.0)
	for i in 260:
		_look(eye, Vector3(-13.5, 0.7, 7.8))
		await s.get_tree().process_frame
		if s.effects.shake > 0.0 or s.ground._bowls.size() > bowls:
			break
	var at: Vector3 = s.ground._bowls[-1].position if s.ground._bowls.size() > bowls else Vector3(-13.5, 0, 7.8)
	print("BOWL ", at)
	at.y = 0.0
	s.set_slow(true, 0)
	await _go(85, func(t, _s): _look(eye, Vector3(-13.5, 0.7, 7.8).lerp(at + Vector3.UP * 0.6, _ease(minf(t * 3.0, 1.0)))))
	s.set_slow(false, 0)
	await _go(60, func(t, _s): _look(eye.lerp(at + Vector3(2.2, 2.2, 2.8), _ease(t)), at + Vector3.UP * lerpf(0.6, 0.0, t)))


## Running somebody over.
func _tackle() -> void:
	await _skip(0.3)
	await _begin("Weight and speed: a sprint knocks people down")
	var eye := Vector3(-6.2, 1.4, 4.3)
	for i in 60:
		_look(eye, Vector3(-6.0, 0.9, 8.5), {ahead = 1, stance = [1, 0, 0]})
		await s.get_tree().process_frame
		if s.crowd.all[1].feet.distance_to(_feet()) < 1.3:
			break
	s.set_slow(true, 0)
	await _go(75, func(t, _s): _look(eye.lerp(Vector3(-4.6, 1.2, 5.2), t), Vector3(-6.0, 0.9, 8.5).lerp(Vector3(-4.6, 0.5, 8.5), t), {ahead = 1 if t < 0.4 else 0, stance = [1, 0, 0]}))
	s.set_slow(false, 0)
	await _go(30, func(_t, _s): _look(Vector3(-4.6, 1.2, 5.2), Vector3(-4.6, 0.5, 8.5)))


## Somebody of the other side at work, out in the open.
func _enemy() -> void:
	_look(Vector3(30, 3, 0), Vector3(20, 1, 0))
	await _skip(float(OS.get_environment("AT")))
	var who := -1
	for k in range(10, s.crowd.all.size()):
		var f: Dictionary = s.crowd.all[k]
		var outside: bool = f.feet.z > -4.0 and f.feet.z < 15.5
		if f.state == 0 and outside and f.kind != "conscript" and (who < 0 or f.feet.x < s.crowd.all[who].feet.x):
			who = k
	print("WHO ", who, " ", s.crowd.all[who].feet)
	await _begin("They plan: cover, flanking, calling to each other")
	var eye := Vector3.ZERO
	var at := Vector3.ZERO
	await _go(210, func(_t, _s):
		var f: Dictionary = s.crowd.all[who]
		var wanted: Vector3 = f.feet + Vector3(3.6, 2.9, 1.6)
		eye = wanted if eye == Vector3.ZERO else eye.lerp(wanted, 0.08)
		at = f.feet if at == Vector3.ZERO else at.lerp(f.feet, 0.1)
		_look(eye, at + Vector3(-3.0, 0.9, -0.6)))


## Wounds from close by.
func _wounds() -> void:
	_look(Vector3(-20, 3, 0), Vector3(-10, 1, 0))
	await _skip(float(OS.get_environment("AT")))
	if OS.get_environment("WHO") == "1":
		for i in 600:
			if s.crowd.all[1].wounds.size() > 1 or s.crowd.all[1].state > 0:
				break
			await s.get_tree().process_frame
	# Whoever has the most wounds and still goes on.
	var who := -1
	for k in range(1, s.crowd.all.size()):
		var f: Dictionary = s.crowd.all[k]
		if f.state < 2 and f.wounds.size():
			print("HURT %d %s %s state %d wounds %d %s" % [k, f.kind, f.voice, f.state, f.wounds.size(), f.feet])
			if who < 0 or f.wounds.size() > s.crowd.all[who].wounds.size():
				who = k
	if OS.get_environment("WHO"):
		who = int(OS.get_environment("WHO"))
	await _begin("Wounds are real holes. What they go through stops working")
	var m: Vector3 = _chest(who)
	var first := float(OS.get_environment("TURN"))
	s.set_slow(true, 0)
	for i in 200:
		var t := i / 200.0
		if t > 0.3 and s._slow:
			s.set_slow(false, 0)
		var hips: Vector3 = s.crowd.on_body(who, 0, Vector3(0, 1.0, 0))
		var head: Vector3 = s.crowd.on_body(who, 2, Vector3(0, 1.6, 0))
		m = m.lerp(hips * 0.4 + head * 0.6, 0.08)
		var turn: float = first + t * 0.9
		_look(Vector3(m.x + 1.9 * cos(turn), m.y + lerpf(0.9, 1.1, t), m.z + 1.9 * sin(turn)), m)
		await s.get_tree().process_frame


## The place after a while.
func _end() -> void:
	_look(Vector3(-1.5, 2.2, 14.5), Vector3(-4, 0.8, 4))
	await _skip(float(OS.get_environment("AT")))
	await _begin("War is hell")
	await _go(195, func(t, _s): _look(Vector3(-1.5, 2.2, 14.5).lerp(Vector3(-1.5, 12, 32), _ease(t)), Vector3(-4, 0.8, 4).lerp(Vector3(-1, 0, 3), _ease(t))))


## A concrete wall: bullets chip it, a blast throws flakes, and they stay around.
func _chips() -> void:
	await _skip(0.4)
	_turn(0.0, -0.02, 1.0)
	await _skip(0.8)
	await _begin("Concrete breaks into flakes")
	s.set_slow(true, 0)
	var spot := Vector3(_feet().x, 1.2, -4.5)
	s._script = {eye = spot + Vector3(2.0, 0.5, 1.6), at = spot, fire = true}
	s.link.send("trigger 1")
	await _go(30)
	s.set_slow(false, 0)
	await _go(35)
	s.link.send("trigger 0")
	s._script.fire = false
	await _go(25)
	s.link.send("wreck %.2f 0.9 %.2f" % [spot.x, spot.z + 0.3])
	s.set_slow(true, 0)
	await _go(50)
	s.set_slow(false, 0)
	await _go(45, func(t, _s): _look(spot + Vector3(2.0, 0.5, 1.6).lerp(Vector3(1.6, 1.2, 3.2), t), spot + Vector3.DOWN * t * 0.8))


## Somebody stands in the open, and the camera rides on the bullet.
func _follow() -> void:
	await _skip(0.4)
	s.automatic(false)
	s.follow_bullets(true, 3)
	var who := 1
	for k in range(1, s.crowd.all.size()):
		if s.crowd.all[k].side == 1:
			who = k
			break
	for i in 40:
		var d: Vector3 = (_chest(who) - s._me.camera).normalized()
		s.turn((atan2(-d.x, -d.z) - s._yaw) * 0.3, (asin(d.y) - s._pitch) * 0.3)
		await s.get_tree().process_frame
	await _begin("V: the camera follows your bullet, 100 times slower")
	s.link.send("trigger 1")
	await _go(2)
	s.link.send("trigger 0")
	await _go(330)


## What is left after people were shot at from close by.
func _hell() -> void:
	_look(Vector3(-7, 2.4, 14.5), Vector3(-2, 0.8, 9))
	await _skip(float(OS.get_environment("AT")))
	await _begin("War is hell")
	await _go(360, func(t, _s): _look(Vector3(-7, 2.4, 14.5).lerp(Vector3(-6, 1.8, 13.5), t), Vector3(-2, 0.7, 9)))


## The same wound in two people without training and two with it, then what it
## leaves on the ground.
func _traces() -> void:
	_look(Vector3(-4.4, 1.7, 12.2), Vector3(-5.6, 0.9, 8.6))
	await _skip(float(OS.get_environment("AT")))
	await _begin("Blood")
	await _go(330, func(t, _s): _look(Vector3(-4.4, 1.7, 12.2).lerp(Vector3(-5.0, 2.6, 10.6), t), Vector3(-5.6, 0.5, 8.6)))


## A kick at a live grenade, and one that is aimed through a window.
func _nade() -> void:
	s.turn(0.0 - s._yaw, -0.25 - s._pitch)
	await _skip(0.4)
	await _begin("K: kick it     G: hold, aim, let go")
	s.link.send("grenade 1")
	await _go(20)
	for i in 20:
		s.turn(0.0, 0.012)
		await s.get_tree().process_frame
	await _go(25)
	s.link.send("grenade 0")
	await _go(75)


## Blind fire over a barrier, then aiming; down on the belly, and C up to the knees.
func _blind() -> void:
	s.turn(-PI / 2.0 - s._yaw, -0.02 - s._pitch)
	s.link.send("cover")
	await _skip(1.6)
	var eye := _feet() + Vector3(1.2, 1.5, -2.6)
	_look(eye, _feet() + Vector3(0.3, 0.8, 0.0))
	await _begin("Fire without aiming: only hands and weapon come out")
	s.trigger(true)
	await _go(60)
	s.trigger(false)
	await _go(30)
	s._script = {stance = [0, 0, 1]}
	await _go(50)
	s._script = {ahead = -1}
	await _go(20)
	s._script = {}
	s.lie_down(true)
	await _go(50, func(_t, _s): _look(_feet() + Vector3(1.2, 1.3, -2.8), _feet() + Vector3(0.0, 0.5, 0.0)))
	s._prone = false
	s._script = {stance = [0, 1, 0]}
	await _go(60, func(_t, _s): _look(_feet() + Vector3(1.2, 1.3, -2.8), _feet() + Vector3(0.0, 0.6, 0.0), {stance = [0, 1, 0]}))


## A wounded friend walks to cover while the player binds the wound.
func _help() -> void:
	s.turn(-PI / 2.0 - s._yaw, -0.02 - s._pitch)
	await _skip(float(OS.get_environment("AT")))
	await _begin("Z: stop the bleeding while your friend walks to cover")
	s.link.send("aid 1")
	await _go(150, func(_t, _s): _look(_feet() + Vector3(-2.6, 1.7, -2.6), _feet() + Vector3(0.0, 0.9, 0.0)))
	s.link.send("aid 0")


## Nothing to see: what a battle sounds like from the middle of it.
func _noise() -> void:
	s.link.send("sense 1")
	s._script = {ahead = 1}
	await _skip(1.0)
	s._script = {}
	await _begin("")
	await _go(int(float(OS.get_environment("AT")) * FPS), func(_t, _s):
		if Engine.get_process_frames() % 40 == 0:
			s.trigger(true)
		elif Engine.get_process_frames() % 40 == 12:
			s.trigger(false)
		if s.senses.health.state or s.senses.health.blood < 4.0:
			s.link.send("mend"))


## Somebody runs past, seen from the side: walking, running, sprinting, sideways, back.
func _strides() -> void:
	await _skip(0.4)
	await _begin("Running on real steps")
	for way in [{ahead = 0.5}, {ahead = 1}, {ahead = 1, stance = [1, 0, 0]}, {side = 1}, {ahead = -1}]:
		await _go(40, func(_t, _s): _look(_feet() + Vector3(0.5, 0.9, 3.6), _feet() + Vector3(0, 0.85, 0), way))


## People one by one, close by: what they look like.
func _people() -> void:
	await _skip(0.1)
	s.link.send("slow 500")
	await _begin("")
	for who in range(1, 7):
		var feet: Vector3 = s.crowd.all[who].feet
		var ahead: Vector3 = s.crowd.all[who].to_barrel
		ahead = Vector3(ahead.x, 0, ahead.z).normalized().rotated(Vector3.UP, [0.0, 0.5, -0.5, 0.3, 1.6, 0.1][who - 1])
		var head: Vector3 = s.crowd.on_body(who, 2, Vector3(0, 1.62, 0))
		_look(head + ahead * 0.75, head)
		await _go(6)
	for who in range(1, 7):
		var feet: Vector3 = s.crowd.all[who].feet
		var ahead: Vector3 = s.crowd.all[who].to_barrel
		ahead = Vector3(ahead.x, 0, ahead.z).normalized().rotated(Vector3.UP, [0.0, 0.9, 2.6, 0.0, 1.6, 0.5][who - 1])
		_look(feet + ahead * 3.0 + Vector3(0, 1.3, 0), feet + Vector3(0, 0.95, 0))
		await _go(6)


## The big rifles: how they are held, and the view through the scope while the hands work.
func _guns() -> void:
	s.hud.visible = true
	await _skip(0.3)
	await _begin("")
	for gun in [4, 5]:
		s.gun(gun)
		s.crowd.all[0].node.visible = true
		s.crowd.all[0].gun_node.visible = true
		await _go(70, func(_t, _s): _look(_feet() + Vector3(1.6, 1.5, 1.9), _feet() + Vector3(0.3, 1.15, 0)))
		s._script = {stance = [0, 0, 1]}
		await _go(40, func(_t, _s): _face(_chest(2), 0.3))
		s.trigger(true)
		await _go(14)
		s.trigger(false)
		await _go(50, func(_t, _s): _face(_chest(2), 0.1))
		s.link.send("reload")
		await _go(40)


## What soft bullets do to people, from close by.
func _softs() -> void:
	s.automatic(false)
	await _skip(0.1)
	await _begin("")
	for who in [1, 2, 3]:
		await _go(5, func(_t, _s): _face(s.crowd.on_body(who, [1, 3, 7][who - 1], [Vector3(0.05, 1.3, 0), Vector3(-0.21, 1.25, 0), Vector3(-0.09, 0.7, 0)][who - 1]), 0.9))
		s.trigger(true)
		await _go(2)
		s.trigger(false)
	s.link.send("slow 8")
	for who in [1, 2, 3]:
		for side in [-1.0, 1.0]:
			await _go(12, func(_t, _s): _look(_chest(who) + Vector3(-1.2 * side, 0.4, 1.0 * side), _chest(who) - Vector3(0, 0.15, 0)))
