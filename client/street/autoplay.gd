extends Node
## Plays the scene by itself: "-- --selftest" checks it, "-- --film" records it.
## It only presses the same buttons a player has.

@onready var s: Node = get_parent()


func _ready() -> void:
	get_tree().create_timer(900 if s._film else 100).timeout.connect(func(): _end("too slow", 1))
	while not s._loaded or s._me.is_empty():
		await get_tree().process_frame
	await _frames(20)
	if "--first" in OS.get_cmdline_user_args() or "--cold" in OS.get_cmdline_user_args():
		await _first()
	elif "--hear" in OS.get_cmdline_user_args():
		var wrong := await _hear()
		_end(wrong if wrong != "" else "walls muffle, holes let sound through", int(wrong != ""))
	elif "--bench" in OS.get_cmdline_user_args():
		await _bench()
	elif "--costs" in OS.get_cmdline_user_args():
		await _costs()
	elif "--stills" in OS.get_cmdline_user_args():
		await _stills()
	elif s._film and s.battle:
		await load("res://street/trailer.gd").new(s, self).play()
	elif s._film:
		await _play_film()
	elif s.battle:
		await _check_battle()
	else:
		await _check()


func _frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame


func _end(text: String, code: int) -> void:
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


## Turns until the mark is on this point.
func _aim(target: Vector3, frames := 40, firm := 0.25) -> void:
	for i in frames:
		var from: Vector3 = s._me.camera
		var d := (target - from).normalized()
		s.turn((atan2(-d.x, -d.z) - s._yaw) * firm, (asin(d.y) - s._pitch) * firm)
		await get_tree().process_frame


func _tap(target: Vector3) -> void:
	await _aim(target)
	s.trigger(true)
	await _frames(3)
	s.trigger(false)
	await _frames(4)
	while s._now.flying:
		await get_tree().process_frame
	await _frames(12)


## Waits until this is so. False: it took too long.
func _until(what: Callable, seconds := 12.0) -> bool:
	var end := Time.get_ticks_msec() + seconds * 1000.0
	while Time.get_ticks_msec() < end:
		if what.call():
			return true
		await get_tree().process_frame
	return false


## Fights like a player would, with every key once.
func _check_battle() -> void:
	RenderingServer.render_loop_enabled = false
	var c: Node = s.crowd
	var g := func() -> Dictionary: return s.senses.gear
	if c.all.size() != 20 or c.all[0].node.mesh == null:
		return _end("the people are not drawn", 1)
	if not await _until(func(): return s.sounds._voices.size() == s.sounds.LOUD.size() and not s.sounds._voices.shriek.is_empty()):
		return _end("no voices", 1)
	# Somebody shouts next to the player, and forty shots fall at once.
	var near: Vector3 = s._camera.global_position + Vector3(2, 0, 0)
	s.sounds.voice("shout", near, 1.0, 1.0, 1.0)
	for i in 40:
		s.sounds.shot_at(near, 1.0)
	var heard: Array = s.sounds._groups.voices.filter(func(one): return one.p.playing and one.p.stream in s.sounds._voices.shout)
	if heard.is_empty() or s.sounds._groups.around.filter(func(one): return one.p.playing).is_empty():
		return _end("shots cut off a voice", 1)
	# Both languages have words for everything, and a line stops where it ends.
	for tongue in ["en", "ru"]:
		for what in c.Words.WORDS.en:
			if c.Words.WORDS[tongue].get(what, []).is_empty():
				return _end("no %s words for %s" % [tongue, what], 1)
	var line: Array = ["ru", 1] + c.Words.WORDS.ru.grenade[0][1][1]
	s.sounds.say(line, near, -8.0, 1.0, 0.0)
	var talks := func(): return s.sounds._groups.words.any(func(one): return one.p.playing and one.p.stream == s.sounds._spoken.ru_1)
	if not await _until(talks) or not await _until(func(): return not talks.call(), 6.0):
		return _end("the Russian line does not play to its end", 1)
	# The whole fight goes on past real walls, and the same line must be heard there.
	s.acoustic(1)
	if s.hearing:
		if not await _until(s.sounds.acoustics.awake):
			return _end("the sound library does not start", 1)
		await _frames(5)
		s.sounds.say(line, near, -8.0, 1.0, 0.0)
		var through := func(): return s.sounds._groups.words.any(func(one): return one.p.playing and one.what == s.sounds._spoken.ru_1)
		if not await _until(through) or not await _until(func(): return not through.call(), 15.0):
			return _end("the Russian line does not play past real walls", 1)
	s._script = {stance = [0, 0, 1]}
	s.trigger(true)
	if not await _until(func(): return g.call().rounds < 25):
		return _end("the player's rifle does not fire", 1)
	s.trigger(false)
	s.link.send("reload")
	if not await _until(func(): return g.call().busy.begins_with("reloading")) or not await _until(func(): return g.call().rounds == 30):
		return _end("no new magazine", 1)
	s.link.send("swap 1")
	if not await _until(func(): return g.call().weapon.begins_with("pistol") and g.call().busy == ""):
		return _end("no pistol", 1)
	s.link.send("swap 0")
	s.gun(5)
	if not await _until(func(): return g.call().weapon.begins_with("awm") and g.call().busy == ""):
		return _end("no sniper rifle", 1)
	s._script = {stance = [0, 0, 1]}
	if not await _until(func(): return s.scope.visible and s._camera.fov < 20.0):
		return _end("no view through the scope", 1)
	s.trigger(true)
	if not await _until(func(): return g.call().busy == "waiting"):
		return _end("the bolt does not wait for the trigger", 1)
	s.trigger(false)
	if not await _until(func(): return g.call().busy == "" and g.call().rounds == 4):
		return _end("the bolt was not worked", 1)
	s.gun(0)
	await _until(func(): return g.call().weapon.begins_with("ak") and g.call().busy == "")
	s._script = {stance = [0, 0, 0]}
	s.lie_down(true)
	if not await _until(func(): return s._me.camera.y - s._me.feet.y < 0.8):
		return _end("does not lie down", 1)
	s.lie_down(false)
	await _until(func(): return s._me.camera.y > 1.5)
	var from: Vector3 = s._me.feet
	s._script = {side = 1}
	await _frames(3)
	s.link.send("dodge")
	await _until(func(): return s._me.feet.distance_to(from) > 0.8, 4.0)
	if s._me.feet.distance_to(from) < 0.8:
		return _end("no dodge", 1)
	s._script = {}
	s.link.send("cover")
	if not await _until(func(): return s.senses.sides.cover):
		return _end("no cover", 1)
	# Somebody may have been hit by now.
	s.link.send("mend")
	if not await _until(func(): return s.senses.health.state == 0 and s.senses.health.blood > 0.99):
		return _end("not healed", 1)
	# The danger sense slows time near a burning grenade, and this waits in real seconds.
	s.link.send("sense 0")
	s.link.send("throw")
	if not await _until(func(): return s.ground._bowls.size() > 0, 30.0):
		return _end("no crater drawn; awake %d, arms %s, hand %d, %d grenades, me at %s, busy %s, time %.2f, slower %.1f" % [s.senses.health.state, s.senses.health.arms, s.senses.arc.state, s.senses.gear.grenades, s._me.feet, s.senses.gear.busy, s._now.time, s._now.slower], 1)
	if not await _until(func(): return c.all.any(func(f): return not f.wounds.is_empty()) and c._next_splat > 0, 20.0):
		return _end("nobody bleeds", 1)
	# Something bad for the player.
	s.link.send("sense 0")
	for i in 8:
		s.link.send("wreck %.2f 0.6 %.2f" % [s._me.feet.x + 1.1, s._me.feet.z + 0.3])
		await _frames(10)
	if not await _until(func(): return s.senses.health.blood < 0.995 or s.senses.health.state > 0, 15.0):
		return _end("the player does not get hurt", 1)
	print("the player: ", s.senses.body_text().replace("\n", ", "), " ringing ", s.senses.health.ringing)
	s.link.send("reset")
	await _frames(30)
	if not await _until(func(): return s.crowd.all.size() == 20 and s.senses.health.state == 0 and s.ground._bowls.is_empty() and s.senses.sides.east == 10):
		return _end("no new battle", 1)
	if s.hearing:
		if not await _until(func(): return s.sounds.acoustics.triangles() > 5000):
			return _end("the new city does not count for the sound", 1)
		s.acoustic(0)
		await _frames(10)
	_end("fired, reloaded, changed weapons, lay down, dodged, took cover, threw, bled and started again", 0)


func _check() -> void:
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	s.lines.show_lines(true)
	for t in [Vector3(0.4, 0.7, 0.83), Vector3(1.4, 0.5, 0.82), Vector3(-1.85, 0.4, 0.82), Vector3(3.85, 1.3, -3.4)]:
		await _tap(t)
	if s._bullets.size() != 4:
		return _end("%d bullets instead of 4" % s._bullets.size(), 1)
	if s.solids.damaged < 5:
		return _end("only %d damaged solids drawn" % s.solids.damaged, 1)
	if s.effects._streams.is_empty():
		return _end("no leak drawn", 1)
	# Follow a bullet in slow motion, then fire again, at every speed.
	for pace in [2, 3, 4]:
		s.follow_bullets(true, pace)
		for n in 2:
			var before: int = s._latest
			s.trigger(true)
			await _frames(2)
			s.trigger(false)
			if not await _until(func(): return s._latest > before, 2.0):
				return _end("no new shot after a bullet was followed (slow motion %d)" % pace, 1)
			if not await _until(func(): return s._camera.position.distance_to(s._bullets[s._mine].node.position) < 0.5, 2.0):
				return _end("the camera does not follow the bullet", 1)
	s.follow_bullets(false, 3)
	await _until(func(): return not s._now.flying)
	# The other weapons.
	s.gun(1)
	await _frames(30)
	s.load_other()
	await get_tree().create_timer(0.6).timeout
	await _tap(Vector3(0.4, 0.7, 0.83))
	if s._holds.round != ".45 hollow point" or s._bullets.size() != 11:
		return _end("the other weapon did not fire", 1)
	s.gun(2)
	await _frames(30)
	var solid_count: int = s.solids.solids.size()
	s.trigger(true)
	for i in 300:
		await get_tree().process_frame
		if s._holds.beam:
			break
	if not s._holds.beam:
		return _end("no beam", 1)
	await _aim(Vector3(1.9, 0.7, 0.83), 60, 0.05)
	s.trigger(false)
	await _frames(20)
	if s.solids.solids.size() < solid_count + 5:
		return _end("the beam cut nothing", 1)
	s.link.send("throw")
	var until := Time.get_ticks_msec() + 9000
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		if s.effects.shake > 0.0:
			break
	if s.effects.shake <= 0.0:
		return _end("no blast", 1)
	# While the pieces fly: to the old physics and back. The picture goes on.
	for new in [false, true]:
		s.physics(new)
		await _frames(20)
		if s.new_physics != new or s._now.is_empty():
			return _end("no picture after the physics changed", 1)
	s.teleport(2)
	await _frames(20)
	if absf(s._me.feet.z - 200.0) > 0.1:
		return _end("teleport failed", 1)
	s.acoustic(1)
	s.link.send("reset")
	# Building everything anew takes longer on a busy PC.
	if not await _until(func(): return s.solids.damaged == 0 and s.solids.solids.size() >= 10000):
		return _end("repair failed", 1)
	s.teleport(0)
	await _frames(20)
	var deaf := await _hear()
	if deaf != "":
		return _end(deaf, 1)
	_end("shot, cut, blown up, leaked, teleported and repaired" + (", and walls muffle what is heard" if s.sounds.Acoustics.there() else ", with simple sound only"), 0)


## A television plays in the house. The brick wall makes it dull, the shut window a
## little, and when somebody shoots the window out it is clear. Gives back what is wrong,
## or nothing.
func _hear() -> String:
	if not s.sounds.Acoustics.there():
		return ""
	if not await _until(func(): return s.sounds.television != null and s.sounds.television.playing):
		return "the television is silent"
	s.acoustic(1)
	var tv: AudioStreamPlayer3D = s.sounds.television
	if not await _until(func(): return s.sounds.acoustics._dirty.is_empty() and tv.playing):
		return "the walls never became part of the sound"
	print("SOUND %d triangles in %d pieces, building them took at most %.1f ms of a picture" % [s.sounds.acoustics.triangles(), s.sounds.acoustics._nodes.size(), s.sounds.acoustics.most_spent])
	s.sounds.acoustics.most_spent = 0.0
	var wall: Dictionary = await _through(Vector3(-4.26, 2.98, -1.5), tv)
	var pane := Vector3(0.2, 1.5, -3.46)
	var eye := tv.position + (pane - tv.position) * 2.3
	var shut: Dictionary = await _through(eye, tv)
	s.gun(0)
	await _frames(30)
	for i in 12:
		await _tap(pane + Vector3(0.14 * (i % 3) - 0.14, 0.13 * (i / 3) - 0.2, 0.0))
	var open: Dictionary = await _through(eye, tv)
	print("SOUND repairing took at most %.1f ms of a picture" % s.sounds.acoustics.most_spent)
	if wall.occlusion > 0.05 or wall.transmission[0] > 0.55 or wall.transmission[2] > 0.05:
		return "the wall does not muffle"
	if shut.occlusion > 0.05 or shut.transmission[2] < 2.0 * wall.transmission[2]:
		return "a shut window does not sound better than a wall"
	if open.occlusion < 0.3:
		return "without its glass the window is still shut (%.2f)" % open.occlusion
	s.acoustic(0)
	await _frames(30)
	tv = s.sounds.television
	return "" if tv.playing and not tv.has_method("get_outputs") else "the simple sound did not come back"


## What comes through from there, heard at this place.
func _through(eye: Vector3, from: AudioStreamPlayer3D) -> Dictionary:
	s._script.eye = eye
	s._script.at = from.position
	await get_tree().create_timer(1.5).timeout
	var h: Dictionary = s.sounds.Acoustics.heard(from)
	print("SOUND seen %.2f, low %.4f, middle %.4f, high %.4f" % [h.occlusion, h.transmission[0], h.transmission[1], h.transmission[2]])
	return h


func _play_film() -> void:
	s.hud.show_help = false
	s._script = {side = 1}
	await _frames(35)
	s._script = {side = -1}
	await _frames(35)
	s._script = {stance = [0, 0, 1]}
	await _aim(Vector3(-0.5, 0.62, 0.83), 25)
	# A burst in real time, across the doors.
	s.trigger(true)
	for i in 50:
		await _aim(Vector3(-0.5 + 0.042 * i, 0.62, 0.83), 1)
	s.trigger(false)
	await _frames(35)
	s.lines.show_lines(true)
	await _frames(50)
	# One shot in slow motion, watched from behind the bullet.
	s.automatic(false)
	s.follow_bullets(true, 3)
	await _tap(Vector3(0.2, 1.12, 0.73))
	await _frames(20)
	s.follow_bullets(false, 3)
	s.set_slow(true, 1)
	await _tap(Vector3(1.38, 0.52, 0.82))
	s.set_slow(false, 1)
	await _tap(Vector3(1.32, 0.50, 0.82))
	await _tap(Vector3(-1.85, 0.42, 0.82))
	s.lines.show_lines(false)
	s._script = {ahead = 1}
	await _aim(Vector3(0.6, 0.5, 0.0), 75)
	s._script = {}
	await _frames(60)
	s.lines.show_lines(true)
	s.teleport(1)
	s._script = {stance = [0, 0, 1]}
	await _aim(Vector3(0.4, 0.8, 0.8), 40)
	s.set_slow(true, 0)
	await _tap(Vector3(0.4, 0.8, 0.8))
	await _frames(30)
	_end("film done", 0)


## A few pictures, to check how things look. They go to the folder in STILLS.
func _still(title: String, eye := Vector3.ZERO, at := Vector3.ZERO) -> void:
	var before: Dictionary = s._script
	if eye != Vector3.ZERO:
		s._script = {eye = eye, at = at}
	# Nothing is drawn while the scene only plays, which is much quicker.
	RenderingServer.render_loop_enabled = true
	await _frames(4)
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(OS.get_environment("STILLS").path_join(title + ".png"))
	RenderingServer.render_loop_enabled = false
	s._script = before


func _battle() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	await _still("1 start")
	await _still("2 team", Vector3(-24.5, 1.7, 8.5), Vector3(-29, 1.0, 9))
	await _still("3 person", Vector3(-26.4, 1.5, 7.0), Vector3(-28, 1.15, 7.8))
	var i := 4
	for n in 8:
		var until: float = s._now.time + 1.6
		var frames := 0
		while s._now.time < until and frames < 500:
			frames += 1
			await get_tree().process_frame
		if n == 0:
			s.link.send("wreck -22 0.05 8")
		# Whoever bleeds most is worth looking at, everybody once.
		var who := -1
		for k in s.crowd.all.size():
			var f: Dictionary = s.crowd.all[k]
			if not f.has("seen") and f.wounds.size() and (who < 0 or f.wounds.size() > s.crowd.all[who].wounds.size()):
				who = k
		if who >= 0:
			var f: Dictionary = s.crowd.all[who]
			f.seen = true
			var at: Vector3 = s.crowd.on_body(who, 0, Vector3(0, 1.1, 0))
			print("STILL %d: %d %s %s state %d, %d wounds, at %.1f s" % [i, who, f.kind, f.voice, f.state, f.wounds.size(), s._now.time])
			await _still("%d %s" % [i, f.kind], at + Vector3(0.7, 1.5, 1.3), at)
		if n % 3 == 1:
			await _still("%d me" % i)
		i += 1
	# The player as well: hit in many ways.
	for f in s.crowd.all:
		f.erase("seen")
	for k in 3:
		s.link.send("wreck %.2f 0.3 %.2f" % [s._me.feet.x + 2.4, s._me.feet.z - 1.0 + k])
	await _frames(40)
	await _still("97 me")
	await _frames(120)
	await _still("98 me")
	await _still("99 crater", Vector3(-20.4, 1.4, 9.4), Vector3(-22, 0, 8))


func _walk_to(x: float, z: float) -> void:
	for i in 1500:
		var d := Vector2(x - s._me.feet.x, z - s._me.feet.z)
		if d.length() < 0.25:
			break
		s._yaw = lerp_angle(s._yaw, atan2(-d.x, -d.y), 0.2)
		s._script = {ahead = 1}
		await get_tree().process_frame
	s._script = {}


## Over the barrier ahead, seen from the side.
func _climb() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s._script = {ahead = 1}
	await _frames(25)
	s.link.send("jump")
	for i in 11:
		var feet: Vector3 = s._me.feet
		s._script = {ahead = 1, eye = Vector3(-26.5, 1.3, 11.3), at = Vector3(-26.3, 0.9, 7.8)}
		await _still("%02d" % i, Vector3(-26.5, 1.3, 11.3), Vector3(-26.3, 0.9, 7.8))
		print("STILL %d %s %s" % [i, feet, s._muscles])
		await _frames(3)


func _inside() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	var i := 1
	for p in [[2.9, 5.0], [2.9, -2.6], [2.9, -4.6], [2.0, -5.2], [0.0, -5.4], [-2.6, -5.4]]:
		await _walk_to(p[0], p[1])
		await _frames(25)
		await _still("%d" % i)
		i += 1
		if i > 3:
			s._yaw += PI * 0.8
			await _frames(50)
			await _still("%d" % i)
			i += 1


func _stills() -> void:
	if OS.get_environment("SET") == "climb":
		await _climb()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "inside":
		await _inside()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "battle":
		await _battle()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "rooms":
		await _rooms()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "roof":
		await _roof()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "cloth":
		await _cloth()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "fire":
		await _burn()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "bullets":
		await _spent()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "wood":
		await _wood()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "liquid":
		await _liquid()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "smoke":
		await _smoke()
		return _end("stills done", 0)
	if OS.get_environment("SET") == "arms":
		await _arms()
		return _end("stills done", 0)
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s._script = {stance = [0, 0, 1]}
	s.automatic(false)
	for i in 7:
		await _pop(Vector3(-0.35 + 0.11 * i, 0.58 + 0.03 * (i % 3), 0.83))
	for i in 3:
		await _pop(Vector3(-2.9 + 0.2 * i, 1.3 + 0.2 * (i % 2), -3.4))
	for i in 24:
		await _pop(Vector3(3.72 + 0.05 * (i % 6), 1.25 + 0.06 * (i / 6), -3.4))
	await _pop(Vector3(0.45, 1.2, 0.6))
	await _frames(60)
	await _still("1 car", Vector3(1.6, 1.5, 3.2), Vector3(0.2, 0.6, 0))
	await _still("2 holes", Vector3(-0.3, 0.75, 1.25), Vector3(-0.1, 0.62, 0.84))
	await _still("3 far side", Vector3(0.0, 1.1, -2.0), Vector3(0.0, 0.7, -0.8))
	await _still("4 wall", Vector3(3.4, 1.5, -2.5), Vector3(3.8, 1.3, -3.4))
	await _still("5 inside", Vector3(1.9, 1.6, -6.0), Vector3(3.6, 0.9, -3.6))
	await _still("6 window", Vector3(-2.4, 1.6, -2.2), Vector3(-2.7, 1.5, -3.4))
	await _still("7 between", Vector3(-0.5, 1.6, -2.6), Vector3(0.6, 0.0, -1.4))
	_end("stills done", 0)


func _rooms() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	await _frames(60)
	await _still("1 living", Vector3(-3.6, 1.9, -4.0), Vector3(-0.6, 0.6, -7.2))
	await _still("2 tv", Vector3(-3.4, 1.6, -8.4), Vector3(0.5, 0.7, -5.0))
	await _still("3 kitchen", Vector3(1.2, 1.7, -4.4), Vector3(2.6, 0.8, -8.9))
	await _still("4 car", Vector3(-0.75, 1.25, 0.35), Vector3(0.7, 0.7, -0.2))
	await _still("5 boot", Vector3(-2.9, 1.7, 1.6), Vector3(-1.5, 0.4, 0.0))
	for t in [Vector3(-0.4, 0.86, -6.1), Vector3(-0.3, 0.86, -6.2), Vector3(0.6, 0.9, -5.2), Vector3(-0.55, 0.86, -5.95), Vector3(-0.5, 1.3, -8.9)]:
		await _pop(t)
	await _frames(60)
	await _still("6 shot", Vector3(-2.2, 1.7, -4.2), Vector3(-0.2, 0.7, -6.6))


func _roof() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	await _frames(60)
	await _still("1 outside", Vector3(3.5, 5.2, 3.5), Vector3(0.0, 2.6, -5.0))
	await _still("2 far", Vector3(3, 2, 60), Vector3(0, 1.5, 0))
	await _still("3 attic", Vector3(-3.6, 3.1, -6.0), Vector3(3.0, 3.6, -6.6))
	await _still("4 glass", Vector3(-1.9, 1.5, 3.0), Vector3(0.2, 1.0, 0.0))
	for t in [Vector3(0.6, 3.4, -4.3), Vector3(-0.6, 3.4, -4.3), Vector3(-0.4, 1.2, 0.7), Vector3(-2.4, 1.6, -3.45), Vector3(0.6, 1.25, 0.6)]:
		await _pop(t)
	await _frames(120)
	await _still("5 shot", Vector3(3.5, 5.2, 3.5), Vector3(0.0, 2.6, -5.0))
	await _still("6 glass shot", Vector3(-0.5, 1.7, 3.4), Vector3(0.0, 1.0, 0.0))


func _cloth() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	await _frames(200)
	await _still("1 rack", Vector3(-3.0, 1.7, -5.6), Vector3(-1.6, 1.0, -8.8))
	await _still("2 curtains", Vector3(-1.8, 1.7, -8.0), Vector3(-0.9, 1.3, -3.7))
	await _still("3 washing", Vector3(5.2, 1.7, -1.2), Vector3(6.6, 1.1, -4.6))
	await _still("4 coats", Vector3(1.3, 1.7, -4.2), Vector3(3.8, 1.0, -6.0))
	for t in [Vector3(5.9, 1.3, -4.5), Vector3(5.8, 1.5, -4.5), Vector3(6.0, 1.0, -4.5), Vector3(6.7, 1.5, -4.5)]:
		await _pop(t)
	await _still("5 shot", Vector3(5.6, 1.6, -2.6), Vector3(6.1, 1.3, -4.6))
	s.link.send("throw")
	await _frames(400)
	await _still("6 outside", Vector3(-1.0, 1.7, 1.2), Vector3(-1.0, 1.5, -3.5))


func _burn() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	for t in [Vector3(-1.85, 0.4, 0.82), Vector3(-1.8, 0.37, 0.82), Vector3(-1.9, 0.38, 0.82)]:
		await _pop(t)
	s.gun(2)
	await _frames(200)
	await _aim(Vector3(-1.9, 1.5, -3.8), 30)
	s.trigger(true)
	await _frames(30)
	s.trigger(false)
	await _aim(Vector3(-1.75, 0.0, 1.3), 30)
	s.trigger(true)
	await _frames(12)
	s.trigger(false)
	await _frames(60)
	await _still("1 petrol", Vector3(-3.6, 1.7, 5.0), Vector3(-1.0, 0.6, 0.0))
	await _frames(500)
	await _still("2 window", Vector3(-3.4, 1.7, 1.2), Vector3(-2.0, 1.6, -3.8))
	await _frames(900)
	await _still("3 inside", Vector3(-0.9, 1.7, -8.2), Vector3(-2.4, 1.6, -3.8))
	await _still("4 car", Vector3(3.0, 1.7, 4.0), Vector3(-0.5, 0.8, 0.0))
	await _frames(1500)
	await _still("5 house", Vector3(5.0, 3.0, 8.0), Vector3(-0.5, 2.0, -3.0))
	print("draws ", RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), " sim behind? ", s._now)


func _liquid() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	for t in [Vector3(-1.85, 0.4, 0.82), Vector3(-1.8, 0.37, 0.82), Vector3(2.0, 0.45, 0.8), Vector3(1.3, 0.30, 0.82), Vector3(1.4, 0.28, 0.82)]:
		await _pop(t)
	await _frames(200)
	await _still("1 soon", Vector3(-2.6, 1.3, 3.2), Vector3(-1.6, 0.2, 0.8))
	await _frames(1500)
	await _still("2 later", Vector3(-2.6, 1.6, 4.2), Vector3(-1.2, 0.0, 0.8))
	await _still("3 front", Vector3(3.2, 1.5, 3.4), Vector3(1.8, 0.0, 0.8))


func _smoke() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	await _aim(Vector3(3.6, 1.4, -3.4), 30)
	s.trigger(true)
	await _frames(100)
	s.trigger(false)
	await _still("1 wall")
	await _frames(240)
	await _still("2 inside", Vector3(-1.0, 1.6, -8.0), Vector3(3.6, 1.2, -3.6))
	await _aim(Vector3(0.6, 3.2, 0.8), 30)
	s.link.send("throw")
	for i in 400:
		await get_tree().process_frame
		if s.effects.shake > 0.0:
			break
	await _frames(20)
	await _still("3 blast", Vector3(4.0, 2.0, 7.0), Vector3(0.0, 1.0, -1.0))
	await _frames(300)
	await _still("4 later", Vector3(4.0, 2.0, 7.0), Vector3(0.0, 1.0, -1.0))
	await _frames(600)
	await _still("5 much later", Vector3(4.0, 2.0, 7.0), Vector3(0.0, 1.0, -1.0))


func _arms() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s._script = {stance = [0, 0, 1]}
	s.load_other()
	await _frames(30)
	for i in 4:
		await _pop(Vector3(-0.35 + 0.16 * i, 0.62, 0.83))
	s.gun(1)
	await _frames(30)
	await _still("1 vector", Vector3(1.6, 1.6, 10.6), Vector3(0.2, 1.3, 12.0))
	await _still("2 soft", Vector3(-0.3, 0.75, 1.25), Vector3(-0.1, 0.62, 0.84))
	s.gun(2)
	await _frames(30)
	await _aim(Vector3(-5.5, 0.2, -3.4), 30)
	s.trigger(true)
	for i in 200:
		var d: Vector3 = (Vector3(-5.5 + 0.03 * i, 0.2 + 0.036 * i, -3.4) - s._me.camera).normalized()
		s.turn(atan2(-d.x, -d.z) - s._yaw, asin(d.y) - s._pitch)
		await get_tree().process_frame
		if i == 90:
			await _still("3 beam")
	s.trigger(false)
	await _frames(200)
	await _still("4 slid", Vector3(-1.0, 3.0, 9.0), Vector3(0.0, 2.5, -4))
	s._script = {}
	await _aim(Vector3(0.6, 2.2, 0.8), 30)
	s.link.send("throw")
	var until := Time.get_ticks_msec() + 9000
	while Time.get_ticks_msec() < until:
		await get_tree().process_frame
		if s.effects.shake > 0.0:
			break
	s.lines.show_lines(true)
	await _still("5 blast")
	await _frames(100)
	s.lines.show_lines(false)
	s.gun(0)
	await _frames(40)
	for i in 5:
		await _pop(Vector3(3.44, 1.0 + 0.16 * i, -4.0))
	await _frames(40)
	await _still("7 wood", Vector3(3.0, 1.35, -3.2), Vector3(3.44, 1.3, -3.95))
	await _still("6 after", Vector3(3.2, 2.2, 5.0), Vector3(0.5, 0.8, -1))


## What bullets look like after different hits, seen from a hand away.
func _spent() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s.allow_fog(false)
	s._script = {stance = [0, 0, 1]}
	# Real bullets from this scene, ten times as big and side by side: whole on
	# the left, then after wood, the car, the road and brick.
	var from := Vector3(-3.0, 1.5, 20.0)
	for row in 4:
		s.gun(row / 2)
		if row % 2 == 1:
			s.load_other()
		await _frames(30)
		var column := 0
		for at: Vector3 in [Vector3.ZERO, Vector3(3.2, 1.2, -4.0), Vector3(0.6, 0.7, 0.8), Vector3(0.6, 0.0, 6.0), Vector3(3.95, 1.3, -3.4)]:
			var copy := MeshInstance3D.new()
			if at == Vector3.ZERO:
				copy.mesh = s._shapes.get(s._holds.round.replace(" ", "_") + "0")
			else:
				await _pop(at)
				await _frames(120)
				copy.mesh = s._bullets[s._latest].node.mesh
			s.add_child(copy)
			copy.position = from + Vector3(0.36 * (column - 2), 0.3 - 0.2 * row, 0.0)
			copy.basis = Basis(Vector3(0.5, 0.0, 1.0).normalized(), 0.0).scaled(Vector3.ONE * 10.0)
			copy.rotate_x(0.5)
			column += 1
	s.hud.visible = false
	await _still("1 bullets", from + Vector3(0.0, 0.0, 1.2), from)


## What a blast does to wood, seen from close by, in slow motion.
func _wood() -> void:
	Engine.max_fps = 60
	s.hud.show_help = false
	RenderingServer.render_loop_enabled = false
	s.automatic(false)
	s.allow_fog(false)
	s._script = {stance = [0, 0, 1]}
	for i in 9:
		await _pop(Vector3(3.44 + 0.03 * (i % 3), 1.1 + 0.02 * (i / 3), -4.0))
	await _still("1 door", Vector3(3.0, 1.35, -3.0), Vector3(3.44, 1.1, -3.95))
	s.link.send("teleport 3")
	await _frames(20)
	s._script.ahead = 1
	s._script.side = 1
	await _frames(20)
	s._script.ahead = 0
	s._script.side = 0
	s.link.send("wreck -0.3 1.7 -6.2")
	await _frames(3)
	s.link.send("slow 30")
	await _frames(60)
	await _still("2 soon", Vector3(-2.4, 1.5, -7.6), Vector3(-0.3, 2.6, -5.9))
	await _frames(500)
	await _still("3 later", Vector3(-2.4, 1.5, -7.6), Vector3(-0.3, 2.6, -5.9))
	s.link.send("slow 1")
	await _frames(500)
	await _still("4 end", Vector3(-2.4, 1.5, -7.6), Vector3(-0.3, 2.6, -5.9))
	await _still("5 up", Vector3(0.6, 0.8, -8.0), Vector3(-0.5, 2.7, -6.0))
	await _still("6 attic", Vector3(-3.6, 3.1, -6.0), Vector3(1.0, 3.1, -6.4))


func _pop(target: Vector3) -> void:
	await _aim(target, 14, 0.6)
	s.trigger(true)
	await _frames(2)
	s.trigger(false)
	await _frames(12)


## What each part of the picture costs: the time of a whole picture, with that
## part left out. Without a graphics card the numbers are big, but in proportion.
func _costs() -> void:
	RenderingServer.render_loop_enabled = false
	s.hud.show_help = false
	s._script = {stance = [0, 0, 1]}
	for i in 5:
		await _pop(Vector3(3.6 + 0.05 * i, 1.4, -3.4))
	s.gun(2)
	await _frames(100)
	await _aim(Vector3(-1.75, 2.76, -3.47), 30)
	s.trigger(true)
	await _frames(70)
	s.trigger(false)
	await _frames(400)
	s._script.eye = Vector3(3.0, 1.8, 7.0)
	s._script.at = Vector3(0.0, 1.5, -2.0)
	s.link.send("slow 1000")
	await _frames(20)
	RenderingServer.render_loop_enabled = true
	var parts := {all = func(_on: bool) -> void: pass,
		shadow = func(on: bool) -> void: s._sun.shadow_enabled = on,
		edges = func(on: bool) -> void: get_viewport().msaa_3d = Viewport.MSAA_2X if on else Viewport.MSAA_DISABLED,
		smoke = func(on: bool) -> void: s.smoke.scale = s.smoke.scale if on else Vector3.ZERO,
		fire = func(on: bool) -> void: s.fire.visible = on,
		solids = func(on: bool) -> void: s.solids.visible = on,
		again = func(_on: bool) -> void: pass}
	for k in parts:
		var size: Vector3 = s.smoke.scale
		parts[k].call(false)
		await _frames(2)
		var begun := Time.get_ticks_usec()
		await _frames(5)
		var info := func(n): return RenderingServer.get_rendering_info(n)
		print("COST without %-7s %6.1f ms, %d things, %d triangles" % [k, (Time.get_ticks_usec() - begun) / 5000.0,
			info.call(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), info.call(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)])
		parts[k].call(true)
		s.smoke.scale = size
	for level in [0, 5, 4, 5, 3, 2, 1, 5]:
		s.quality(level)
		await _frames(2)
		var begun := Time.get_ticks_usec()
		await _frames(5)
		print("COST at picture level %-9s %6.1f ms" % [s.LEVEL_NAMES[level], (Time.get_ticks_usec() - begun) / 5000.0])
	print("flames ", s.fire._places.size(), " smoke ", s.smoke.scale)
	_end("costs done", 0)


## How long the screen's own work takes per picture, before and while shooting.
func _bench() -> void:
	Engine.max_fps = 60
	if "--real" in OS.get_cmdline_user_args():
		s.acoustic(1)
	RenderingServer.render_loop_enabled = false
	if s.battle:
		s._script = {stance = [0, 0, 1]}
		for part in 5:
			s.trigger(true)
			await _measure("from %3.0f s " % s._now.time, 390, false)
			s.trigger(false)
			s.link.send("reload")
			await _measure("   more   ", 390, false)
		return _end("bench done", 0)
	await _aim(Vector3(-0.9, 0.7, 0.83), 60)
	await _measure("still    ", 120, false)
	s.trigger(true)
	await _measure("shooting ", 420, true)
	s.trigger(false)
	await _measure("afterwards", 120, false)
	await _aim(Vector3(0.6, 2.2, 0.8), 30)
	s.link.send("throw")
	await _measure("blast    ", 420, false)
	s.gun(2)
	await _aim(Vector3(-1.75, 2.76, -3.47), 30)
	s.trigger(true)
	await _frames(70)
	s.trigger(false)
	await _measure("fire     ", 900, false)
	_end("bench done, %d solids damaged" % s.solids.damaged, 0)


## The longest picture around the first shot, the first blast and the first fire.
func _first() -> void:
	RenderingServer.render_loop_enabled = true
	s.quality(5)
	await _longest("nothing", 25)
	s.trigger(true)
	await _longest("shot   ", 25)
	s.trigger(false)
	await _longest("after  ", 25)
	s.link.send("throw")
	await _longest("blast  ", 60)
	s.gun(2)
	s.trigger(true)
	await _longest("beam   ", 60)
	s.trigger(false)
	s.quality(0)
	await _longest("best   ", 12)
	s.quality(1)
	await _longest("second ", 12)
	_end("first done", 0)


func _longest(title: String, frames: int) -> void:
	var all := []
	for i in frames:
		var begun := Time.get_ticks_usec()
		await get_tree().process_frame
		all.append((Time.get_ticks_usec() - begun) / 1000.0)
	var worst: float = all.max()
	all.sort()
	print("FIRST %s usual %.0f ms, longest %.0f ms" % [title, all[frames / 2], worst])


func _measure(title: String, frames: int, sweep: bool) -> void:
	var all := {}
	var gaps := []
	var clock := 0.0
	var world: float = s._now.time
	var last := Time.get_ticks_usec()
	for i in frames:
		if sweep:
			s.turn((-0.0022 if i % 210 < 105 else 0.0022), 0.00012)
		await get_tree().process_frame
		gaps.append((Time.get_ticks_usec() - last) / 1000.0)
		clock += gaps[-1] / 1000.0
		last = Time.get_ticks_usec()
		var spent: Dictionary = s.spent.duplicate()
		spent.reading = s.link.spent
		spent.lines = s.lines.spent
		spent.total = 0.0
		for k in spent:
			if k != "total":
				spent.total += spent[k]
		for k in spent:
			all.get_or_add(k, []).append(spent[k])
	var text := title
	for k in all:
		var list: Array = all[k]
		text += "   %s %.2f / %.1f" % [k, list.reduce(func(a, b): return a + b, 0.0) / frames, list.max()]
	print(text, "   (ms, average / worst)")
	# The pictures that came late, and what took long in them.
	var late := range(frames).filter(func(i): return gaps[i] > 20.0)
	late.sort_custom(func(a, b): return gaps[a] > gaps[b])
	for i in late.slice(0, 3):
		print("   late: %.1f ms, of which %s" % [gaps[i], ", ".join(all.keys().map(func(k): return "%s %.1f" % [k, all[k][i]]))])
	gaps.sort()
	print("   picture to picture: middle %.1f, 1 in 100 %.1f, longest %.1f ms, %d of %d over 25 ms; the scene ran %.1f times slower" % [
		gaps[frames / 2], gaps[frames * 99 / 100], gaps[-1], gaps.filter(func(g): return g > 25.0).size(), frames, clock / maxf(s._now.time - world, 0.001)])
	var info := func(k): return RenderingServer.get_rendering_info(k)
	print("   %d things drawn, %d triangles" % [info.call(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), info.call(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)])
