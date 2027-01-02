extends Node3D
## The street scene: sends what the player does, draws what the simulation says.

const Warm := preload("res://street/warm.gd")
const Models := preload("res://models.gd")
const Person := preload("res://street/person.gd")
const Effects := preload("res://street/effects.gd")
const Lines := preload("res://street/lines.gd")
const Flood := preload("res://street/flood.gd")
const Fire := preload("res://street/fire.gd")
const Cloth := preload("res://street/cloth.gd")
const Smoke := preload("res://street/smoke.gd")
const Sounds := preload("res://street/sounds.gd")
const Crowd := preload("res://street/crowd.gd")
const Senses := preload("res://street/senses.gd")
const Scope := preload("res://street/scope.gd")
const Ground := preload("res://street/ground.gd")
const Flakes := preload("res://street/flakes.gd")
const Diary := preload("res://street/diary.gd")

const PLACES := [12, 100, 200]
const OUTFITS := ["Light", "Medium", "Heavy"]
const SLOWNESS := [5, 20, 100, 500, 2000]
const HEARING := ["Sound simple (0)", "Sound past real walls (0)", "Sound past real walls, for headphones (0)"]
const MOUSE := 0.0022

@onready var link: Node = $Link
@onready var solids: Node3D = $Solids
@onready var hud: Control = $Layer/Hud

var person: Node3D
var effects: Node3D
var lines: Node3D
var sounds: Node
var smoke: Node3D
var cloth: Node3D
var fire: Node3D
var flood: Node3D

## Only in the battle: other people, and what the player feels.
var battle := false
var crowd: Node3D
var senses: Control
var ground: Node3D
var flakes: Node3D
var _prone := false
var diary: Node
var _senses_on := true
var _over := ""

var _camera := Camera3D.new()
var _sun := DirectionalLight3D.new()
var _yaw := 0.0
var _pitch := -0.04
var _look_sent := Vector2(INF, INF)
var _walk_sent := ""
var _stance_sent := ""
var _me := {}
var _shown := {}
const TONGUES := [["en", "ru"], ["ru", "en"], ["ru", "ru"], ["en", "en"]]
var _tongues := 0
var _outfit := 1
var _muscles := {fresh = 1.0, mass = 92.0, climbs = false, failures = 0}
var _failed := ""
var _failed_for := 0.0
var _breath_at := 0.0
var _clock := 0.0
var _now := {time = 0.0, slower = 1.0, flying = false, running = true, heat = 90.0, steam = 0.0, smoke = 0.0}
var _tanks := {}
var _bullets := {}
var _latest := -1
var _shapes := {}          # kind and stage of flattening -> mesh
var _last_hits: Array = []
var _shot_energy := 0.0
var _slow := false
var _pace := 2
var _automatic := true
var _ride := false
var _ride_pace := 2
var _mine := -1
var _ride_hold := 0.0
var _online := false
## Milliseconds spent on the last picture, for the speed check.
var spent := {}
var _film := false
var _loaded := false
var _preparing := false
## The best picture this PC could keep up with. Tried again only once.
var _ceiling := 0
var _script := {}          # filled by the self test and the film
var _place := 12
var _quality := 0
var _mean := 0.016
## Seconds between two states of the simulation, and since the last one.
var _gap := 0.017
var _state_age := 0.0
var _since := 0.0
var _patience := 10.0
var _went_up := false
var burns := true
var foggy := true
## How sound travels, see acoustics.gd.
var hearing := 0
## Loose things moved by the new physics, or by the old ones?
var new_physics := true
var _by_itself := true
var scope: ColorRect
var _holds := {gun = 0, name = "AK-103", round = "", beam = false, scope = 1.0, rise = 0.0, action = "automatic"}


func _ready() -> void:
	_film = "--film" in OS.get_cmdline_user_args()
	battle = link.scene == "battle"
	if battle:
		# Everything here slows down, the player too, so start gently.
		_pace = 0
		# The others come from there.
		_yaw = -PI / 2.0
	ground = Ground.new()
	add_child(ground)
	flakes = Flakes.new()
	add_child(flakes)
	_world()
	person = Person.new()
	effects = Effects.new()
	lines = Lines.new()
	sounds = Sounds.new()
	smoke = Smoke.new()
	cloth = Cloth.new()
	fire = Fire.new()
	flood = Flood.new()
	for n in [person, effects, lines, sounds, smoke, flood, cloth, fire]:
		add_child(n)
	scope = Scope.new()
	$Layer.add_child(scope)
	$Layer.move_child(scope, 0)
	lines.show_lines(false)
	if battle:
		crowd = Crowd.new()
		add_child(crowd)
		solids.crowd = crowd
		crowd.solids = solids
		senses = Senses.new()
		senses.camera = _camera
		$Layer.add_child(senses)
		$Layer.move_child(senses, 0)
		hud.help = hud.BATTLE_HELP
		sounds.prepare_places()
		sounds.prepare_battle()
		crowd.called.connect(_called)
		person.queue_free()
		person = null
	else:
		sounds.prepare_places()
	link.most_time = 2.5
	link.beat = 0.0 if _film else 0.006
	link.unpack = {mesh = func(w: PackedStringArray) -> Dictionary: return solids.unpack(w, 2), air = smoke.unpack}
	link.line_received.connect(_on_line)
	link.connected.connect(func(): _online = true)
	link.failed.connect(func(why: String): hud.problem = why)
	if DisplayServer.get_name() != "headless" and not _automated():
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	if not _automated() or "--diary" in OS.get_cmdline_user_args():
		diary = Diary.new()
		diary.s = self
		add_child(diary)
	if _automated():
		add_child(preload("res://street/autoplay.gd").new())


func _automated() -> bool:
	return _film or "--selftest" in OS.get_cmdline_user_args() or "--stills" in OS.get_cmdline_user_args() or "--costs" in OS.get_cmdline_user_args() or "--bench" in OS.get_cmdline_user_args() or "--first" in OS.get_cmdline_user_args() or "--cold" in OS.get_cmdline_user_args() or "--hear" in OS.get_cmdline_user_args()


# ---- the surroundings ----

func _world() -> void:
	var sky := ProceduralSkyMaterial.new()
	sky.sky_top_color = Color("5b8fc4")
	sky.sky_horizon_color = Color("c9d9e2")
	sky.ground_horizon_color = Color("b9c2bd")
	sky.ground_bottom_color = Color("6f7a68")
	var e := Environment.new()
	e.background_mode = Environment.BG_SKY
	e.sky = Sky.new()
	e.sky.sky_material = sky
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color("b9c8d8")
	e.ambient_light_energy = 0.42
	e.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	e.fog_enabled = true
	e.fog_light_color = Color("c3d2da")
	e.fog_density = 0.0012
	var we := WorldEnvironment.new()
	we.environment = e
	add_child(we)
	_sun.rotation_degrees = Vector3(-42, 32, 0)
	_sun.light_color = Color("fff0d8")
	_sun.light_energy = 0.8
	_sun.shadow_enabled = true
	_sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	_sun.directional_shadow_max_distance = 28.0
	_sun.shadow_bias = 0.04
	# 28 metres need no more than this, and it is a quarter of the work.
	RenderingServer.directional_shadow_atlas_set_size(2048, true)
	RenderingServer.directional_soft_shadow_filter_set_quality(RenderingServer.SHADOW_QUALITY_SOFT_VERY_LOW)
	add_child(_sun)
	_camera.fov = 65.0
	_camera.near = 0.08
	_camera.far = 600.0
	add_child(_camera)
	_camera.make_current()

	for z in [50, 100, 150, 200] if not battle else []:
		_slab(Vector3(2.2, 0.6, z), Vector3(0.1, 1.2, 0.1), Color("f0f0ea"))
		var l := Label3D.new()
		l.text = "%d m" % z
		l.font_size = 96
		l.pixel_size = 0.004
		l.billboard = BaseMaterial3D.BILLBOARD_FIXED_Y
		l.modulate = Color("20262a")
		l.outline_modulate = Color.WHITE
		l.position = Vector3(2.2, 1.45, z)
		add_child(l)
	# A few trees, so that distance can be judged.
	var trunk := CylinderMesh.new()
	trunk.top_radius = 0.12
	trunk.bottom_radius = 0.2
	trunk.height = 2.4
	trunk.radial_segments = 7
	trunk.material = Models.paint(Color("5a4634"), 0.95)
	var crown := SphereMesh.new()
	crown.radius = 1.7
	crown.height = 3.8
	crown.radial_segments = 9
	crown.rings = 5
	crown.material = Models.paint(Color("4b6b38"), 0.95)
	var luck := RandomNumberGenerator.new()
	luck.seed = 4
	for i in 46:
		var side := -1.0 if i % 2 else 1.0
		var at := Vector3(side * luck.randf_range(9, 60), 0, luck.randf_range(-45, 215))
		if absf(at.z - 0.9) < 6.0:
			at.z -= 14.0
		if battle and absf(at.x) < 38.0 and at.z > -26.0 and at.z < 34.0:
			continue
		var size := luck.randf_range(0.8, 1.6)
		for part in [[trunk, 1.2], [crown, 3.7]]:
			var n := MeshInstance3D.new()
			n.mesh = part[0]
			n.scale = Vector3.ONE * size
			n.position = at + Vector3.UP * part[1] * size
			add_child(n)


func _slab(at: Vector3, size: Vector3, colour: Color) -> void:
	var b := BoxMesh.new()
	b.size = size
	b.material = Models.paint(colour, 0.95)
	var n := MeshInstance3D.new()
	n.mesh = b
	n.position = at
	add_child(n)


# ---- from the simulation ----

func _on_line(w: PackedStringArray) -> void:
	if battle and (crowd.receive(w) or senses.receive(w)):
		return
	if solids.receive(w, link.unpacked):
		match w[0]:
			"ready":
				_hear_again()
				if not _loaded and not _preparing:
					_prepare()
			"mesh", "gone": sounds.broken(int(w[1]))
		return
	var at := func(i: int) -> Vector3: return solids.vec(w, i)
	match w[0]:
		"clear":
			solids.watcher = Callable()
			sounds.switch_off()
			if sounds.acoustics:
				sounds.acoustics.clear()
			solids.clear()
			ground.clear()
			flakes.clear()
			if battle:
				crowd.clear()
				_prone = false
				_over = ""
				_yaw = -PI / 2.0
				_pitch = -0.04
				_shown = {}
				for k in ["_look_sent", "_walk_sent", "_stance_sent"]:
					set(k, Vector2(INF, INF) if k == "_look_sent" else "")
			cloth.clear()
			fire.clear()
			effects.clear()
			lines.clear()
			for b in _bullets.values():
				b.node.queue_free()
			_bullets.clear()
			_tanks.clear()
			_latest = -1
			_mine = -1
			_last_hits.clear()
		"me":
			_me = {feet = at.call(1), low = float(w[4]), speed = float(w[5]), camera = at.call(6),
				shoulder = at.call(9), barrel = at.call(12), muzzle = at.call(15), reach = float(w[18]),
				kick = Vector2(float(w[19]), float(w[20])), scoped = float(w[21])}
		"muscles":
			if int(w[4]) > _muscles.failures and w[5] != "none":
				_failed = {tired = "Too tired to pull yourself up", hurt = "It hurts too much: your limbs give way", heavy = "Too much weight on you to get up there", high = "Out of reach"}[w[5]]
				_failed_for = 3.0
				if w[5] != "high":
					sounds.voice("grunt", _me.feet + Vector3.UP * 1.5, 1.0, 1.0, 1.0)
			if w[3] == "1" and not _muscles.climbs and battle:
				sounds.voice("grunt", _me.feet + Vector3.UP * 1.5, 1.0, 1.1, _now.slower)
			_muscles = {fresh = float(w[1]), mass = float(w[2]), climbs = w[3] == "1", failures = int(w[4])}
		"now":
			_now = {time = float(w[1]), slower = float(w[2]), flying = w[3] == "1", running = w[4] == "1",
				heat = float(w[5]), steam = float(w[6]), smoke = float(w[7])}
			effects.slower = _now.slower
			_new_state()
			fire.slower = _now.slower
			if battle:
				crowd.slower = _now.slower
			smoke.slower = _now.slower
			effects.engine(_now.steam, _now.smoke)
		"work":
			if diary:
				diary.work = float(w[1])
		"shape": _shapes[w[1] + w[2]] = Models.lathe(w.slice(3))
		"fires":
			fire.burn(w)
			sounds.fire(fire.loud(_camera.global_position), _now.slower)
		"airbox":
			smoke.space(w)
			fire.air(smoke._paint)
		"air": smoke.fill(w, link.unpacked)
		"cloth": cloth.add(w, solids.stuffs[int(w[7])].colour)
		"drape": cloth.move(w)
		"tear": cloth.tear(w)
		"hole": cloth.hole(w)
		"floodbox": flood.space(w)
		"flood": flood.fill(w)
		"holds":
			_holds = {gun = int(w[1]), name = w[2].replace("_", " "), round = w[3].replace("_", " "), beam = w[4] == "1", scope = float(w[5]), rise = float(w[6]), action = w[7]}
			if person:
				person.hold(_holds.gun)
			sounds.beam(_holds.beam)
		"round": _on_round(w, at.call(2), at.call(5))
		"mine": _mine = int(w[1])
		"trail": lines.point(int(w[1]), at.call(2), float(w[5]))
		"hit":
			var h := {entry = at.call(3), exit = at.call(6), before = float(w[12]), after = float(w[13]), stuck = w[14] == "1",
				name = solids.solids[int(w[2])].name, stuff = solids.stuffs[solids.stuff_of(int(w[2]))].name}
			lines.hit(int(w[1]), h)
			if int(w[1]) == _latest:
				_last_hits.append(h)
				# In real time a bullet can be done before the first picture of it.
				_shot_energy = maxf(_shot_energy, h.before)
		"spot": _on_spot(w, at.call(4), at.call(7))
		"leak":
			effects.stream(int(w[1]), solids.stuffs[int(w[2])].colour, at.call(3), at.call(6), float(w[9]), float(w[10]), float(w[11]))
		"tank": _tanks[w[2]] = float(w[3])
		"crater": ground.crater(float(w[1]), float(w[2]), float(w[3]), float(w[4]), float(w[5]), solids.stuffs[int(w[6])].colour)
		"flakes": flakes.receive(Marshalls.base64_to_raw(w[1]).to_float32_array(), solids.stuffs)
		"land": ground.piece(float(w[1]), float(w[2]), float(w[3]), float(w[4]), Color(float(w[5]), float(w[6]), float(w[7])), float(w[8]))
		"problem": hud.problem = " ".join(w.slice(1)).replace("_", " ")


func _on_round(w: PackedStringArray, at: Vector3, axis: Vector3) -> void:
	var id := int(w[1])
	if id <= _latest and not _bullets.has(id):
		return
	if w[11] == "grenade_fragment" or w[11].ends_with("_splinter"):
		return
	if not _bullets.has(id):
		var n := MeshInstance3D.new()
		n.position = at
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(n)
		_bullets[id] = {node = n, shape = ""}
		_latest = id
		_last_hits = []
		_shot_energy = float(w[9])
		if id - 200 in _bullets:
			_bullets[id - 200].node.queue_free()
			_bullets.erase(id - 200)
	var b: Dictionary = _bullets[id]
	if at != b.get("at"):
		b.lies = false
	b.at = at
	b.speed = float(w[8])
	b.fate = w[10]
	var shape := w[11] + w[12] + w[13] + w[14]
	if b.shape != shape:
		b.shape = shape
		b.node.mesh = Models.dented(_shapes.get(w[11] + w[12]), float(w[13]), float(w[14]))
	var up := Vector3.UP if absf(axis.y) < 0.9 else Vector3.RIGHT
	var flat := Vector3(float(w[15]), float(w[16]), float(w[17]))
	var z := axis.cross(flat if flat.length() > 0.5 else up).normalized()
	b.node.basis = Basis(axis, z.cross(axis), z)
	if b.fate != "flying":
		if not b.get("rests"):
			b.rests = true
			b.node.position = at
		b.node.visible = b.fate == "stuck"


func _on_spot(w: PackedStringArray, at: Vector3, way: Vector3) -> void:
	var colour: Color = solids.stuffs[int(w[2])].colour
	var size := float(w[10])
	match w[1]:
		"shot" when battle:
			crowd.shot(at, way)
			if at.distance_to(_shown.get("muzzle", _me.muzzle)) < 0.6:
				sounds.shot(_now.slower, size)
			else:
				sounds.shot_at(at, _now.slower, size)
		"blood": crowd.spray(at, way, size)
		"splat": crowd.splat(at, way, size, int(w[3]))
		"pool": crowd.pool(at, size)
		"smear": crowd.smear(at, way, size)
		"print": crowd.footprint(at, way, size)
		"clang":
			sounds.clang_at(at, _now.slower)
			effects.burst(at, way, 0.5, Color("ffcf70"))
		"jammed", "handled", "dropped": sounds.click_at(at, _now.slower)
		"shot":
			effects.shot(at, way)
			sounds.shot(_now.slower, size, at)
		"chips":
			effects.burst(at, way, size, colour)
			sounds.hit(solids.stuffs[int(w[2])].name, _camera.global_position.distance_to(at), _now.slower, at)
		"broke":
			var glass := colour.a < 1.0
			effects.burst(at, way, size, Color(0.8, 0.9, 0.92) if glass else colour,
				Vector3(0.35, 0.2, 0.05) if glass else Vector3(0.1, 0.03, 0.05))
			if glass:
				sounds.glass(_camera.global_position.distance_to(at), _now.slower, at)
		"burned": effects.burned(at, way)
		"blast":
			var far := _camera.global_position.distance_to(at)
			effects.blast(at, far)
			sounds.blast(far, _now.slower, at)
			if not battle and _me.feet.distance_to(at) < 5.0:
				hud.hurt = 1.0
				hud.hurt_text = "Too close: %.1f m from the blast" % _me.feet.distance_to(at)
		"ground":
			effects.burst(at, way, size, colour)
			ground.pit(at, way, size, colour)
		"struck" when battle: pass
		"struck":
			hud.hurt = 1.0
			hud.hurt_text = "Hit by a piece that flew your way: %d J" % size
			sounds.landed(60.0, 0.5, _now.slower)
		"landed":
			if size > 1.0:
				effects.burst(at, way, minf(size, 40.0), colour)
			sounds.landed(size, _camera.global_position.distance_to(at), _now.slower, at)


## Everything that takes long is done once, before the player can see it.
func _prepare() -> void:
	_preparing = true
	if not _automated() or "--selftest" in OS.get_cmdline_user_args() or "--first" in OS.get_cmdline_user_args():
		var warm := Warm.new()
		warm.s = self
		add_child(warm)
		var best: int = await warm.run()
		warm.queue_free()
		_ceiling = 0
		quality(best if not _automated() else 0)
	_mean = 0.016
	_since = 0.0
	_loaded = true


# ---- from the player ----

func _unhandled_input(event: InputEvent) -> void:
	if _automated():
		return
	if event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		var fine: float = 1.0 / _holds.scope if _me.get("scoped", 0.0) > 0.5 else 0.5 if Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT) else 1.0
		turn(-event.relative.x * MOUSE * fine, -event.relative.y * MOUSE * fine)
	elif event is InputEventMouseButton:
		if Input.mouse_mode != Input.MOUSE_MODE_CAPTURED:
			if event.pressed:
				Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
			return
		if battle and senses.arc.state > 0 and event.pressed and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
			# With a grenade in the hand: let the lever go, or put it away.
			link.send("grenade %d" % (2 if event.button_index == MOUSE_BUTTON_LEFT else 3))
		elif event.button_index == MOUSE_BUTTON_LEFT:
			trigger(event.pressed)
		elif event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_UP:
			change_pace(1)
		elif event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			change_pace(-1)
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.physical_keycode:
			KEY_ESCAPE:
				if Input.mouse_mode == Input.MOUSE_MODE_VISIBLE and not _automated():
					get_tree().change_scene_to_file("res://menu.tscn")
					return
				Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
				trigger(false)
			KEY_Q: set_slow(not _slow, _pace)
			KEY_F: lines.show_lines(not lines.on)
			KEY_1 when battle: link.send("swap 0")
			KEY_2 when battle: link.send("swap 1")
			KEY_3 when battle: pass
			KEY_V: follow_bullets(not _ride, _ride_pace)
			KEY_X: automatic(not _automatic)
			KEY_1: teleport(0)
			KEY_2: teleport(1)
			KEY_3: teleport(2)
			KEY_4: gun(0)
			KEY_5: gun(1)
			KEY_6: gun(2)
			KEY_7: gun(4)
			KEY_8: gun(5)
			KEY_9: gun(3)
			KEY_B: load_other()
			KEY_G: link.send("grenade 1" if battle else "throw")
			KEY_I when battle: languages()
			KEY_J when battle: outfit((_outfit + 1) % OUTFITS.size())
			KEY_K when battle: link.send("kick")
			KEY_R when battle: link.send("reload")
			KEY_N when battle: link.send("reset")
			KEY_E when battle: link.send("cover")
			KEY_U when battle: link.send("take")
			KEY_Z when battle: link.send("aid 1")
			KEY_P when battle: link.send("mend")
			KEY_CTRL when battle: lie_down(not _prone)
			# Up to the knees; the simulation knows that from the key itself.
			KEY_C when battle: _prone = false
			KEY_M when battle:
				_senses_on = not _senses_on
				link.send("sense %d" % int(_senses_on))
			KEY_R: link.send("reset")
			KEY_L:
				# Round and round, and then by itself again.
				_by_itself = not _by_itself and _quality == LEVELS.size() - 1
				quality(0 if _by_itself else (_quality + 1) % LEVELS.size())
			KEY_0: acoustic((hearing + 1) % 3)
			KEY_T: allow_fire(not burns)
			KEY_Y: allow_fog(not foggy)
			KEY_O: physics(not new_physics)
			KEY_H: hud.show_help = not hud.show_help
			KEY_SPACE:
				# Sideways or back: a dodge. Otherwise a jump.
				var aside := Input.is_physical_key_pressed(KEY_A) != Input.is_physical_key_pressed(KEY_D) or Input.is_physical_key_pressed(KEY_S)
				link.send("dodge" if battle and aside else "jump")
				_prone = false
	elif event is InputEventKey and not event.pressed and event.physical_keycode == KEY_G and battle:
		link.send("grenade 0")
	elif event is InputEventKey and not event.pressed and event.physical_keycode == KEY_Z and battle:
		link.send("aid 0")


func lie_down(on: bool) -> void:
	_prone = on
	link.send("prone %d" % int(on))


## What each step down leaves out: size of the picture, soft edges, shadows.
const LEVELS := [[1.0, true, true], [1.0, false, true], [0.85, false, true], [0.75, false, true], [0.7, false, false], [0.55, false, false]]
const LEVEL_NAMES := ["best", "very good", "good", "middle", "low", "lowest"]


func quality(level: int) -> void:
	_quality = level
	smoke.quality(level)
	fire.quality(level)
	_sun.shadow_enabled = LEVELS[level][2]
	get_viewport().msaa_3d = Viewport.MSAA_2X if LEVELS[level][1] else Viewport.MSAA_DISABLED
	get_viewport().scaling_3d_scale = LEVELS[level][0]


## The picture gets simpler by itself when it is too slow, and better again when
## there has been time to spare for a while. The simulation never gets simpler.
func _keep_up(delta: float) -> void:
	if not _by_itself or _automated() or not _loaded or not DisplayServer.window_is_focused():
		return
	_mean = lerpf(_mean, minf(delta, 0.1), 0.06)
	_since += delta
	if _mean > 1.0 / 50.0:
		if _since > 1.2 and _quality < LEVELS.size() - 1:
			# It was better a moment ago and that was too much: every change costs a
			# short stutter, so that level is not tried again.
			if _went_up:
				_ceiling = _quality + 1
			_went_up = false
			_since = 0.0
			quality(_quality + (2 if _mean > 1.0 / 28.0 and _quality < LEVELS.size() - 2 else 1))
	elif _mean < 1.0 / 57.0 and _since > _patience and _quality > _ceiling:
		_went_up = true
		_since = 0.0
		quality(_quality - 1)


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT and link:
		trigger(false)


func turn(yaw: float, pitch: float) -> void:
	_yaw += yaw
	_pitch = clampf(_pitch + pitch, -1.3, 1.3)


func trigger(on: bool) -> void:
	link.send("trigger %d" % int(on))


## Another set of gear. That starts a new battle.
## Somebody calls. Without training pain is a cry first, and words after it.
func _called(who: int, what: String, line: Array, clear: float, calm: bool) -> void:
	var f: Dictionary = crowd.all[who]
	var at: Vector3 = f.feet + Vector3.UP * 1.6
	var cry: String = {hit = "yelp", arm = "yelp", leg = "yelp", belly = "yelp", chest = "gasp", neck = "gurgle", back = "scream", eyes = "scream", limb = "shriek", dying = "whimper", agony = "scream"}.get(what, "")
	if calm:
		cry = ""
	if cry != "" or clear < 0.55:
		sounds.voice(cry if cry != "" else "shout", at, clear, f.pitch, _now.slower)
	if clear >= 0.55:
		sounds.say(line, at, -15.0 if what in ["dying", "pray", "family", "chest", "neck"] else -8.0, lerpf(1.0, f.pitch, 0.7), 0.0 if cry == "" else 0.5)


## Which side speaks which language.
func languages() -> void:
	_tongues = (_tongues + 1) % TONGUES.size()
	crowd.speaks = TONGUES[_tongues]
	var names := {en = "English", ru = "Russian"}
	_failed = "Your side speaks %s, the others speak %s" % [names[crowd.speaks[0]], names[crowd.speaks[1]]]
	_failed_for = 3.0


func outfit(n: int) -> void:
	_outfit = n
	link.send("outfit %d" % n)
	_failed = "%s gear" % OUTFITS[n]
	_failed_for = 3.0


func gun(n: int) -> void:
	link.send("gun %d" % n)


## Fire and hanging smoke can be left out. They then cost nothing at all.
func allow_fire(on: bool) -> void:
	burns = on
	link.send("fire %d" % int(on))


func allow_fog(on: bool) -> void:
	foggy = on
	effects.foggy = on
	link.send("fog %d" % int(on))


## Everything loose goes on from where it is, moved by the other physics.
func physics(new: bool) -> void:
	new_physics = new
	link.send("rapier %d" % int(new))


## The other kind of bullet for this weapon.
func load_other() -> void:
	link.send("load %d" % (0 if _holds.round.ends_with("hollow point") else 1))


## The next way for sound to travel: simple, past real walls, or the same for headphones.
func acoustic(mode: int) -> void:
	hearing = mode if sounds.Acoustics.there() else 0
	sounds.travel(hearing, _camera, solids)


## Everything stands where it was again.
func _hear_again() -> void:
	if not battle:
		for id in solids.solids:
			if solids.solids[id].name == "television screen":
				sounds.switch_on(id, solids.middle_of(id))
	var mode := hearing
	if mode:
		acoustic(0)
		acoustic(mode)


func automatic(on: bool) -> void:
	_automatic = on
	link.send("automatic %d" % int(on))


func set_slow(on: bool, pace: int) -> void:
	_slow = on
	_pace = clampi(pace, 0, SLOWNESS.size() - 1)
	link.send("slow %d" % (SLOWNESS[_pace] if on else 1))


func change_pace(more: int) -> void:
	if _ride and not _slow:
		follow_bullets(true, _ride_pace + more)
	else:
		set_slow(true, _pace + more)


## Every own bullet is followed, and time slows down while it flies.
func follow_bullets(on: bool, pace: int) -> void:
	_ride = on
	_ride_pace = clampi(pace, 0, SLOWNESS.size() - 1)
	link.send("follow %d" % (SLOWNESS[_ride_pace] if on else 1))


func teleport(n: int) -> void:
	_place = PLACES[n]
	_yaw = 0.0
	_pitch = -0.04 if n == 0 else -0.004
	_shown = {}
	link.send("teleport %d" % PLACES[n])
	_look_sent = Vector2(INF, INF)


func _send_controls() -> void:
	var ahead := 0
	var side := 0
	var stance := [0, 0, 0]
	if _automated():
		ahead = _script.get("ahead", 0)
		side = _script.get("side", 0)
		stance = _script.get("stance", stance)
	else:
		ahead = int(Input.is_physical_key_pressed(KEY_W)) - int(Input.is_physical_key_pressed(KEY_S))
		side = int(Input.is_physical_key_pressed(KEY_D)) - int(Input.is_physical_key_pressed(KEY_A))
		stance = [int(Input.is_physical_key_pressed(KEY_SHIFT)), int(Input.is_physical_key_pressed(KEY_C)),
			int(Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT))]
	if _look_sent != Vector2(_yaw, _pitch):
		_look_sent = Vector2(_yaw, _pitch)
		link.send("look %.6f %.6f" % [_yaw, _pitch])
	var walk := "walk %d %d" % [ahead, side]
	if walk != _walk_sent:
		_walk_sent = walk
		link.send(walk)
	var line := "stance %d %d %d" % stance
	if line != _stance_sent:
		_stance_sent = line
		link.send(line)


# ---- every picture ----

func _process(delta: float) -> void:
	if not _online:
		return
	if _film:
		delta = 1.0 / 30.0
		link.send("film %.6f" % delta)
	_keep_up(delta)
	_send_controls()
	sounds.follow(_now.slower, delta)
	sounds.carry(solids, delta)
	var begun := Time.get_ticks_usec()
	solids.refresh()
	var near := _nearer(delta)
	solids.glide(near)
	spent.shapes = (Time.get_ticks_usec() - begun) / 1000.0
	begun = Time.get_ticks_usec()
	if _me.is_empty():
		return
	if _shown.is_empty() or _shown.feet.distance_to(_me.feet) > 3.0:
		_shown = _me.duplicate()
	for k in ["feet", "camera", "shoulder", "barrel", "muzzle", "kick"]:
		_shown[k] = _shown[k].lerp(_me[k], near)
	_shown.scoped = lerpf(_shown.scoped, _me.scoped, near)
	if battle:
		_people(delta)
	else:
		person.pose(_shown.feet, _me.low, _me.speed, _shown.shoulder, _shown.barrel.normalized(), _shown.muzzle, delta / _now.slower)
	_breathe(delta)
	# The world's time, without the small jumps between two messages.
	_clock = lerpf(_clock + delta / _now.slower, _now.time, 0.2) if absf(_clock - _now.time) < 0.2 else _now.time
	flakes.follow(_clock)
	spent.person = (Time.get_ticks_usec() - begun) / 1000.0
	begun = Time.get_ticks_usec()
	effects.beam(_holds.beam, _shown.muzzle, _shown.barrel.normalized())
	for id in _bullets:
		var b: Dictionary = _bullets[id]
		if b.fate != "gone" and not b.get("lies"):
			b.node.position = b.node.position.lerp(b.at, near)
			# What lies still needs no more work.
			if b.fate == "stuck" and b.node.position.distance_squared_to(b.at) < 1e-8:
				b.lies = true
	if not _script.has("eye"):
		_place_camera(delta)
	else:
		_camera.fov = 45.0
		scope.visible = false
		_camera.look_at_from_position(_script.eye, _script.at)
		hud.aim = Vector2.ZERO
	if effects.shake > 0.0:
		var jolt: float = effects.shake * effects.shake * 0.05
		_camera.rotation += Vector3(randf_range(-jolt, jolt), randf_range(-jolt, jolt), randf_range(-jolt, jolt))
	lines.eye = _camera.global_position
	_write()
	spent.rest = (Time.get_ticks_usec() - begun) / 1000.0


## Everybody else, how they sound, and what is still heard of it.
func _people(delta: float) -> void:
	crowd.eye = _camera.global_position
	crowd.hears = senses.hears()
	crowd.draw(clampf(_state_age / maxf(_gap, 0.001), 0.0, 1.0), delta)
	sounds.ears(senses.hears(), senses.health.ringing if senses.health.state == 0 else 0.0)
	for f in crowd.all:
		if f.voice == "calm" or f.voice == "silent":
			continue
		f.moan_at -= delta / _now.slower
		if f.moan_at <= 0.0:
			f.moan_at = {scream = 2.1, shriek = 2.6, moan = 2.6, grunt = 5.0, strain = 2.0, wheeze = 1.5, sob = 2.3, gurgle = 1.7, cough = 2.4, gasp = 1.3, whimper = 2.2, rattle = 3.4}[f.voice] * randf_range(0.7, 1.5)
			sounds.voice(f.voice, f.feet + Vector3.UP * 1.3, f.clear, f.pitch, _now.slower)


## Which part of the way to the latest state to go in this picture. Everything
## then arrives just when the next state comes, at an even speed. So a state that
## is a little early or late does not show.
func _nearer(delta: float) -> float:
	var left := maxf(_gap - _state_age, 0.0)
	_state_age += delta
	return 1.0 if delta >= left * 0.8 else delta / left


func _new_state() -> void:
	_gap = lerpf(_gap, clampf(_state_age, 0.008, 0.1), 0.15)
	_state_age = 0.0


func _place_camera(delta: float) -> void:
	var b: Dictionary = _bullets.get(_mine, {})
	var riding: bool = _ride and not b.is_empty() and (b.fate == "flying" or _ride_hold > 0.0) and not (battle and senses.arc.state)
	# With the camera right behind the head there would be nothing to see but hair.
	var head: Vector3 = _shown.feet + Vector3.UP * lerpf(1.62, 1.1, minf(_me.low, 1.0))
	var scoped: float = 0.0 if riding or (battle and senses.health.state) else smoothstep(0.0, 1.0, _shown.scoped)
	var close: bool = scoped > 0.4 or not riding and not _prone and _shown.camera.distance_to(head) < 0.62 and not (battle and senses.health.state)
	if battle and not crowd.all.is_empty():
		crowd.all[0].node.visible = not close
		crowd.all[0].gun_node.visible = crowd.all[0].gun >= 0 and scoped < 0.4
	elif person:
		person.see_through(close, scoped > 0.4)
	if riding:
		_ride_hold = 1.6 if b.fate == "flying" else _ride_hold - delta
		var way: Vector3 = b.get("way", _me.barrel)
		if b.node.position.distance_to(b.at) > 1e-4:
			way = way.lerp((b.at - b.node.position).normalized(), 0.2).normalized()
		b.way = way
		var side := way.cross(Vector3.UP).normalized()
		# Once it is stuck, the camera goes back the way it came, to show what it did.
		var far := 0.20 if b.fate == "flying" else lerpf(1.1, 0.20, clampf((_ride_hold - 0.9) / 0.7, 0.0, 1.0) ** 2)
		var spot: Vector3 = b.node.position - way * far + Vector3.UP * (0.055 + (far - 0.2) * 0.25) + side * (0.07 + (far - 0.2) * 0.2)
		spot.y = maxf(spot.y, 0.05)
		_camera.position = spot
		_camera.look_at(b.node.position + way * 0.35)
		_camera.near = 0.01
	else:
		_ride_hold = 0.0
		# The further the nearest thing, the finer the depth of everything else.
		_camera.near = 0.08 if _shown.feet.z < 20.0 else 0.4
		_camera.position = _shown.camera
		_camera.rotation = Vector3(_pitch + _shown.kick.x, _yaw - _shown.kick.y, 0)
		if scoped > 0.0:
			# The eye comes behind the scope, and the head goes along with the weapon a little.
			var right := _sight().cross(Vector3.UP).normalized()
			_camera.position = _camera.position.lerp(_shown.shoulder + right.cross(_sight()) * 0.06 + _sight() * 0.1, scoped)
			_camera.look_at(_camera.position + (-_camera.basis.z).slerp(_sight(), 0.35 * scoped))
			_camera.near = 0.08
	var zoom := 65.0
	if _script.get("stance", [0, 0, 0])[2] or (not _automated() and Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT)):
		zoom = 65.0 if riding else (38.0 if _shown.feet.z < 50.0 else 16.0)
	if scoped > 0.0:
		zoom = lerpf(zoom, rad_to_deg(2.0 * atan(tan(deg_to_rad(32.5)) / _holds.scope)), scoped)
	_camera.fov = lerpf(_camera.fov, zoom, 1.0 - exp(-12.0 * delta))
	var mark: Vector2 = _camera.unproject_position(_camera.position + _sight() * 100.0) if scoped > 0.0 else Vector2.ZERO
	scope.show_view(scoped, mark, _shown.kick.length(), delta)
	# The mark shows where the barrel really points, so it moves with the recoil.
	var point: Vector3 = _shown.muzzle + _shown.barrel.normalized() * _me.reach
	hud.aim = Vector2.ZERO if riding or scoped > 0.5 or _camera.is_position_behind(point) else _camera.unproject_position(point)


## Where the sights point. The barrel points a little higher, because bullets fall.
func _sight() -> Vector3:
	var b: Vector3 = _shown.barrel.normalized()
	return b.rotated(b.cross(Vector3.UP).normalized(), -_holds.rise)


## Who ran hard is heard: in and out, quicker and louder the less is left.
func _breathe(delta: float) -> void:
	_failed_for -= delta
	var tired: float = 1.0 - _muscles.fresh
	_breath_at -= delta / _now.slower
	if tired > 0.25 and _breath_at <= 0.0 and senses_awake():
		_breath_at = lerpf(1.3, 0.55, tired)
		sounds.breath(tired, _now.slower)


func senses_awake() -> bool:
	return not battle or senses.health.state == 0


## What the muscles say: nothing as long as they are fresh.
func _muscle_text() -> String:
	var f: float = _muscles.fresh
	return "" if f > 0.7 else ("\nOut of breath" if f > 0.35 else ("\nTired" if f > 0.12 else "\nExhausted"))


func _write_battle() -> void:
	hud.aim = Vector2.ZERO if senses.health.state or crowd.all.is_empty() or crowd.all[0].gun < 0 else hud.aim
	hud.info = "Your side %d      Enemies %d%s" % [senses.sides.west, senses.sides.east, senses.body_text() + _muscle_text()]
	if not _film:
		hud.info += "\n\n%s\n%d fps, picture %s%s" % [HEARING[hearing], Engine.get_frames_per_second(), LEVEL_NAMES[_quality], "" if new_physics else "\nOld physics (O)"]
	hud.shot = senses.gear_text() + ["", "\nIn cover", "\nRunning to cover", "\nNo cover that way"][senses.sides.shelter] + ("\nLying down" if _prone else "") + ("" if _senses_on else "\nDanger sense OFF")
	if _over == "" and senses.sides.east == 0:
		_over = "The other side is beaten.  N  fight again"
	elif senses.health.state == 2:
		_over = "You are dead. War is hell.  N  fight again"
	hud.banner = _over
	if _over == "" and _failed_for > 0.0:
		hud.banner = _failed
		return
	if _over == "" and _now.slower > 1.5:
		hud.banner = "Slow motion %d×" % roundi(_now.slower)
	elif _over == "" and _ride:
		hud.banner = "Your next bullet will be followed"


func _write() -> void:
	if battle:
		return _write_battle()
	var engine := "idling" if _now.running else "stopped"
	hud.info = "%d m from the car\n%s  %s\nEngine %s, %d °C" % [
		roundi(_me.feet.z), _holds.name.to_upper(), "beam without end" if _holds.round == "beam" else "%s, %s   ammo ∞" % [_holds.round, {single = "one shot per click", bolt = "bolt action"}.get(_holds.action, "automatic" if _automatic else "single shots")], engine, roundi(_now.heat)]
	for t in _tanks:
		hud.info += "\n%s %d%%" % [{"fuel": "Petrol", "cooling": "Coolant", "oil": "Oil"}.get(t, t), roundi(_tanks[t] * 100)]
	if not _film:
		hud.info += "\n%d fps, picture %s%s\nFire %s, smoke and dust %s\nPhysics %s (O)\n%s" % [Engine.get_frames_per_second(), LEVEL_NAMES[_quality], " (chosen by itself)" if _by_itself else "", "on" if burns else "OFF", "on" if foggy else "OFF", "new" if new_physics else "OLD", HEARING[hearing]]
	hud.info += _muscle_text()
	hud.banner = _failed if _failed_for > 0.0 else ""
	if _slow:
		hud.banner = "Slow motion %d×" % SLOWNESS[_pace]
		if _now.flying and _now.slower < SLOWNESS[_pace]:
			hud.banner += "  (bullet on its way)"
	elif _ride:
		hud.banner = "Slow motion %d×" % roundi(_now.slower) if _now.slower > 1.5 else "Your next bullet will be followed"
	hud.shot = ""
	if lines.on and _latest >= 0:
		hud.shot = "Last bullet   %d J" % _shot_energy
		var seen := 0
		for h in _last_hits:
			seen += 1
			if seen > 14:
				break
			hud.shot += "\n%s (%s)   %d → %d J" % [h.name, h.stuff, h.before, h.after]
		var b: Dictionary = _bullets.get(_latest, {})
		if not b.is_empty():
			hud.shot += "\n" + ("now %d m/s" % b.speed if b.fate == "flying" else {"stuck": "stopped", "gone": "flew away"}[b.fate])
