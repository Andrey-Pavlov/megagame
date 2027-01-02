extends Control
## Draws the fight of sim.gd and passes on what the player does.
## For checks: --fixed-fps 60 -- --shots=<folder> plays by itself and saves pictures.

const Sim := preload("res://sim.gd")
const Icons := preload("res://icons.gd")
const Loot := preload("res://loot.gd")
const Treasure := preload("res://treasure.gd")
const Matches := preload("res://matches.gd")
const Journal := preload("res://journal.gd")
const Keys := preload("res://keys.gd")
const KEYS := "user://keys.cfg"
const SAVE := "user://progress.json"
const Bot := preload("res://bot.gd")
const GOLD := Color("f0c35a")
const INK := Color("e9e4d8")
const DIM := Color("9a978f")
const PANEL := Color("17191f")
const COACH := Color("5be0c8")
const MAGIC := Color("b06cff")
const MATCH_COLORS := {1: Color("7fe08a"), 0: Color("9aa0ad"), -1: Color("ffb35c")}
const DANGER := Color("ff5340")
const EVERYONE := Color("ff9f2e")
const BOLT := Color("8fb4e8")
const WOUND := Color("a4cc3a")   ## Green: heal until it is closed.
const BLOOD := Color("d84a78")
const JUDGE := Color("ffe9a8")
const LINK := Color("ff8fd0")
const GREED := Color("d8d83a")
const DARK := Color("7c88c8")
const STONES := Color("c87a50")
## One colour for one kind of trouble, everywhere on the screen. Purple is only for what you can remove.
const KINDS := {all = EVERYONE, tank = DANGER, magic = MAGIC, zone = STONES, random = BOLT, swallow = WOUND, bleed = BLOOD, judge = JUDGE, link = LINK, greed = GREED, dark = DARK}
const ROLES := {tank = Color("5d83c4"), healer = Color("e6e0cf"), melee = Color("c9a23f"), ranged = Color("52a37c")}
const FRAME := Vector2(176, 84)
const FRAMES_Y := 510.0
const BUTTON := 54.0
const BAR_Y := 638.0

var sim: Sim
var sounds: Node
var font: Font
var loot := Loot.new()
var treasure := Treasure.new(self, loot)
var rung := 0         ## Step on the ladder of difficulties. Your gear chooses it, until you do.
var fitted := 0       ## What your gear chose last.
var gear_open := false
var keys := Keys.new(self)
var journal := Journal.new(self)
var cashed := false    ## The pot of The Wager was taken.
var keys_open := false
var sheet := false    ## Only for a picture of all spells.
var dungeon := 0
var class_id := "disc"
var coach := true     ## Shows what a good healer would do now. H switches it.
var coach_bot := Bot.new()
var advice := {}
var advice_t := 0.0
var lesson := {}       ## What is being taught right now, from lessons() of the class. Time stands still.
var lesson_at := 0.0
var teach := true
var paused := false
var hover: Sim.Unit
var mouse := Vector2.ZERO
var floats := []      ## Numbers that rise: {pos, text, color, size, age}
var beams := []       ## {a, b, color, age, width}
var rings := []       ## {pos, r, color, age}
var sparks := []      ## {pos, speed, color, age}
var shown := {}       ## Health as drawn, follows the real one.
var flash := {}       ## Unit id: brightness after a hit.
var lunge := {}
var shake := 0.0
var notice := ""
var notice_t := 0.0
var banner := ""
var banner_t := 0.0
var clicks := []      ## Buttons of this picture: [Rect2, Callable]
var bot = null
var shots := ""
var shot_times := []
var clock := 0.0


func _ready() -> void:
	font = ThemeDB.fallback_font
	coach_bot.knows = journal.knows
	sounds = preload("res://sounds.gd").new()
	add_child(sounds)
	RenderingServer.set_default_clear_color(Color("0d0e12"))
	if _keeps():
		keys.load_from(KEYS)
		if not loot.load_from(SAVE):
			_old_record()
	if loot.bounty.is_empty() or not Sim.HEALERS.has(loot.bounty.who):
		loot.next_bounty(Sim.HEALERS.keys())
	_fit(true)
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--shots="):
			shots = a.trim_prefix("--shots=")
			_film()


## Checks and pictures leave your own record alone.
func _keeps() -> bool:
	return DisplayServer.get_name() != "headless" and "--shots=" not in " ".join(OS.get_cmdline_user_args())


## Cleared dungeons from before there was loot.
func _old_record() -> void:
	var old := ConfigFile.new()
	if old.load("user://cleared.cfg") == OK:
		for d in old.get_sections():
			for l in old.get_section_keys(d):
				if l in Loot.LADDER:
					loot.clear_dungeon(int(d), Loot.rung_of(l), str(old.get_value(d, l)))


func _save() -> void:
	if _keeps() and not loot.save(SAVE):
		notice = "Your progress could not be saved"
		notice_t = 4.0


## Better gear moves the difficulty along. What you choose yourself stays until then.
func _fit(now := false) -> void:
	if now or loot.fitting() != fitted:
		fitted = loot.fitting()
		rung = fitted


func changed_gear() -> void:
	if sim and sim.phase != "fight":
		sim.equip(loot.kit(sim.class_id))
	_fit()
	_save()


func close_keys() -> void:
	keys_open = false
	keys.waiting = 0
	keys.say = ""


func save_keys() -> void:
	if _keeps():
		keys.save(KEYS)


func close_gear() -> void:
	gear_open = false


func _home() -> void:
	if sim and sim.rounds and sim.phase == "won":
		# Never lose a pot by leaving.
		_cash()
	sim = null
	treasure.got = {}
	_fit()


func _won() -> void:
	if sim.rounds:
		# The pot is only yours once you take it. Experience is always safe.
		loot.xp[sim.class_id] = loot.xp.get(sim.class_id, 0) + roundi(30 * (1.0 + 0.4 * sim.rung))
		if sim.finished():
			_cash()
		changed_gear()
		return
	var boss: bool = sim.foes.any(func(f): return f.boss)
	var clean: bool = sim.party.all(func(p): return p.alive)
	var hard: bool = Matches.of(sim.class_id, sim.dungeon, sim.pull) < 0
	var got := loot.reward(sim.class_id, sim.rung, sim.dungeon, boss, clean, sim.finished(), sim.extra(), hard)
	treasure.show(got)
	if sim.finished():
		loot.clear_dungeon(sim.dungeon, sim.rung, sim.healer.NAME)
		if got.bounty:
			loot.next_bounty(Sim.HEALERS.keys())
	if loot.level_of(sim.class_id) > got.level:
		sounds.play("level")
	changed_gear()


## Takes the pot of The Wager and ends it.
func _cash() -> void:
	if cashed:
		return
	cashed = true
	treasure.show(loot.cash(sim.class_id, sim.rung, sim.dungeon, sim.pull + 1))
	sounds.play("legend")
	changed_gear()


## Starts the chosen dungeon, and pays for it when it costs something.
func _go() -> void:
	var d: Dictionary = Sim.DUNGEONS[dungeon]
	var no := ""
	if d.get("epic", false) and not loot.open.has(str(dungeon)) and not loot.open_dungeon(dungeon):
		no = "You need %d seals to open it" % Loot.OPEN
	elif d.get("wager", false) and not loot.pay(Loot.STAKE):
		no = "You need %d seals for a try" % Loot.STAKE
	if no:
		notice = no
		notice_t = 3.0
		sounds.play("no")
		return
	_save()
	_play(Loot.rung_name(rung))


func _play(l: String) -> void:
	rung = Loot.rung_of(l)
	treasure.got = {}
	gear_open = false
	cashed = false
	sim = Sim.new(int(Time.get_unix_time_from_system()) if shots == "" else 3, l, class_id, dungeon, loot.kit(class_id))
	if Sim.DUNGEONS[dungeon].get("wager", false):
		sim.draw(sim.rng.seed, loot.cleared.has("3"))
	sim.hire(sim.rng.seed)
	_clear()


func _clear() -> void:
	floats.clear()
	beams.clear()
	rings.clear()
	sparks.clear()
	shown.clear()
	flash.clear()
	lunge.clear()
	advice = {}
	advice_t = 0.0
	lesson = {}
	lesson_at = 0.0
	paused = false
	banner_t = 0.0


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and sim and sim.rounds and sim.phase == "won":
		_cash()
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT and shots == "" and sim and sim.phase == "fight":
		paused = true


func _physics_process(dt: float) -> void:
	if sim and not paused and lesson.is_empty():
		if bot:
			bot.play(sim, dt)
		else:
			var w := Vector2.ZERO
			if Input.is_physical_key_pressed(KEY_A) or Input.is_physical_key_pressed(KEY_LEFT): w.x -= 1
			if Input.is_physical_key_pressed(KEY_D) or Input.is_physical_key_pressed(KEY_RIGHT): w.x += 1
			if Input.is_physical_key_pressed(KEY_W) or Input.is_physical_key_pressed(KEY_UP): w.y -= 1
			if Input.is_physical_key_pressed(KEY_S) or Input.is_physical_key_pressed(KEY_DOWN): w.y += 1
			sim.walk = w
		sim.step(dt)
		advice_t -= dt
		if sim.phase != "fight" or sim.casting and sim.casting.left > 0.5:
			advice = {}
		elif advice_t <= 0:
			advice_t = 0.2
			advice = coach_bot.advise(sim) if coach else {}
		_read_events()
		_teach()


## The first time something happens that a class is about, everything stops until the player did the right thing.
func _teach() -> void:
	if bot or not teach or not coach or sim.phase != "fight" or sim.gcd > 0 or sim.casting or not sim.me.alive:
		return
	for l in sim.healer.lessons(sim, journal.knows):
		if sim.class_id + ":" + l.name in loot.taught or sim.fight_time < lesson_at:
			continue
		if l.id == "" or sim.can_cast(sim.spell(l.id), l.target) == "":
			lesson = l
			sounds.play("warn", 1.4)
			return


func _taught() -> void:
	loot.taught.append(sim.class_id + ":" + lesson.name)
	lesson = {}
	lesson_at = sim.fight_time + 1.5
	_save()


func _process(dt: float) -> void:
	clock += dt
	# The loot waits until you have read what was new.
	if not journal.open:
		treasure.tick(dt)
	if not paused:
		notice_t -= dt
		banner_t -= dt
		shake = maxf(0, shake - dt * 22)
		for list in [floats, beams, rings, sparks]:
			for f in list:
				f.age += dt
		for s in sparks:
			s.pos += s.speed * dt
			s.speed *= 1 - 3 * dt
		floats = floats.filter(func(f): return f.age < 1.1)
		beams = beams.filter(func(f): return f.age < 0.28)
		rings = rings.filter(func(f): return f.age < 0.5)
		sparks = sparks.filter(func(f): return f.age < 0.6)
		for k in flash:
			flash[k] = maxf(0, flash[k] - dt * 5)
		for k in lunge:
			lunge[k] = maxf(0, lunge[k] - dt * 6)
		if sim:
			for u in sim.party + sim.foes:
				shown[u.id] = lerpf(shown.get(u.id, u.hp), u.hp, minf(1, dt * 12))
	_find_hover()
	queue_redraw()


func _find_hover() -> void:
	hover = null
	if sim == null or bot:
		return
	for i in 5:
		if _frame(i).has_point(mouse):
			hover = sim.party[i]
			return
	if mouse.y < FRAMES_Y - 20:
		for u in sim.party:
			if u.alive and u.pos.distance_to(mouse) < u.radius + 8:
				hover = u


func _input(e: InputEvent) -> void:
	if e is InputEventMouse:
		mouse = e.position
	if keys_open and keys.input(e):
		return
	if journal.open and not keys_open and journal.input(e):
		return
	if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		for i in range(clicks.size() - 1, -1, -1):
			if clicks[i][0].has_point(mouse):
				clicks[i][1].call()
				return
		if sim == null or paused or keys_open or gear_open or journal.open:
			return
		for f in sim.foes:
			if f.alive and f.pos.distance_to(mouse) < f.radius + 12:
				sim.foe = f
				return
		_find_hover()
		if hover:
			sim.selected = hover
	if e is InputEventKey and e.pressed and not e.echo:
		# Where the key is, not what is printed on it, so AZERTY works too.
		var k: int = e.physical_keycode if e.physical_keycode else e.keycode
		if sim == null:
			if k in [KEY_SPACE, KEY_ENTER]:
				if not gear_open:
					_go()
			if k == KEY_K and not gear_open:
				keys_open = true
			if k == KEY_J and not gear_open:
				journal.show(mini(dungeon, 3) * 3)
			if k in [KEY_G, KEY_ESCAPE]:
				gear_open = not gear_open and k == KEY_G
			if k == KEY_LEFT:
				_step(-1)
			if k == KEY_RIGHT:
				_step(1)
			return
		if gear_open:
			if k in [KEY_G, KEY_ESCAPE]:
				gear_open = false
			return
		if k == KEY_J and sim.phase != "fight":
			journal.show(journal.here())
			return
		if k == KEY_G and sim.phase != "fight":
			gear_open = true
			return
		if k == KEY_ESCAPE:
			if sim.phase == "fight":
				paused = not paused
			else:
				_home()
			return
		if k == KEY_K and (paused or sim.phase != "fight"):
			keys_open = true
			return
		if paused:
			return
		if lesson and k == KEY_SPACE:
			_taught()
			return
		if k == KEY_SPACE:
			if sim.phase == "fight":
				sim.stop_cast()
			else:
				_next()
			return
		if k >= KEY_F1 and k <= KEY_F5:
			sim.selected = sim.party[k - KEY_F1]
		if k == KEY_H:
			coach = not coach
			lesson = {}
			advice = {}
		if k == KEY_TAB and not e.alt_pressed:
			var i := sim.foes.find(sim.foe)
			for n in range(1, sim.foes.size() + 1):
				var f = sim.foes[(i + n) % sim.foes.size()]
				if f.alive:
					sim.foe = f
					break
	if sim and not paused and not gear_open and (e is InputEventKey or e is InputEventMouseButton) and e.pressed and not e.is_echo():
		var slot := keys.slot_of(e)
		for s in sim.healer.SPELLS:
			if slot == s.key:
				_cast(s.id, e.alt_pressed)


func _cast(id: String, on_me := false) -> void:
	if lesson:
		# Only the key that is being taught works, and it always finds the right friend.
		if id == lesson.id:
			var target = lesson.target
			_taught()
			sim.press(id, target if target is Sim.Unit and target.friend else null)
		return
	# On the spell bar the mouse points at a button, so the selected friend is used.
	sim.press(id, sim.me if on_me else hover)


func _step(by: int) -> void:
	rung = clampi(rung + by, 0, loot.highest())


func _next() -> void:
	if sim.phase == "won" and not treasure.done():
		treasure.hurry()
	elif sim.finished() or cashed or sim.rounds and sim.phase == "lost":
		_home()
	elif sim.phase == "ready":
		sim.start()
	else:
		treasure.got = {}
		sim.equip(loot.kit(sim.class_id))
		sim.go_on()
		_clear()


func _say(text: String, seconds := 2.2) -> void:
	banner = text
	banner_t = seconds


func _float(pos: Vector2, text: String, color: Color, size := 16) -> void:
	floats.append({pos = pos + Vector2(randf_range(-14, 14), 0), text = text, color = color, size = size, age = 0.0})


func _burst(pos: Vector2, color: Color, n: int, speed := 120.0) -> void:
	for i in n:
		sparks.append({pos = pos, speed = Vector2.from_angle(randf() * TAU) * randf_range(0.3, 1.0) * speed, color = color, age = randf() * 0.2})


func _read_events() -> void:
	var me := sim.me
	for e in sim.events:
		match e.t:
			"no":
				notice = e.text
				notice_t = 1.2
				sounds.play("no")
			"heal":
				# Healing that comes by itself is quiet, the rest is not.
				var atone: bool = e.from in ["Atonement", "Beacon", "Rejuvenation", "Lifebloom", "Wild Growth",
					"Riptide", "Healing Stream", "Healing Rain", "Renewing Mist", "Reversion", "Chorus", "Warm Note", "Encore", "Threads", "Needle", "Hare", "Lightwell", "Repair Drone", "Slow Sap", "Green Haze", "The Star", "Great Bear"]
				if atone:
					rings.append({pos = e.unit.pos, r = 22.0, color = GOLD, age = 0.1})
					sounds.play("atone", randf_range(0.95, 1.1))
				else:
					sounds.play("heal", 1.2 if e.big else 1.0)
				if e.amount >= 12:
					var i := sim.party.find(e.unit)
					_float(_frame(i).position + Vector2(FRAME.x - 34, 46), "+%d" % e.amount, GOLD if atone else Color("8ff08a"), 22 if e.big else 16)
			"hurt":
				flash[e.unit.id] = 1.0
				if e.unit.friend:
					var big: bool = e.amount > e.unit.max_hp * 0.25
					if e.amount > 25:
						_float(_frame(sim.party.find(e.unit)).position + Vector2(40, 46), "-%d" % e.amount, DANGER, 22 if big else 15)
					if big:
						shake = maxf(shake, 7)
						sounds.play("heavy")
					elif e.unit == me or e.unit.role == "tank":
						sounds.play("hit", randf_range(0.9, 1.2))
				elif e.from == "You":
					_float(e.unit.pos + Vector2(0, -e.unit.radius - 24), "%d" % e.amount, Color("ffd9a0"), 17)
			"jump":
				_beam(e.from.pos, e.unit.pos, Icons.COLORS[e.id], 4.0)
			"beat":
				sounds.play("tick", 1.5 if e.strong else 1.0)
			"note":
				sounds.play(e.id, 1.0 if e.good else 0.94)
				if e.good:
					_burst(sim.me.pos, Icons.COLORS[e.id], 8)
					_float(sim.me.pos - Vector2(0, 30), "on beat", COACH, 13)
			"soak":
				rings.append({pos = e.unit.pos, r = 24.0, color = Color("fff0b0"), age = 0.0})
			"attack":
				lunge[e.unit.id] = 1.0
				if e.unit.friend and e.unit.role == "ranged":
					_beam(e.unit.pos, e.target.pos, ROLES.ranged, 2.0)
			"bolt":
				_beam(e.unit.pos, e.target.pos, BOLT, 5.0)
				_burst(e.target.pos, BOLT, 10)
				sounds.play("hit", 0.7)
			"smash":
				_burst(e.target.pos, DANGER, 24, 220)
				rings.append({pos = e.target.pos, r = 60.0, color = DANGER, age = 0.0})
				shake = 10
			"toll":
				for r in [90.0, 190.0, 320.0]:
					rings.append({pos = e.unit.pos, r = r, color = Color("ffcf8a"), age = 0.0})
				shake = 12
				sounds.play("toll" if e.bell else "heavy", 1.0 if e.bell else 0.7)
			"stones":
				_burst(e.pos, Color("c98a6a"), 26, 200)
				sounds.play("heavy", 1.2)
				shake = maxf(shake, 5)
			"magic":
				_burst(e.unit.pos, MAGIC, 16)
				sounds.play("curse")
			"say":
				_say(e.text, 3.0)
			"wave":
				shake = maxf(shake, 4)
				sounds.play("heavy", 1.5)
			"eaten":
				if e.amount >= 12:
					_float(_frame(sim.party.find(e.unit)).position + Vector2(FRAME.x - 34, 46), "%d" % e.amount, WOUND, 16)
				sounds.play("atone", 0.8)
			"closed":
				_burst(e.unit.pos, WOUND, 18)
				sounds.play("purify", 0.8)
			"burst":
				_burst(e.unit.pos, WOUND, 30, 220)
				shake = maxf(shake, 7)
			"wound":
				_burst(e.unit.pos, KINDS[e.kind], 16)
				sounds.play("curse", 0.7)
			"bomb":
				rings.append({pos = e.pos, r = e.r, color = Color("ff8030"), age = 0.0})
				_burst(e.pos, Color("ff8030"), 40, 300)
				shake = maxf(shake, 9)
				sounds.play("heavy", 0.8)
			"help":
				_say(e.text)
				sounds.play("warn")
			"last":
				sounds.play("toll", 0.8)
			"foe_cast":
				if e.kind in ["tank", "all", "judge"]:
					sounds.play("warn", 1.0 if e.kind == "tank" else 0.75)
			"death":
				_burst(e.unit.pos, Color("cfd3dc") if e.unit.friend else Color("7a8a8a"), 24, 160)
				if e.unit.friend:
					_say("%s died" % e.unit.name if e.unit != me else "You died")
					sounds.play("death")
			"won", "lost":
				sounds.play(e.t)
				if e.t == "won":
					_won()
				journal.learn()
			"phoenix":
				_say("The %s saved %s" % ["Moonstone" if e.has("moon") else "Phoenix Feather", e.unit.name])
				_burst(e.unit.pos, Loot.RELIC_COLOR, 50, 240)
				sounds.play("legend")
			"praise":
				_float(e.unit.pos - Vector2(0, 40), e.text, COACH, 17)
				_burst(e.unit.pos, COACH, 14)
			"twice":
				_float(e.unit.pos - Vector2(0, 40), "Twice!", Loot.RELIC_COLOR, 18)
			"spell":
				_spell_look(e)
	sim.events.clear()


func _spell_look(e: Dictionary) -> void:
	var c: Color = Icons.COLORS.get(e.id, GOLD)
	var at: Vector2 = e.unit.pos
	match e.id:
		"shield":
			rings.append({pos = at, r = 30.0, color = c, age = 0.0})
			sounds.play("shield")
		"radiance", "growth", "tranquility", "dawn", "tide", "prayer", "sanctify", "hymn", "wave", "revival", "breath", "blossom", "repeat", "even", "brain", "chorus", "encore", "web", "cut", "herd", "world", "vent", "generator", "uncork", "flight", "hour":
			for p in sim.party:
				if p.alive:
					_beam(sim.me.pos, p.pos, c, 2.0)
					_burst(p.pos, c, 5)
			if e.id != "chorus":
				sounds.play("power", 1.3)
		"suppress", "ironbark", "blessing", "evangelism", "hands", "stone", "guardian", "cocoon", "dilation", "scab", "steady", "drop", "lullaby", "slow", "back", "stasis", "barrier", "lifeline", "shell", "bear", "plating", "overdrive", "flourish", "wrath", "apotheosis", "swift", "silk", "fortune", "tea", "twice":
			rings.append({pos = at, r = 54.0, color = c, age = 0.0})
			_burst(at, c, 20)
			sounds.play("clock" if e.id in ["slow", "back", "stasis"] else "power")
		"purify", "cure", "cleanse", "spirit", "hpurify", "detox", "natural", "undo", "draw", "tone", "antidote", "lick", "rite", "flush":
			_beam(sim.me.pos, at, c, 3.0)
			_burst(at, c, 12)
			sounds.play("purify")
		_:
			_beam(sim.me.pos, at, c, 3.0 if e.unit.friend else 5.0)
			_burst(at, c, 10)
			if e.id in ["warm", "ward", "sharp"]:
				pass
			elif e.id in ["hrewind", "anchor", "payback"]:
				sounds.play("clock", 1.2)
			elif not e.unit.friend:
				sounds.play("holy", 1.25 if e.id == "penance" else 1.0)
			elif e.id in ["rejuv", "lifebloom", "mist", "reversion", "echo", "mending", "stream", "brother", "knot", "hare", "tortoise", "owl", "ember", "dew", "moss", "well", "drone", "beacon", "card1", "card2", "card3"]:
				sounds.play("shield", 1.3)


func _beam(a: Vector2, b: Vector2, color: Color, width: float) -> void:
	beams.append({a = a, b = b, color = color, width = width, age = 0.0})


func _frame(i: int) -> Rect2:
	var gap := 8.0
	var left := (1280 - 5 * FRAME.x - 4 * gap) / 2
	return Rect2(Vector2(left + i * (FRAME.x + gap), FRAMES_Y), FRAME)


# --- Drawing ---

func _text(at: Vector2, text: String, size := 16, color := INK, width := -1.0, align := HORIZONTAL_ALIGNMENT_LEFT) -> void:
	draw_string_outline(font, at, text, align, width, size, 4, Color(0, 0, 0, 0.75))
	draw_string(font, at, text, align, width, size, color)


func _middle(y: float, text: String, size: int, color := INK, x := 0.0, w := 1280.0) -> void:
	_text(Vector2(x, y), text, size, color, w, HORIZONTAL_ALIGNMENT_CENTER)


func _button(r: Rect2, text: String, action: Callable, strong := false) -> void:
	var over := r.has_point(mouse)
	draw_rect(r, (GOLD if strong else Color("2b2e38")).lightened(0.12 if over else 0.0))
	var c := Color("1b1508") if strong else INK
	draw_string(font, r.position + Vector2(0, r.size.y / 2 + 7), text, HORIZONTAL_ALIGNMENT_CENTER, r.size.x, 20, c)
	clicks.append([r, action])


func _draw() -> void:
	clicks.clear()
	if sheet:
		_icon_sheet()
		return
	if keys_open:
		keys.screen()
		return
	if gear_open:
		treasure.screen()
		return
	if journal.open:
		journal.screen()
		return
	if sim == null:
		_menu()
		return
	draw_set_transform(Vector2(randf_range(-1, 1), randf_range(-1, 1)) * shake * 0.6)
	_ground()
	for u in sim.foes:
		_enemy(u)
	for u in sim.party:
		_friend(u)
	_threads()
	_ghost()
	_effects()
	draw_set_transform(Vector2.ZERO)
	draw_rect(Rect2(0, 500, 1280, 220), Color("0d0e12"))
	_boss_bar()
	_timeline()
	_alerts()
	_beat_bar()
	_cast_bar()
	_coach()
	for i in 5:
		_party_frame(i)
	_spell_bar()
	for f in floats:
		var c: Color = f.color
		c.a = clampf((1.1 - f.age) * 2, 0, 1)
		_text(f.pos - Vector2(0, f.age * 42), f.text, f.size, c)
	if banner_t > 0 and sim.phase == "fight":
		var c := Color("ffdca0")
		c.a = minf(1, banner_t * 2)
		_middle(256, banner, 30, c)
	if sim.phase != "fight":
		_between()
	elif paused:
		draw_rect(Rect2(0, 0, 1280, 720), Color(0, 0, 0, 0.65))
		_middle(280, "Paused", 40)
		_button(Rect2(540, 320, 200, 46), "Keep healing", func(): paused = false, true)
		_button(Rect2(540, 378, 200, 46), "Keys  (K)", func(): keys_open = true)
		_button(Rect2(540, 436, 200, 46), "Leave dungeon", func():
			journal.learn()
			_home())
	if lesson and not paused:
		_lesson()
	elif tipped and not paused:
		_tooltip(tipped)


func _ground() -> void:
	# Floor stones, a bit different each, with two braziers that flicker.
	var d: Dictionary = Sim.DUNGEONS[sim.dungeon]
	draw_rect(Rect2(-20, -20, 1320, 520), d.floor[0].darkened(0.28))
	for y in 8:
		for x in 17:
			var n := fposmod(sin(x * 12.99 + y * 78.23) * 43758.5, 1.0)
			var r := Rect2(x * 80 - 40 * (y % 2) - 20, 24 + y * 58, 77, 55)
			draw_rect(r, d.floor[0].lerp(d.floor[1], n))
	for p: Vector2 in [Vector2(205, 78), Vector2(1075, 78), Vector2(205, 450), Vector2(1075, 450)]:
		var f := 1 + 0.07 * sin(clock * 9 + p.x) + 0.05 * sin(clock * 23 + p.y)
		for i in 6:
			draw_circle(p, (165 - i * 26) * f, Color(d.fire, 0.025))
		draw_circle(p, 11, Color("3b2c22"))
		draw_circle(p, 7 * f, d.fire)
	for t in sim.own.get("totems", []):
		var c: Color = Icons.COLORS[t.id]
		if t.id == "rain":
			draw_circle(t.pos, t.r, Color(c, 0.14))
			draw_arc(t.pos, t.r, 0, TAU, 48, Color(c, 0.6), 2, true)
			for i in 14:
				var h := fposmod(i * 0.37 + clock * 1.6, 1.0)
				var q: Vector2 = t.pos + Vector2.from_angle(i * 2.4) * t.r * sqrt(fposmod(i * 0.618, 1.0)) * 0.9
				draw_line(q - Vector2(0, 26 * (1 - h)), q - Vector2(0, 26 * (1 - h) - 8), Color(c, 0.7), 2)
		else:
			draw_arc(t.pos, 30 + 8 * (1 - t.tick / t.every), 0, TAU, 32, Color(c, 0.5 * t.tick / t.every), 2, true)
			Icons.draw(self, t.id, Rect2(t.pos - Vector2(13, 13), Vector2(26, 26)))
			_bar(Rect2(t.pos + Vector2(-13, 16), Vector2(26, 3)), t.left / t.total, c)
	if sim.slowed > 0 or sim.own.get("soft", 0.0) > 0:
		draw_rect(Rect2(-20, -20, 1320, 520), Color(0.35, 0.45, 0.9, 0.1))
	if sim.storm:
		# The colour of what hurts everyone rolls over the floor.
		var c: Color = d.fire
		draw_rect(Rect2(-20, -20, 1320, 520), Color(c, 0.1 + 0.04 * sin(clock * 6)))
		for i in 7:
			var y := fposmod(i * 76 - clock * (70 if sim.dungeon == 1 else -130), 520.0)
			for x in 13:
				if sim.dungeon == 1:
					draw_arc(Vector2(x * 105 + 40 * sin(clock + i), y), 30, PI * 1.15, PI * 1.85, 10, Color(c, 0.4), 3, true)
				else:
					draw_circle(Vector2(fposmod(x * 105 + i * 37 + 20 * sin(clock * 2 + x), 1280.0), y), 3, Color(c, 0.7))
	if sim.dark > 0:
		draw_rect(Rect2(-20, -20, 1320, 520), Color(0.02, 0.02, 0.08, 0.6 * minf(1, sim.dark)))
	for z in sim.zones:
		if z.warn > 0:
			draw_circle(z.pos, z.r, Color(1, 0.25, 0.15, 0.16))
			draw_circle(z.pos, z.r * (1 - z.warn / 2.0), Color(1, 0.25, 0.15, 0.25))
			draw_arc(z.pos, z.r, 0, TAU, 48, DANGER, 3, true)
		else:
			draw_circle(z.pos, z.r, Color(0.75, 0.2, 0.1, 0.38))
			draw_arc(z.pos, z.r, 0, TAU, 48, Color(DANGER, 0.7), 2, true)


func _body(u: Sim.Unit, color: Color) -> Vector2:
	var dir := Vector2(1, 0) if u.friend else Vector2(-1, 0)
	var p: Vector2 = u.pos + dir * 9 * lunge.get(u.id, 0.0)
	var c := color.lerp(Color.WHITE, (0.7 if u.friend else 0.3) * flash.get(u.id, 0.0))
	draw_set_transform(p + Vector2(0, u.radius * 0.75), 0, Vector2(1, 0.4))
	draw_circle(Vector2.ZERO, u.radius * 1.15, Color(0, 0, 0, 0.35))
	draw_set_transform(Vector2.ZERO)
	draw_circle(p, u.radius, c.darkened(0.45))
	draw_circle(p - Vector2(0, 2), u.radius - 3, c)
	return p


func _friend(u: Sim.Unit) -> void:
	if not u.alive:
		draw_circle(u.pos, u.radius * 0.8, Color(0.4, 0.42, 0.45, 0.5))
		_cross_mark(u.pos, 8, Color("15171b"))
		return
	if u == hover or u == sim.selected:
		draw_arc(u.pos, u.radius + 9, 0, TAU, 32, Color(INK, 0.9 if u == hover else 0.45), 2, true)
	var p := _body(u, ROLES[u.role])
	var dark := Color("1b1d22")
	match u.role:
		"tank":
			draw_colored_polygon(Icons._at(p, 0.62, [-13, -13, 0, -17, 13, -13, 11, 5, 0, 17, -11, 5]), dark)
		"healer":
			Icons._cross(self, p - Vector2(0, 2), 9, 3, Color("b98a1e"))
		"melee":
			draw_line(p + Vector2(-7, 7), p + Vector2(8, -9), dark, 4)
			draw_line(p + Vector2(-7, 0), p + Vector2(0, 7), dark, 3)
		"ranged":
			draw_arc(p, 9, -PI / 2, PI / 2, 14, dark, 3)
			draw_line(p + Vector2(-8, 0), p + Vector2(9, 0), dark, 2)
	if u.atonement > 0:
		draw_arc(p, u.radius + 4, -PI / 2, -PI / 2 + TAU * u.atonement / u.atonement_max, 32, GOLD, 3, true)
	if u.hots:
		draw_arc(p, u.radius + 4, 0, TAU, 32, Color(Icons.COLORS.rejuv, 0.35 + 0.2 * u.hots.size()), 3, true)
	if u == sim.beacon:
		draw_arc(p, u.radius + 5, 0, TAU, 32, GOLD, 2, true)
	if u.shield > 0:
		draw_circle(p, u.radius + 7, Color(1, 0.95, 0.7, 0.16))
	if u.guard > 0:
		draw_arc(p, u.radius + 11, 0, TAU, 32, Icons.COLORS.suppress, 3, true)
	if sim.healer.NAME == "Spirit Shepherd":
		var x := -24.0
		for a in sim.healer.with(sim, u):
			var w: float = lerpf(13, 30, sim.healer.size(sim, a))
			Icons.draw(self, a, Rect2(p + Vector2(x - w / 2, -u.radius - 8 - w), Vector2(w, w)))
			x += 24
	if u.swallow:
		draw_arc(p, u.radius + 6, -PI / 2, -PI / 2 + TAU * u.swallow.eats / u.swallow.most, 32, WOUND, 5, true)
	if u.bleed:
		for i in 3:
			draw_circle(p + Vector2(-10 + i * 10, u.radius + 2 + fposmod(clock * 30 + i * 7, 14.0)), 3, BLOOD)
	if u.magic.has("bomb"):
		draw_circle(p, sim.BOMB, Color(1, 0.5, 0.2, 0.08))
		draw_arc(p, sim.BOMB, 0, TAU, 64, Color("ff8030") if not sim.clear(u) else Color("70e090"), 3, true)
	if u.magic:
		# Big, and above everything else: this one waits for you.
		draw_arc(p, u.radius + 12 + 3 * sin(clock * 10), 0, TAU, 32, MAGIC, 4, true)
		_badge(p + Vector2(-u.radius - 30, 0), 15, u)
	_text(p + Vector2(-50, u.radius + 18), u.name, 13, INK, 100, HORIZONTAL_ALIGNMENT_CENTER)


## The key that removes magic, or how long until it works again.
func _badge(at: Vector2, size: float, u: Sim.Unit) -> void:
	var c: Dictionary = sim.healer.cure(sim, u)
	var wait: float = c.left
	draw_circle(at, size + 3, Color(0.06, 0.02, 0.1))
	if not journal.knows(u.magic.name):
		draw_circle(at, size, MAGIC)
		_middle(at.y + size * 0.4, "?", int(size * 1.15), Color.WHITE, at.x - 30, 60)
		return
	if not sim.clear(u):
		draw_circle(at, size, Color("6b4a2a"))
		_middle(at.y + 4, "wait", 12, Color.WHITE, at.x - 30, 60)
		return
	draw_circle(at, size + (1.5 * sin(clock * 10) if wait <= 0 else 0.0), MAGIC if wait <= 0 else Color("4b3a63"))
	_middle(at.y + size * 0.4, (keys.of(sim.spell(c.id).key, true) if c.id else "") if wait <= 0 else str(ceili(wait)), int(size * 1.15), Color.WHITE, at.x - 30, 60)


## What is printed on the key of a spell.
func _key(s: Dictionary) -> String:
	return keys.of(s.key)


## The Hourkeeper from a few seconds ago, pale and see-through.
func _ghost() -> void:
	if sim.healer.NAME != "Hourkeeper" or sim.own.ghost.is_empty():
		return
	var g: Dictionary = sim.own.ghost
	var c := Color("bfe8ff")
	draw_circle(g.pos, sim.me.radius, Color(c, 0.35))
	draw_arc(g.pos, sim.me.radius, 0, TAU, 32, Color(c, 0.8), 2, true)
	draw_arc(g.pos, sim.me.radius + 6, -PI / 2, -PI / 2 + TAU * (1 - g.age / sim.healer.LOOP), 32, Color(Icons.COLORS.hrewind, 0.9), 2.5, true)
	Icons._cross(self, g.pos - Vector2(0, 2), 9, 3, Color(1, 1, 1, 0.7))
	_middle(g.pos.y - 24, "Past you", 12, c, g.pos.x - 50, 100)


## The Threadweaver's threads: thin when slack, thick when tight, red when about to snap.
func _threads() -> void:
	if sim.chain:
		var c: Color = LINK if sim.gap() <= sim.GAP else DANGER.lerp(Color.WHITE, 0.3 + 0.3 * sin(clock * 14))
		var way: Vector2 = sim.chain.b.pos - sim.chain.a.pos
		for i in int(way.length() / 15):
			draw_arc(sim.chain.a.pos + way.normalized() * (i * 15 + 8), 6, 0, TAU, 12, c, 2.5, true)
	if sim.healer.NAME != "Threadweaver" or not sim.me.alive:
		return
	var all: Array = sim.healer.tied(sim)
	var safe: bool = sim.own.web > 0 or sim.own.silk > 0
	if sim.own.tied and not safe:
		draw_arc(sim.me.pos, sim.healer.SNAP, 0, TAU, 96, Color(1, 1, 1, 0.22), 2, true)
	for u in all:
		var far: float = sim.me.pos.distance_to(u.pos)
		var k: float = sim.healer.tight(sim, u)
		var c: Color = Color("8a6a80").lerp(Color("ff9ad8"), k)
		if not safe and far > sim.healer.SNAP - 30:
			c = DANGER.lerp(Color.WHITE, 0.3 + 0.3 * sin(clock * 20))
		var last: Vector2 = sim.me.pos
		for i in range(1, 17):
			var q: Vector2 = sim.me.pos.lerp(u.pos, i / 16.0) + Vector2(0, sin(i / 16.0 * PI) * 34 * (1 - k))
			var hot: bool = sim.foes.any(func(f): return f.alive and f.pos.distance_to(q) < f.radius)
			draw_line(last, q, Color("ff5a40") if hot and k > 0.05 else c, 1.5 + 3.5 * k + (2.0 if hot else 0.0), true)
			last = q


func _cross_mark(p: Vector2, r: float, c: Color) -> void:
	draw_line(p - Vector2(r, r), p + Vector2(r, r), c, 3)
	draw_line(p + Vector2(-r, r), p + Vector2(r, -r), c, 3)


func _enemy(u: Sim.Unit) -> void:
	if not u.alive:
		draw_circle(u.pos, u.radius * 0.7, Color(0.1, 0.11, 0.12, 0.5))
		return
	if u == sim.foe:
		draw_arc(u.pos, u.radius + 8, clock, clock + TAU * 0.9, 40, DANGER, 2.5, true)
	var bone := Color("c8c2ae")
	var p: Vector2
	match u.kind:
		"skeleton", "brute":
			p = _body(u, bone if u.kind == "skeleton" else Color("a08c74"))
			var s := u.radius / 18
			draw_circle(p + Vector2(-6, -2) * s, 3.5 * s, Color("201a16"))
			draw_circle(p + Vector2(5, -2) * s, 3.5 * s, Color("201a16"))
			draw_line(p + Vector2(-6, 8) * s, p + Vector2(5, 8) * s, Color("201a16"), 2 * s)
		"drowned":
			p = _body(u, Color("5f9a94"))
			draw_circle(p + Vector2(-6, -3), 4, Color("e8f4c8"))
			draw_circle(p + Vector2(6, -3), 4, Color("e8f4c8"))
			draw_arc(p + Vector2(0, 9), 6, PI, TAU, 10, Color("173130"), 3)
		"slag", "golem":
			p = _body(u, Color("5a4640") if u.kind == "slag" else Color("6a6a74"))
			var s := u.radius / 20
			for l in [[-12, -9, -3, 2], [-3, 2, -9, 12], [-3, 2, 10, 6], [10, 6, 14, -6]]:
				draw_line(p + Vector2(l[0], l[1]) * s, p + Vector2(l[2], l[3]) * s, Color("ff7a30").lerp(Color("ffd070"), 0.5 + 0.5 * sin(clock * 4)), 3 * s)
			draw_rect(Rect2(p + Vector2(-9, -11) * s, Vector2(6, 4) * s), Color("ffd070"))
			draw_rect(Rect2(p + Vector2(4, -11) * s, Vector2(6, 4) * s), Color("ffd070"))
		"sela", "mira":
			p = _body(u, Color("3f8fa8") if u.kind == "sela" else Color("8a5fb0"))
			draw_arc(p + Vector2(0, -3), 17, PI * 0.95, PI * 2.05, 20, Color("e0d0a0") if u.kind == "sela" else Color("d06a8a"), 9, true)
			draw_circle(p + Vector2(-6, 2), 3, Color("10222a"))
			draw_circle(p + Vector2(6, 2), 3, Color("10222a"))
			draw_circle(p + Vector2(0, 13), 3 + 2 * absf(sin(clock * 5)) if sim.storm or u.cast else 2.0, Color("10222a"))
		"brine":
			p = _body(u, Color("3c7a70"))
			for i in 8:
				var a := i * TAU / 8 + 0.15 * sin(clock * 2 + i)
				var tip := p + Vector2.from_angle(a) * (66 + 6 * sin(clock * 3 + i * 2))
				draw_line(p + Vector2.from_angle(a) * 40, tip, Color("2f645c"), 11, true)
				draw_circle(tip, 7, Color("8fd0b8"))
			for e in [Vector2(-16, -12), Vector2(0, -20), Vector2(16, -12)]:
				draw_circle(p + e, 7, Color("f0ffb0"))
				draw_circle(p + e + Vector2(-2, 1), 3, Color("102420"))
			draw_arc(p + Vector2(0, 10), 18, 0.2, PI - 0.2, 16, Color("102420"), 6, true)
		"drake":
			var up: float = clampf(minf(u.flying, 12 - u.flying), 0, 1) if u.flying > 0 else 0.0
			if up > 0:
				draw_circle(u.pos + Vector2(0, 50), u.radius * 0.9, Color(0, 0, 0, 0.35))
			var flap := sin(clock * (9 if up > 0 else 2)) * (22 if up > 0 else 6)
			var at := u.pos - Vector2(0, 46 * up)
			for side in [-1, 1]:
				draw_colored_polygon(PackedVector2Array([at + Vector2(side * 20, -8), at + Vector2(side * 104, -52 + flap), at + Vector2(side * 84, 4 + flap * 0.5), at + Vector2(side * 56, 2 + flap * 0.3), at + Vector2(side * 30, 22)]), Color("7a2c20"))
			p = _body(u, Color("b04a2c")) if up <= 0 else at
			if up > 0:
				draw_circle(p, u.radius, Color("b04a2c").lerp(Color.WHITE, 0.3 * flash.get(u.id, 0.0)))
			for side in [-1, 1]:
				draw_colored_polygon(Icons._at(p, 1.0, [side * 14, -38, side * 30, -64, side * 30, -32]), Color("e8cfa0"))
				draw_colored_polygon(Icons._at(p, 1.0, [side * 8, -12, side * 26, -22, side * 22, -8]), Color("ffd050"))
			draw_colored_polygon(Icons._at(p, 1.0, [-14, 8, 14, 8, 8, 32, -8, 32]), Color("8a3522"))
			draw_circle(p + Vector2(-5, 24), 2.5, Color("ffb040"))
			draw_circle(p + Vector2(5, 24), 2.5, Color("ffb040"))
		"gaoler":
			p = _body(u, Color("5c6274"))
			draw_rect(Rect2(p + Vector2(-26, -22), Vector2(52, 40)), Color("1a1c24"))
			for i in 5:
				draw_rect(Rect2(p + Vector2(-25 + i * 11.5, -26), Vector2(5, 48)), Color("aab2c8"))
			draw_circle(p + Vector2(-9, -4), 4, DANGER)
			draw_circle(p + Vector2(9, -4), 4, DANGER)
			for k in 6:
				draw_arc(p + Vector2(-46 + 6 * sin(clock * 2), 10 + k * 9), 5, 0, TAU, 10, Color("aab2c8"), 2.5, true)
		"moth":
			var flap := 1.0 + 0.18 * sin(clock * 7)
			for side in [-1, 1]:
				draw_colored_polygon(PackedVector2Array([u.pos + Vector2(side * 8, -10), u.pos + Vector2(side * 78 * flap, -62), u.pos + Vector2(side * 92 * flap, -14), u.pos + Vector2(side * 30, 12)]), Color("8d86b8"))
				draw_colored_polygon(PackedVector2Array([u.pos + Vector2(side * 8, 6), u.pos + Vector2(side * 70 * flap, 20), u.pos + Vector2(side * 46 * flap, 56)]), Color("6c6498"))
				draw_circle(u.pos + Vector2(side * 62 * flap, -30), 9, Color("f0e6a8"))
				draw_circle(u.pos + Vector2(side * 62 * flap, -30), 4, Color("2a2440"))
			p = _body(u, Color("cfc8e8"))
			for side in [-1, 1]:
				draw_line(p + Vector2(side * 8, -36), p + Vector2(side * 24, -62), Color("cfc8e8"), 3, true)
				draw_circle(p + Vector2(side * 13, -8), 9, Color("2a2440"))
				draw_circle(p + Vector2(side * 10, -11), 3, Color.WHITE)
		"king":
			p = _body(u, Color("34304e"))
			draw_circle(p + Vector2(0, 4), 30, Color("0b0a14"))
			draw_circle(p + Vector2(-11, 0), 5 + sin(clock * 4), Color("b8c4ff"))
			draw_circle(p + Vector2(11, 0), 5 + sin(clock * 4), Color("b8c4ff"))
			draw_colored_polygon(Icons._at(p, 1.0, [-34, -28, -36, -62, -18, -46, 0, -70, 18, -46, 36, -62, 34, -28]), Color("d8c078"))
			draw_circle(p + Vector2(0, -42), 5, Color("b8c4ff"))
		"bell":
			p = _body(u, Color("6d5a3c"))
			# A bell with one eye.
			draw_colored_polygon(Icons._at(p, 1.55, [-5, -18, 5, -18, 11, -8, 13, 8, 18, 15, -18, 15, -13, 8, -11, -8]), Color("d09a45"))
			draw_circle(p + Vector2(sin(clock * 3) * 6, 27), 7, Color("7a5320"))
			draw_circle(p + Vector2(0, -2), 9, Color("1c130a"))
			draw_circle(p + Vector2(-3, -2), 4, DANGER)
		_:
			p = _body(u, {leech = Color("4a7040"), spawn = Color("4a7040"), priest = Color("a04820")}.get(u.kind, Color("5a3d78")))
			draw_colored_polygon(Icons._at(p, 0.7, [0, -18, 13, 2, 9, 14, -9, 14, -13, 2]), Color("2a1b3b"))
			draw_circle(p + Vector2(-4, 0), 2.5, MAGIC.lightened(0.4))
			draw_circle(p + Vector2(4, 0), 2.5, MAGIC.lightened(0.4))
	if not u.boss:
		var r := Rect2(p.x - 32, p.y - u.radius - 15, 64, 7)
		_bar(r, shown.get(u.id, u.hp) / u.max_hp, Color("c2473c"))
		if u.cast:
			var heavy: bool = u.cast.kind in ["tank", "all"]
			var c := Rect2(p.x - 50, r.position.y - 21, 100, 16) if heavy else Rect2(r.position + Vector2(0, 9), Vector2(64, 5))
			_bar(c, 1 - u.cast.left / u.cast.total, KINDS[u.cast.kind])
			if heavy:
				_middle(c.position.y + 13, u.cast.name, 13, Color.WHITE, c.position.x, c.size.x)
	# Who the spell is for.
	if u.cast and u.cast.target:
		var c: Color = KINDS[u.cast.kind]
		draw_dashed_line(p, u.cast.target.pos, Color(c, 0.75), 4 if u.cast.kind == "tank" else 2, 10)
	if u.cast and u.cast.kind == "tank" and u.cast.target:
		# A ring that closes on the target: when it touches, it hits.
		draw_arc(u.cast.target.pos, 24 + 60 * u.cast.left / u.cast.total, 0, TAU, 40, DANGER, 4, true)
	elif u.cast and u.cast.kind in ["all", "judge"]:
		draw_arc(p, u.radius + 520 * (1 - u.cast.left / u.cast.total), 0, TAU, 64, Color(EVERYONE, 0.7), 5, true)


func _bar(r: Rect2, part: float, c: Color) -> void:
	draw_rect(r.grow(1.5), Color(0, 0, 0, 0.8))
	draw_rect(Rect2(r.position, Vector2(r.size.x * clampf(part, 0, 1), r.size.y)), c)


func _effects() -> void:
	for b in beams:
		var a: float = 1 - b.age / 0.28
		draw_line(b.a, b.b, Color(b.color, a * 0.35), b.width * 3, true)
		draw_line(b.a, b.b, Color(b.color.lightened(0.4), a), b.width * a, true)
	for r in rings:
		var k: float = r.age / 0.5
		draw_arc(r.pos, r.r * (0.6 + 0.6 * k), 0, TAU, 40, Color(r.color, 1 - k), 3, true)
	for s in sparks:
		draw_circle(s.pos, 3 * (1 - s.age / 0.8), Color(s.color, 1 - s.age / 0.6))


func _boss_bar() -> void:
	_text(Vector2(24, 34), "%s   %s" % [sim.fight().name, Loot.rung_name(sim.rung)], 15, DIM)
	if sim.phase == "fight":
		_text(Vector2(24, 54), "%d:%02d" % [int(sim.fight_time) / 60, int(sim.fight_time) % 60], 15, DIM)
	var bosses: Array = sim.foes.filter(func(f): return f.boss)
	for i in bosses.size():
		var u: Sim.Unit = bosses[i]
		if not u.alive:
			continue
		var wide := 500.0 if bosses.size() == 1 else 310.0
		var r := Rect2(390 if bosses.size() == 1 else 325 + i * 322, 20, wide, 24)
		_bar(r, shown.get(u.id, u.hp) / u.max_hp, Color("b03a30"))
		var marks: Array = [0.3, 0.6] if u.kind == "bell" else u.info.get("flies", [u.info.helpers_at] if u.info.has("helpers_at") else [])
		for at in marks:
			draw_line(r.position + Vector2(wide * at, 0), r.position + Vector2(wide * at, 24), Color(0, 0, 0, 0.6), 2)
		_middle(38, "%s  %d%%" % [u.name, ceili(u.hp / u.max_hp * 100)], 16, INK, r.position.x, wide)
		if u.cast and u.cast.kind not in ["tank", "all"]:
			# Big hits are in the warnings instead.
			var c := Rect2(r.position.x + 30, 52, wide - 60, 22)
			_bar(c, 1 - u.cast.left / u.cast.total, KINDS[u.cast.kind].darkened(0.35))
			_middle(69, "%s  %.1f" % [u.cast.name, u.cast.left], 15, INK, c.position.x, c.size.x)


func _timeline() -> void:
	if sim.phase != "fight":
		return
	var y := 34.0
	var what := {all = "everyone", tank = "heavy", magic = "heal it" if "can't" in sim.healer.CURE else "remove it", zone = "walk", swallow = "heal it", bleed = "bleeding", judge = "fill up", link = "chains", greed = "no heals", dark = "dark"}
	for m in sim.upcoming().filter(func(x): return x.left < 15).slice(0, 4):
		var near: bool = m.left < 5
		var c: Color = KINDS[m.kind] if journal.knows(m.name) else Color("6a6e7c")
		var r := Rect2(1014, y - 18, 246, 25)
		if near and m.kind in ["all", "tank"] and journal.knows(m.name):
			draw_rect(r.grow(3), Color(c, 0.6 + 0.4 * sin(clock * 8)))
		_bar(r, m.left / 15.0, c.darkened(0.3))
		draw_rect(Rect2(r.position, Vector2(6, r.size.y)), c)
		var known: bool = journal.knows(m.name)
		_text(Vector2(1027, y), m.name if known else "???", 16)
		_text(Vector2(1120, y), what[m.kind] if known else "new", 13, Color(INK, 0.75), 102, HORIZONTAL_ALIGNMENT_RIGHT)
		_text(Vector2(1160, y), "%d" % ceili(m.left), 17, INK, 94, HORIZONTAL_ALIGNMENT_RIGHT)
		y += 33


## The trouble you can do something about now, most urgent first:
## [{kind, text, key, left, part, soon}], key is what to press, or "" when nothing is ready.
func alerts() -> Array:
	var rows := []
	if not sim.me.alive:
		return rows
	for z in sim.zones:
		if sim.me.pos.distance_to(z.pos) < z.r + 8:
			rows.append({kind = "zone", text = "Walk out of the circle!", key = "", left = maxf(0, z.warn), part = z.warn / 2.0, soon = false})
			break
	for p in sim.party:
		if p.alive and p.magic:
			if not journal.knows(p.magic.name):
				rows.append({kind = "magic", text = "%s on %s. What does it do?" % [p.magic.name, "you" if p == sim.me else p.name], key = "", left = p.magic.left, stuck = true, part = 1.0, soon = false})
				continue
			if not sim.clear(p):
				rows.append({kind = "zone", text = "You carry the bomb: walk away from everyone!" if p == sim.me else "%s carries a bomb and runs away" % p.name,
					key = "", left = p.magic.left, part = p.magic.left / 14.0, soon = false, wait = true})
				continue
			var c: Dictionary = sim.healer.cure(sim, p)
			var who: String = "you" if p == sim.me else p.name
			rows.append({kind = "magic", text = "%s on %s: %s" % [p.magic.name, who, c.say] if c.id == "" else "Remove %s from %s" % [p.magic.name, "yourself" if p == sim.me else who],
				key = _key(sim.spell(c.id)) if c.id and c.left <= 0 else "", left = c.left if c.id else p.magic.left, stuck = c.id == "", part = 1.0, soon = false})
	if sim.storm:
		var c := {kind = "all", target = null}
		rows.append({kind = "all", text = "%s hurts everyone" % sim.storm.name, key = _answer(c) if journal.knows(sim.storm.name) else "", left = sim.storm.left, part = sim.storm.left / sim.storm.total, soon = false})
	for f in sim.foes:
		if f.alive and f.cast and f.cast.kind in ["tank", "all"]:
			var who: String = "everyone" if f.cast.kind == "all" else "you" if f.cast.target == sim.me else f.cast.target.name
			var safe: bool = f.cast.kind == "tank" and f.cast.target.guard > 0
			rows.append({kind = f.cast.kind, text = "%s hits %s%s" % [f.cast.name, who, ", protected" if safe else ""],
				key = "" if safe or not journal.knows(f.cast.name) else _answer(f.cast), left = f.cast.left, part = f.cast.left / f.cast.total, soon = false})
	if sim.charges.has("dissonance") and sim.spell("dissonance").since <= sim.learned and sim.charges.dissonance > 0 and sim.mana >= 10:
		for f in sim.foes:
			if f.alive and f.cast and f.cast.kind == "magic" and journal.knows(f.cast.name):
				rows.append({kind = "magic", text = "%s casts %s: break it" % [f.name, f.cast.name], key = _key(sim.spell("dissonance")), left = 0.0, part = f.cast.left / f.cast.total, soon = false})
				break
	for f in sim.foes:
		if f.alive and f.cast and f.cast.kind == "judge":
			var below: int = sim.party.filter(func(p): return p.alive and p.hp < p.max_hp * f.cast.need).size()
			var known: bool = journal.knows(f.cast.name)
			rows.append({kind = "judge", text = f.cast.name + ". What does it do?" if not known else "%s: everyone is above the line" % f.cast.name if below == 0 else "%s: get %d above the line" % [f.cast.name, below],
				key = _answer(f.cast) if known and below else "", left = f.cast.left, part = f.cast.left / f.cast.total, soon = false})
	for p in sim.party:
		if p.alive and p.greed:
			var who: String = "yourself" if p == sim.me else p.name
			rows.append({kind = "greed", text = "Don't heal %s" % who if journal.knows(p.greed.name) else "%s on %s. What does it do?" % [p.greed.name, "you" if p == sim.me else p.name], key = "", left = p.greed.left, part = p.greed.left / p.greed.total, soon = false})
	if sim.chain and sim.gap() > sim.GAP:
		var low: Sim.Unit = sim.chain.a if sim.chain.a.hp / sim.chain.a.max_hp < sim.chain.b.hp / sim.chain.b.max_hp else sim.chain.b
		rows.append({kind = "link", text = "Chains: heal %s up" % ("yourself" if low == sim.me else low.name) if journal.knows(sim.chain.name) else "%s. What do they do?" % sim.chain.name, key = "", left = sim.chain.left, part = sim.chain.left / sim.chain.total, soon = false})
	for p in sim.party:
		if p.alive and p.swallow and not journal.knows(p.swallow.name):
			rows.append({kind = "swallow", text = "%s on %s. What does it do?" % [p.swallow.name, "you" if p == sim.me else p.name], key = "", left = p.swallow.left, part = p.swallow.left / p.swallow.total, soon = false})
		elif p.alive and p.swallow:
			rows.append({kind = "swallow", text = "Heal %s: %s swallows %d more" % ["yourself" if p == sim.me else p.name, p.swallow.name, p.swallow.eats], key = "", left = p.swallow.left, part = p.swallow.left / p.swallow.total, soon = false})
	for m in sim.upcoming():
		if m.left < 4 and m.kind in ["tank", "all"] and journal.knows(m.name):
			rows.append({kind = m.kind, text = "Soon: %s" % m.name, key = "", left = m.left, part = 0.0, soon = true})
	return rows.slice(0, 3)


## The best spell against this hit that is ready, as "R  Ironbark".
func _answer(c: Dictionary) -> String:
	for id in sim.healer.answers(sim, "heavy" if c.kind == "tank" else "all"):
		var s: Dictionary = sim.spell(id)
		if s.get("since", 0) <= sim.learned and sim.charges[id] > 0 and sim.mana >= s.mana and sim.holy >= s.get("power", 0):
			if sim.healer.blocked(sim, id, c.target if s.on == "friend" and c.target else sim.me) == "":
				return "%s  %s" % [_key(s), sim.healer.face(sim, s)[1]]
	return ""


func _alerts() -> void:
	if sim.phase != "fight":
		return
	var y := 54.0
	if sim.foes.any(func(f): return f.alive and f.boss and f.cast and f.cast.kind not in ["tank", "all"]):
		y = 84.0
	for a in alerts():
		var c: Color = KINDS[a.kind]
		var h := 26.0 if a.soon else 38.0
		var r := Rect2(370, y, 540, h)
		if a.soon:
			r = Rect2(520, y, 240, h)
		else:
			draw_rect(r.grow(3), Color(c, 0.65 + 0.35 * sin(clock * 9)))
		draw_rect(r, Color(0.05, 0.04, 0.06, 0.9))
		draw_rect(Rect2(r.position, Vector2(r.size.x * clampf(a.part, 0, 1), h)), Color(c, 0.4))
		if a.soon:
			_middle(y + 19, "%s  %d" % [a.text, ceili(a.left)], 16, c.lightened(0.3), r.position.x, r.size.x)
		else:
			_text(Vector2(r.position.x + 12, y + 26), a.text, 20, Color.WHITE)
			var right: String = a.key
			if a.has("wait"):
				right = "Wait   %.0f" % a.left
			elif a.get("stuck", false):
				right = "%d s left" % ceili(a.left)
			elif a.kind == "magic":
				right = "Press " + a.key if a.key else "ready in %d" % ceili(a.left)
			elif a.left > 0:
				right += "   %.1f" % a.left
			_text(Vector2(r.position.x, y + 26), right, 18, GOLD if a.key else DIM, r.size.x - 12, HORIZONTAL_ALIGNMENT_RIGHT)
		y += h + 9


## Two lines that meet on every beat.
func _beat_bar() -> void:
	if sim.healer.beat() <= 0 or sim.phase != "fight":
		return
	var each: float = sim.healer.beat()
	var part: float = fmod(sim.fight_time, each) / each
	var near: bool = sim.healer.off(sim) <= sim.healer.LATE
	draw_rect(Rect2(480, 458, 320, 20), Color(0, 0, 0, 0.7))
	draw_rect(Rect2(640 - 56, 458, 112, 20), Color(COACH, 0.45 if near else 0.15))
	for side in [-1, 1]:
		for k in 2:
			var x: float = 640 + side * (1 - part + k) * 160 * 0.5 * 2
			if absf(x - 640) <= 160:
				draw_line(Vector2(x, 460), Vector2(x, 476), INK, 3)
	draw_line(Vector2(640, 456), Vector2(640, 480), COACH, 3)


func _cast_bar() -> void:
	var r := Rect2(480, 458, 320, 20)
	if sim.casting:
		var s: Dictionary = sim.casting.spell
		var part: float = sim.casting.left / sim.casting.total
		_bar(r, part if s.has("channel") else 1 - part, Icons.COLORS[s.id].darkened(0.3))
		if s.has("hold"):
			for k in [0.285, 0.617]:
				draw_line(r.position + Vector2(r.size.x * k, 0), r.position + Vector2(r.size.x * k, 20), INK, 2)
		_middle(473, s.name + ("" if sim.casting.target == null else "  >  " + sim.casting.target.name), 14)
	elif notice_t > 0:
		_middle(473 if sim.healer.beat() <= 0 else 412, notice, 16, Color(1, 0.55, 0.45, minf(1, notice_t * 3)))


func _coach() -> void:
	if sim.phase != "fight" or lesson:
		return
	if coach and sim.casting and sim.casting.spell.has("hold"):
		var ripe: bool = sim.casting.left < 0.65
		_middle(440, "Now! Press it again" if ripe else "Hold your breath...", 17, GOLD if ripe else COACH)
		return
	if advice.is_empty():
		return
	var text: String = advice.get("text", "")
	if text == "":
		text = sim.healer.why(sim, advice.id, advice.target)
		if "%s" in text:
			text = text % ("yourself" if advice.target == sim.me else advice.target.name)
		var spell := sim.spell(advice.id)
		if spell.on == "both" and not advice.target.friend and "%s" in text:
			text = "%s on the enemy: nobody needs you right now" % spell.name
		text = "%s   %s" % [_key(spell), text]
	_middle(440, text, 17, COACH)


func _party_frame(i: int) -> void:
	var u: Sim.Unit = sim.party[i]
	var r := _frame(i)
	# Anything aimed at this friend right now.
	var threat := {}
	for f in sim.foes:
		if f.alive and f.cast and (f.cast.target == u or f.cast.kind == "all"):
			if threat.is_empty() or f.cast.damage > threat.damage:
				threat = f.cast
	var edge := Color("363a45")
	if u == sim.selected: edge = Color(INK, 0.75)
	if u == hover: edge = Color.WHITE
	if advice.get("target") == u and sim.spell(advice.id).on != "self": edge = COACH.lerp(Color.WHITE, 0.3 + 0.3 * sin(clock * 8))
	if threat and threat.kind in ["tank", "all"]: edge = KINDS[threat.kind]
	if u.swallow: edge = WOUND
	if u.greed: edge = GREED
	if u.magic: edge = MAGIC.lerp(Color.WHITE, 0.25 + 0.25 * sin(clock * 10))
	draw_rect(r.grow(5 if u.magic or threat and threat.kind in ["tank", "all"] else 3), edge)
	draw_rect(r, PANEL)
	var h := Rect2(r.position + Vector2(4, 4), Vector2(r.size.x - 8, 56))
	draw_rect(h, Color("2a1517") if u.alive else Color("1b1c20"))
	if not u.alive:
		_middle(h.position.y + 35, "You are dead" if u == sim.me else u.name + " is dead", 16, DIM, h.position.x, h.size.x)
		return
	var part: float = clampf(shown.get(u.id, u.hp) / u.max_hp, 0, 1)
	var c: Color = ROLES[u.role].darkened(0.38 if u.role == "healer" else 0.22)
	if part < 0.35:
		c = c.lerp(DANGER, 0.55 + 0.35 * sin(clock * 9))
	if u.swallow:
		c = c.lerp(WOUND.darkened(0.5), 0.6)
	if u.magic:
		c = c.lerp(MAGIC.darkened(0.35), 0.75)
	var hidden: bool = sim.dark > 0 and sim.phase == "fight" and part >= 0.35
	if hidden:
		c = DARK.darkened(0.6)
		part = 1.0
	draw_rect(Rect2(h.position, Vector2(h.size.x * part, h.size.y)), c)
	# What the coming hit will take away.
	var deadly := false
	if threat and threat.kind != "magic" and not threat.has("storm") and journal.knows(threat.name) and not hidden:
		var loss: float = threat.damage * sim.level * (1.0 + u.melt) * (1.0 - u.guard_part if u.guard > 0 else 1.0) * (0.55 if sim.cover > 0 else 1.0)
		loss = maxf(0, loss - u.shield) / u.max_hp
		var from := maxf(0, part - loss)
		deadly = part - loss <= 0
		draw_rect(Rect2(h.position + Vector2(h.size.x * from, 0), Vector2(h.size.x * (part - from), h.size.y)), Color(1, 0.2, 0.1, 0.4 + 0.2 * sin(clock * 12)))
	if sim.healer.NAME == "Hourkeeper" and not hidden:
		_take_back(u, h, part)
	if u.shield > 0:
		var w: float = minf(1, u.shield / u.max_hp) * h.size.x
		draw_rect(Rect2(h.position + Vector2(h.size.x - w, 0), Vector2(w, 9)), Color("fff0b0"))
	draw_rect(h, Color(1, 1, 1, 0.45 * flash.get(u.id, 0.0)), false, 3)
	_text(h.position + Vector2(8, 28), u.name, 17)
	for f in sim.foes:
		if f.alive and f.cast and f.cast.kind == "judge" and journal.knows(f.cast.name) and not hidden:
			# Everyone has to be right of this line.
			var x: float = h.position.x + h.size.x * f.cast.need
			draw_line(Vector2(x, h.position.y), Vector2(x, h.end.y), JUDGE, 3)
			if part < f.cast.need:
				draw_rect(h, Color(JUDGE, 0.5 + 0.4 * sin(clock * 10)), false, 3)
	_text(h.position + Vector2(8, 48), "???" if hidden else "%d%%" % ceili(u.hp / u.max_hp * 100), 15, Color(INK, 0.85))
	if u != sim.me:
		# One to three dots: how good they are.
		for k in u.skill + 2:
			draw_circle(h.position + Vector2(56 + k * 8, 43), 2.5, MATCH_COLORS[u.skill])
	if u.guard > 0:
		Icons.draw(self, _guard_icon(), Rect2(h.end - Vector2(26, 26), Vector2(22, 22)))
	if u.magic:
		_badge(h.end - Vector2(46, 18), 16, u)
		draw_rect(Rect2(r.position + Vector2(4, 61), Vector2(r.size.x - 8, 15)), MAGIC.darkened(0.45))
		_middle(r.position.y + 73, "%s, %d a second" % [u.magic.name, u.magic.damage * sim.level], 12, Color.WHITE, r.position.x, r.size.x)
	elif u.greed:
		draw_rect(Rect2(r.position + Vector2(4, 61), Vector2((r.size.x - 8) * u.greed.left / u.greed.total, 15)), GREED.darkened(0.55))
		_middle(r.position.y + 73, "%s, %d s" % [u.greed.name, ceili(u.greed.left)], 12, Color.WHITE, r.position.x, r.size.x)
	elif sim.chain and u in [sim.chain.a, sim.chain.b]:
		var other: Sim.Unit = sim.chain.b if u == sim.chain.a else sim.chain.a
		draw_rect(Rect2(r.position + Vector2(4, 61), Vector2(r.size.x - 8, 15)), (LINK if sim.gap() <= sim.GAP else DANGER).darkened(0.5))
		_middle(r.position.y + 73, "Chained to %s, %d s" % ["you" if other == sim.me else other.name, ceili(sim.chain.left)], 12, Color.WHITE, r.position.x, r.size.x)
	elif u.swallow:
		var w := Rect2(r.position + Vector2(4, 61), Vector2(r.size.x - 8, 15))
		draw_rect(w, WOUND.darkened(0.75))
		draw_rect(Rect2(w.position, Vector2(w.size.x * u.swallow.eats / u.swallow.most, 15)), WOUND.darkened(0.35))
		_middle(r.position.y + 73, "%s, bursts in %d" % [u.swallow.name, ceili(u.swallow.left)], 12, Color.WHITE, r.position.x, r.size.x)
	elif u.bleed:
		draw_rect(Rect2(r.position + Vector2(4, 61), Vector2(r.size.x - 8, 15)), BLOOD.darkened(0.5))
		_middle(r.position.y + 73, "%s, %d a second, %d s" % [u.bleed.name, u.bleed.damage * sim.level, ceili(u.bleed.left)], 12, Color.WHITE, r.position.x, r.size.x)
	elif u.melt > 0:
		draw_rect(Rect2(r.position + Vector2(4, 61), Vector2(r.size.x - 8, 15)), DANGER.darkened(0.55))
		_middle(r.position.y + 73, "Melted: +%d%% damage, %d s" % [roundi(u.melt * 100), ceili(u.melt_t)], 12, Color.WHITE, r.position.x, r.size.x)
	if threat:
		var tag := Rect2(r.position.x - 3, r.position.y - 25, r.size.x + 6, 19)
		var c2: Color = KINDS[threat.kind]
		draw_rect(tag, Color(0.05, 0.04, 0.06, 0.92))
		draw_rect(Rect2(tag.position, Vector2(tag.size.x * threat.left / threat.total, 19)), c2.darkened(0.25))
		_middle(tag.position.y + 15, "%s%s  %.1f" % ["DEADLY  " if deadly else "", threat.name, threat.left], 14, Color.WHITE, tag.position.x, tag.size.x)
	# Running heals over time, darker as they run out.
	var x := h.end.x - 22
	for id in u.hots:
		var q := Rect2(x, h.position.y + 3, 19, 19)
		Icons.draw(self, id, q)
		var gone: float = 1 - u.hots[id].left / u.hots[id].total
		draw_rect(Rect2(q.position, Vector2(19, 19 * gone)), Color(0, 0, 0, 0.65))
		x -= 22
	for k in sim.healer.marks(sim, u):
		var q := Rect2(x, h.position.y + 3, 19, 19)
		Icons.draw(self, k.id, q)
		draw_rect(Rect2(q.position, Vector2(19, 19 * (1 - clampf(k.part, 0, 1)))), Color(0, 0, 0, 0.65))
		x -= 22
	if sim.healer.NAME == "Hourkeeper":
		if sim.learned >= 2 and u.past and (u.past[0] > u.hp + 20) and (u.alive or sim.fight_time - u.died < 5):
			# Turn Back would bring them to this line.
			var x2: float = h.position.x + h.size.x * u.past[0] / u.max_hp
			draw_line(Vector2(x2, h.position.y), Vector2(x2, h.position.y + 31), Icons.COLORS.back, 3)
	_prompt(u, h)
	if u == sim.beacon:
		_text(Vector2(h.position.x, h.position.y + 18), "Beacon", 13, GOLD, h.size.x - 6, HORIZONTAL_ALIGNMENT_RIGHT)
	if sim.healer.NAME != "Discipline Priest":
		return
	# Atonement, and below it how long until the next Shield.
	var a := Rect2(r.position + Vector2(4, 76), Vector2(r.size.x - 8, 5))
	draw_rect(a, Color("24262d"))
	if u.atonement > 0:
		var left: float = u.atonement / u.atonement_max
		draw_rect(Rect2(a.position, Vector2(a.size.x * left, 5)), GOLD if u.atonement > 3 else Color("d9773a"))
	if u.weak > 0:
		draw_rect(Rect2(a.position + Vector2(0, 5), Vector2(a.size.x * u.weak / 6.0, 3)), Color("77808f"))


## Where the spell bar starts.
func sim_left() -> float:
	return (1280 - sim.healer.SPELLS.size() * (BUTTON + 8) + 8) / 2


func _guard_icon() -> String:
	for s in sim.healer.SPELLS:
		if s.has("guards"):
			return s.id
	return "hanged"


## Numbers in {braces} follow the strength of the class.
func _numbers(text: String) -> String:
	var parts := text.split("{")
	for i in range(1, parts.size()):
		var two := parts[i].split("}")
		parts[i] = str(roundi(two[0].to_float() * sim.strength * (1.0 + sim.kit.heal) * (1.3 if sim.relic == "glass" else 1.0) / 5) * 5) + two[1]
	return "".join(parts)


var tipped := {}      ## The spell under the mouse. Its tooltip is drawn last, over everything.


func _spell_bar() -> void:
	var n: int = sim.healer.SPELLS.size()
	var left := sim_left()
	var mana := Rect2(left, 606, n * (BUTTON + 8) - 8, 16)
	var b: Dictionary = sim.healer.bar(sim)
	_bar(mana, b.part, b.color)
	_middle(619, b.text, 13)
	var tip := {}
	var pips: Dictionary = sim.healer.pips(sim)
	if pips:
		for i in pips.most:
			var d := Vector2(left - 128 + i * 25, 664)
			if pips.has("icons"):
				var q := Rect2(left - 154 + i * 36, 646, 30, 30)
				var ripe: bool = i < pips.icons.size() and pips.parts[i] >= 1
				draw_rect(q.grow(3 if ripe else 1), GOLD if ripe else Color("3a3e4a"))
				draw_rect(q, PANEL)
				if i < pips.icons.size():
					Icons.draw(self, pips.icons[i], q)
					# It fills up with gold until it is ripe.
					draw_rect(Rect2(q.position.x, q.end.y + 5, q.size.x * pips.parts[i], 4), GOLD)
				continue
			draw_colored_polygon(Icons._at(d, 0.62, [0, -17, 14, 0, 0, 17, -14, 0]), pips.colors[i] if i < pips.get("colors", []).size() else Color("2b2618"))
		_text(Vector2(left - 154, 704) if pips.has("icons") else Vector2(left - 142, 696), pips.name, 13, DIM)
	if sim.healer.NAME == "Hourkeeper":
		_hourglass()
		if sim.learned >= sim.spell("repeat").since:
			_tape()
	var cures := {}       ## Friend -> the spell that helps against the purple effect now.
	for p in sim.party:
		if p.alive and p.magic and journal.knows(p.magic.name):
			var c: Dictionary = sim.healer.cure(sim, p)
			cures[p.id] = c.id if c.left <= 0 else ""
	for i in n:
		var s: Dictionary = sim.healer.SPELLS[i]
		var r := Rect2(left + i * (BUTTON + 8), BAR_Y, BUTTON, BUTTON)
		var armed: bool = sim.casting and sim.casting.spell.id == s.id or sim.queued and sim.queued.id == s.id
		draw_rect(r.grow(2), GOLD if armed else Color("3a3e4a"))
		var face: Array = sim.healer.face(sim, s)
		Icons.draw(self, face[0], r)
		var since: int = s.get("since", 0)
		if since > sim.learned:
			draw_rect(r, Color(0.05, 0.05, 0.07, 0.86))
			_middle(r.position.y + 24, "Fight", 12, DIM, r.position.x, BUTTON)
			_middle(r.position.y + 41, str(since + 1), 16, DIM, r.position.x, BUTTON)
			if r.has_point(mouse):
				tip = s
			continue
		if sim.dungeon == 0 and not sim.kit.all and since == sim.pull and since > 0 and sim.phase == "ready":
			_middle(r.position.y - 4, "New", 14, COACH, r.position.x, BUTTON)
		if s.has("cleans") or s.has("cures"):
			_middle(r.end.y + 15, "Magic", 12, MAGIC.lightened(0.35), r.position.x - 6, BUTTON + 12)
		if sim.phase == "fight" and sim.party.any(func(p): return p.alive and p.magic and sim.clear(p) and cures.get(p.id, "") == s.id):
			draw_rect(r.grow(5 + 2 * sin(clock * 10)), MAGIC, false, 5)
		if advice.get("id", "") == s.id:
			draw_rect(r.grow(4 + sin(clock * 8)), COACH, false, 3)
		var wait: float = sim.cds[s.id] if sim.charges[s.id] < 1 else 0.0
		if s.has("bottle"):
			if sim.healer.ripe(sim, s.id):
				draw_rect(r.grow(2), GOLD, false, 3)
			elif not sim.healer.has(sim, s.id):
				# No such bottle: the key shows how to mix it.
				draw_rect(r, Color(0.05, 0.05, 0.07, 0.72))
				_middle(r.position.y + 39, "+".join(sim.healer.recipe(s.id).map(func(h): return keys.of(sim.spell(h).key, true))), 18, INK, r.position.x, BUTTON)
		elif sim.phase == "fight" and wait <= 0 and sim.me.alive:
			# A key that would do nothing now is dark.
			var on = sim.foe if s.on == "foe" else sim.me if s.on == "self" else hover if hover else sim.selected
			if on and on.alive and sim.healer.blocked(sim, s.id, on) != "":
				draw_rect(r, Color(0.05, 0.05, 0.07, 0.62))
		if sim.mana < s.mana or s.has("herb") and sim.own.pouch < 1 or s.has("blood") and not sim.free_blood and sim.me.hp <= s.blood:
			draw_rect(r, Color(0.1, 0.15, 0.5, 0.6))
		if wait > 0:
			draw_rect(r, Color(0, 0, 0, 0.68))
			_middle(r.position.y + 35, str(ceili(wait)), 22, INK, r.position.x, BUTTON)
		elif sim.gcd > 0 and not s.get("off_gcd", false):
			draw_rect(Rect2(r.position, Vector2(BUTTON, BUTTON * sim.gcd / sim.healer.pause())), Color(0, 0, 0, 0.5))
		var badge: String = sim.healer.badge(sim, s.id)
		if badge and wait <= 0:
			_middle(r.end.y - 4, badge, 14, INK, r.position.x, BUTTON)
		if s.has("charges"):
			_text(r.position + Vector2(4, 50), str(sim.charges[s.id]), 15)
		_text(r.position + Vector2(0, 15), keys.of(s.key, true), 14, INK, BUTTON - 4, HORIZONTAL_ALIGNMENT_RIGHT)
		if r.has_point(mouse):
			tip = s
		if sim.phase == "fight" and not paused:
			clicks.append([r, _cast.bind(s.id)])
	tipped = tip


## The words of a tooltip: [title, text]
func _tip_words(s: Dictionary) -> Array:
	var face: Array = sim.healer.face(sim, s)
	var kind: String = Icons.kind(face[0])
	var what: String = Icons.KIND_NAMES[kind].to_lower() + (" everyone" if face[0] in Icons.PARTY and kind in ["heal", "protect"] else "")
	var price: String = "%d Holy Power" % s.power if s.has("power") else "%d of your health" % s.blood if s.has("blood") else "one ingredient" if s.has("herb") else "free" if s.mana == 0 else "%d mana" % s.mana
	return ["%s   %s, %s%s" % [face[1], what, price, "   every %d s" % s.cd if s.cd else ""], keys.text(_numbers(face[2]))]


## As big as its words need, above the party frames so that they stay visible, and always inside the window.
func _tip_box(s: Dictionary) -> Rect2:
	var words := _tip_words(s)
	var wide := maxf(480, font.get_string_size(words[0], HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x)
	var high: float = font.get_multiline_string_size(words[1], HORIZONTAL_ALIGNMENT_LEFT, wide, 16).y
	var size := Vector2(wide + 32, high + 50)
	var x: float = sim_left() + sim.healer.SPELLS.find(s) * (BUTTON + 8) + BUTTON / 2.0 - size.x / 2
	return Rect2(Vector2(clampf(x, 12, 1268 - size.x), FRAMES_Y - 32 - size.y), size)


## The damage that can still be rewound, bright, right after the health that is left.
## Every hit is its own piece. The oldest is last, and it drains away and blinks before it is lost.
func _take_back(u: Sim.Unit, h: Rect2, part: float) -> void:
	var x: float = h.position.x + h.size.x * part
	var sum := 0.0
	for i in range(u.took.size() - 1, -1, -1):
		var left: float = sim.healer.WINDOW - (sim.fight_time - u.took[i][0])
		var w: float = minf(u.took[i][1] * 0.85 / u.max_hp * h.size.x, h.end.x - x)
		if left <= 0 or w <= 0:
			break
		sum += u.took[i][1] * 0.85
		var c := Color("ffe3a0")
		if left < 1.2 and fmod(clock, 0.24) < 0.12:
			c = Color("c9883c")
		draw_rect(Rect2(x, h.position.y, w, h.size.y), Color(c, 0.34))
		# The time that is left: the piece empties from the top.
		var high: float = h.size.y * left / sim.healer.WINDOW
		draw_rect(Rect2(x, h.end.y - high, w, high), Color(c, 0.85))
		draw_rect(Rect2(x + w - 1, h.position.y, 1, h.size.y), Color(0, 0, 0, 0.5))
		x += w
	if sum >= u.max_hp * sim.healer.DEEP:
		draw_rect(h, GOLD, false, 3)


## The key this friend needs, big on their frame. The coach's own choice pulses, other needs are quiet.
func _prompt(u: Sim.Unit, h: Rect2) -> void:
	# Purple magic has its own key on the frame already.
	if not coach or sim.phase != "fight" or u.magic:
		return
	var first: bool = advice.get("target") == u and advice.get("id", "") != "" and sim.spell(advice.id).on in ["friend", "both"]
	var id: String = advice.id if first else sim.healer.prompt(sim, u)
	if id == "" or sim.spell(id).get("since", 0) > sim.learned or sim.charges[id] < 1:
		return
	var size := 34.0 + 3.0 * sin(clock * 9) if first else 24.0
	var at := h.position + Vector2(h.size.x - (50 if u.guard > 0 else 24), 37)
	_keycap(at, size, sim.spell(id), COACH if first else Color("8a8f9c"))


## The picture of a spell with its key on it.
func _keycap(at: Vector2, size: float, s: Dictionary, edge: Color) -> void:
	var r := Rect2(at - Vector2(size, size) / 2, Vector2(size, size))
	draw_rect(r.grow(3), edge)
	draw_rect(r, Color("14161c"))
	_middle(at.y + size * 0.3, keys.of(s.key, true), int(size * 0.8), Color.WHITE, r.position.x, size)


## Your last 6 s as a tape: what Past Self would cast again, and while it does, how far it is.
func _tape() -> void:
	var r := Rect2(sim_left() + sim.healer.SPELLS.size() * (BUTTON + 8) + 14, 640, 0, 46)
	r.size.x = 1264 - r.position.x
	var g: Dictionary = sim.own.ghost
	var long: float = sim.healer.LOOP
	draw_rect(r.grow(2), Color("bfe8ff") if g else Color("3a3e4a"))
	draw_rect(r, PANEL)
	var list: Array = g.todo.map(func(l): return [l.id, (l.at - g.age) / long]) if g else sim.own.log.map(func(l): return [l.id, 1.0 - (sim.fight_time - l.at) / long])
	for i in range(1, 6):
		draw_line(r.position + Vector2(r.size.x * i / 6, 38), r.position + Vector2(r.size.x * i / 6, 46), Color("3a3e4a"), 1)
	for l in list:
		if l[1] >= 0 and l[1] <= 1:
			var q := Rect2(r.position + Vector2((r.size.x - 30) * l[1], 5), Vector2(30, 30))
			Icons.draw(self, l[0], q)
	var s: Dictionary = sim.spell("repeat")
	var sum: float = sim.healer.again(sim)
	if g:
		draw_line(r.position, r.position + Vector2(0, 46), Color("bfe8ff"), 4)
		_text(Vector2(r.position.x, 704), "Past you casts this now", 13, Color("bfe8ff"))
	elif sim.cds.repeat > 0 and sim.charges.repeat < 1:
		_text(Vector2(r.position.x, 704), "Your last 6 s", 13, DIM)
	elif sum > 100:
		_text(Vector2(r.position.x, 704), "%s does this again: %d" % [_key(s), roundi(sum / 10) * 10], 14, COACH if sum > 450 else INK)
	else:
		_text(Vector2(r.position.x, 704), "Your last 6 s: nothing yet", 13, DIM)


## The sand you took back. Payback pours it out.
func _hourglass() -> void:
	var part: float = sim.own.sand / sim.healer.SAND
	var m := Vector2(sim_left() - 72, 662)
	var c: Color = Icons.COLORS.payback
	draw_colored_polygon(Icons._at(m, 1.0, [-22, 30, 22, 30, 3, 0, -3, 0]), Color("23252d"))
	draw_colored_polygon(Icons._at(m, 1.0, [-22, -30, 22, -30, 3, 0, -3, 0]), Color("23252d"))
	if part > 0.02:
		var high := 30 * part
		var w := lerpf(22, 3, part)
		draw_colored_polygon(Icons._at(m, 1.0, [-22, 30, 22, 30, w, 30 - high, -w, 30 - high]), c)
	for y in [-32, 32]:
		draw_line(m + Vector2(-26, y), m + Vector2(26, y), GOLD if part >= 0.4 else Color("6a6350"), 4)
	var ready: bool = sim.own.sand >= 150 and sim.spell("payback").since <= sim.learned
	_middle(712, "%d sand" % sim.own.sand if not ready else "%s: %d damage" % [_key(sim.spell("payback")), sim.own.sand * 1.25], 13, COACH if part >= 0.4 and ready else DIM, m.x - 80, 160)


## Time stands still: everything is dark but the friend and the key it is about.
func _lesson() -> void:
	var holes := []
	var target = lesson.target
	var s: Dictionary = sim.spell(lesson.id) if lesson.id else {}
	if s:
		var n: int = sim.healer.SPELLS.find(s)
		holes.append(Rect2(sim_left() + n * (BUTTON + 8), BAR_Y, BUTTON, BUTTON).grow(7))
	if target is Sim.Unit and target.friend and (not s or s.on != "self"):
		holes.append(_frame(sim.party.find(target)).grow(7))
	if lesson.name == "past":
		holes.append(Rect2(sim_left() + sim.healer.SPELLS.size() * (BUTTON + 8) + 6, 632, 1268 - sim_left() - sim.healer.SPELLS.size() * (BUTTON + 8), 80))
	if lesson.name == "payback":
		holes.append(Rect2(sim_left() - 156, 622, 148, 96))
	if lesson.name in ["ripe", "second"]:
		holes.append(Rect2(sim_left() - 160, 632, 150, 74) if lesson.name == "ripe" else Rect2(sim_left() - 7, BAR_Y - 7, 3 * (BUTTON + 8) + 6, BUTTON + 14))
	_dark(holes)
	for r in holes:
		draw_rect(r, COACH.lerp(Color.WHITE, 0.3 + 0.3 * sin(clock * 6)), false, 3)
	var text: String = lesson.text
	if "%s" in text:
		text = text % ("You" if target == sim.me else target.name)
	text = text.replace("You was", "You were").replace("You is", "You are").replace("You's", "your")
	var box := Rect2(330, 300, 620, 130)
	draw_rect(box.grow(2), COACH)
	draw_rect(box, PANEL)
	draw_multiline_string(font, box.position + Vector2(20, 34), text, HORIZONTAL_ALIGNMENT_LEFT, 580, 19, -1, INK)
	if s:
		_keycap(box.position + Vector2(40, 101), 32, s, COACH)
		_text(box.position + Vector2(70, 108), "Press %s:  %s" % [_key(s), s.name], 20, COACH)
	_text(box.position + Vector2(0, 118), "Space: %s" % ("skip" if s else "go on"), 14, DIM if s else COACH, 604, HORIZONTAL_ALIGNMENT_RIGHT)


## Darkens the window around some holes.
func _dark(holes: Array) -> void:
	var c := Color(0, 0, 0, 0.66)
	var ys := [0.0, 720.0]
	for r in holes:
		ys.append_array([r.position.y, r.end.y])
	ys.sort()
	for i in ys.size() - 1:
		if ys[i + 1] - ys[i] < 0.5:
			continue
		var y: float = (ys[i] + ys[i + 1]) / 2
		var x := 0.0
		var row: Array = holes.filter(func(r): return r.position.y < y and r.end.y > y)
		row.sort_custom(func(a, b): return a.position.x < b.position.x)
		for r in row:
			if r.position.x > x:
				draw_rect(Rect2(x, ys[i], r.position.x - x, ys[i + 1] - ys[i]), c)
			x = maxf(x, r.end.x)
		if x < 1280:
			draw_rect(Rect2(x, ys[i], 1280 - x, ys[i + 1] - ys[i]), c)


func _tooltip(s: Dictionary) -> void:
	var words := _tip_words(s)
	var box := _tip_box(s)
	draw_rect(box.grow(2), GOLD)
	draw_rect(box, PANEL)
	_text(box.position + Vector2(16, 27), words[0], 18, GOLD)
	draw_multiline_string(font, box.position + Vector2(16, 38 + font.get_ascent(16)), words[1], HORIZONTAL_ALIGNMENT_LEFT, box.size.x - 32, 16, -1, INK)


## Tips about new spells may not give away what the boss does.
func _secret(tip: String) -> String:
	if not journal.knows("Toll"):
		tip = tip.replace("a Toll", "Toll").replace("Toll", "a hit on everyone")
	if not journal.knows("Smash"):
		tip = tip.replace("a Smash", "a heavy hit")
	if not journal.knows("Rot"):
		tip = tip.replace("a Rot", "harmful magic")
	return tip


func _between() -> void:
	# The party and the spell bar stay visible, so you can look spells up.
	draw_rect(Rect2(0, 0, 1280, 500), Color(0.03, 0.03, 0.05, 0.87))
	var fight: Dictionary = sim.fight()
	match sim.phase:
		"ready":
			_middle(130, "%s" % fight.name, 38, GOLD)
			_middle(160, "%s, fight %d of %d" % [Sim.DUNGEONS[sim.dungeon].name, sim.pull + 1, sim.many()] + ("" if sim.rung == 1 else ", " + Loot.rung_name(sim.rung)) + ("" if sim.twists.is_empty() else ": " + ", ".join(sim.twists.map(func(t): return Loot.TWISTS[t].text))), 16, DIM)
			_gear_button(Rect2(1060, 24, 190, 40))
			var m: int = Matches.of(sim.class_id, sim.where()[0], sim.where()[1])
			_match_mark(Vector2(44, 44), m)
			_text(Vector2(60, 50), sim.healer.NAME + ": " + ["even", "this fight suits you", "this fight is a challenge"][m], 17, MATCH_COLORS[m])
			for i in 4:
				var u: Sim.Unit = sim.party[[0, 2, 3, 4][i]]
				_text(Vector2(36, 78 + i * 20), u.name, 15, ROLES[u.role].lightened(0.2))
				_text(Vector2(104, 78 + i * 20), Sim.SKILLS[u.skill], 15, MATCH_COLORS[u.skill])
				_text(Vector2(174, 78 + i * 20), Sim.GEARS[u.gear], 15, MATCH_COLORS[u.gear])
			var q: int = sim.quality()
			_text(Vector2(36, 162), "A rough group: %d%% more dust and experience" % roundi(sim.extra() * 100) if q < 0 else "A strong group today" if q > 0 else "An average group", 14, DIM)
			var all: Array = Journal.of(sim.where()[0], sim.where()[1])
			var left: int = journal.missing(sim.where()[0], sim.where()[1])
			var brief: String = fight.brief
			var tips: Array = fight.get("plan", sim.healer.TIPS[sim.where()[1]])
			var wipe := "A wipe costs nothing, and teaches you for the next try." if sim.rounds.is_empty() else "A wipe costs you the pot."
			if left > 0:
				# What you have not met yet stays a surprise.
				brief = "Your first time here. Nobody knows what waits. " + wipe
				if left < all.size():
					brief = "You know %d of %d dangers here. " % [all.size() - left, all.size()] + wipe
				if sim.dungeon > 0:
					tips = all.filter(func(x): return journal.knows(x)).slice(0, 4).map(func(x): return x + ":  " + Sim.Dungeons.LESSONS[x][1])
				else:
					tips = tips.map(_secret)
			draw_multiline_string_outline(font, Vector2(190, 196), keys.text(brief), HORIZONTAL_ALIGNMENT_CENTER, 900, 17, -1, 4, Color.BLACK)
			draw_multiline_string(font, Vector2(190, 196), keys.text(brief), HORIZONTAL_ALIGNMENT_CENTER, 900, 17)
			for i in tips.size():
				_middle(252 + i * 24, keys.text(tips[i]), 16, Color("ffdca0"))
			if all.any(func(x): return Sim.Dungeons.LESSONS[x][0] == "magic" and journal.knows(x)):
				_middle(252 + tips.size() * 24 + 4, keys.text("Purple magic:  " + sim.healer.CURE), 16, MAGIC.lightened(0.4))
			_button(Rect2(1060, 72, 190, 40), "Journal  (J)", func(): journal.show(journal.here()))
			_button(Rect2(520, 360, 240, 50), "Pull  (Space)", _next, true)
			if sim.pull == 0 and sim.dungeon == 0:
				var x := 208.0
				for k in Icons.KIND_NAMES:
					draw_rect(Rect2(x, 474, 14, 14), Icons.KIND_COLORS[k])
					_text(Vector2(x + 21, 486), Icons.KIND_NAMES[k], 15)
					x += font.get_string_size(Icons.KIND_NAMES[k], 0, -1, 15).x + 50
				Icons.people(self, Vector2(x, 475), 1.1)
				_text(Vector2(x + 30, 486), "Whole party", 15)
			if sim.pull > 0 or sim.dungeon > 0:
				var x := 232.0 if sim.dungeon != 1 else 142.0
				for l in ([[WOUND, "Green: heal it shut"]] if sim.dungeon == 1 else []) + [[MAGIC, "Purple: harmful magic"], [DANGER, "Red: heavy hit on one"], [EVERYONE, "Orange: hits everyone"], [STONES, "Circle: walk out"]]:
					draw_rect(Rect2(x, 474, 14, 14), l[0])
					_text(Vector2(x + 21, 486), l[1], 15)
					x += 225 if sim.dungeon != 1 else 205
			_middle(432, "Point at a friend and press a key. Without pointing, the spell goes to the friend you clicked.", 15, DIM)
			_middle(454, keys.text("W A S D walk    Tab or click changes enemy    Alt casts on yourself    Esc pauses    H switches the coach ") + ("off" if coach else "on"), 15, DIM)
		"won":
			if sim.rounds:
				_pot()
				return
			if sim.finished():
				_summary()
				return
			_middle(66, "Cleared", 42, GOLD)
			var dead: int = sim.party.filter(func(p): return not p.alive).size()
			_middle(100, "Everyone made it: more luck with loot." if dead == 0 else "%d died, and you bring them back for the next fight." % dead, 17)
			treasure.reveal(0, 1280, 134)
			_gear_button(Rect2(1060, 24, 190, 40))
			_button(Rect2(520, 414, 240, 50), "Next fight  (Space)", _next, true)
		"lost":
			_middle(120, sim.why, 42, DANGER)
			var list: Array = sim.deaths.filter(func(d): return d.pull == sim.pull).slice(-sim.party.filter(func(p): return not p.alive).size())
			if list:
				var d: Dictionary = list[0]
				_middle(160, "It started with %s, killed by %s after %d s" % [d.unit, d.from, d.time], 18)
				for i in d.hits.size():
					var h: Dictionary = d.hits[i]
					var x := 400.0
					var y: float = 198.0 + i * 24
					_text(Vector2(x, y), "%.1f s before" % (d.time - h.time), 15, DIM)
					_text(Vector2(x + 110, y), h.from, 15)
					_text(Vector2(x + 250, y), "-%d" % h.amount, 15, DANGER)
					_text(Vector2(x + 310, y), "%d absorbed" % h.soaked if h.soaked >= 1 else "", 15, GOLD)
					_text(Vector2(x + 420, y), "%d left" % h.left, 15, DIM)
				_middle(346, keys.text(d.hint), 17, Color("ffdca0"))
			if sim.rounds:
				_middle(374, "The pot is gone. What you learned and your experience stay." if sim.pull else "Your bet is gone. What you learned and your experience stay.", 17, GOLD)
				_button(Rect2(490, 396, 300, 50), "Back to the menu  (Space)", _home, true)
				return
			var stuck: bool = sim.stats.wipes >= 2 and sim.rung > 0
			_button(Rect2(385 if stuck else 520, 376, 240, 50), "Try again  (Space)", _next, true)
			if stuck:
				_button(Rect2(655, 376, 240, 50), "Go on as " + Loot.rung_name(sim.rung - 1), func():
					sim.climb(sim.rung - 1)
					_clear())
			_gear_button(Rect2(1060, 24, 190, 40))


## Between the rounds of The Wager: take it, or risk it.
func _pot() -> void:
	var now := Loot.pot(sim.rung, sim.pull + 1)
	if cashed:
		_middle(56, "You won the whole wager!" if sim.finished() else "The pot is yours", 38, GOLD)
		_middle(90, "+%d seals. You have %d now." % [now.seals, loot.seals], 18)
		treasure.reveal(0, 1280, 116)
		_gear_button(Rect2(1060, 24, 190, 40))
		_button(Rect2(490, 414, 300, 50), "Back to the menu  (Space)", _home, true)
		return
	var next := Loot.pot(sim.rung, sim.pull + 2)
	_middle(64, "Round %d won" % (sim.pull + 1), 40, GOLD)
	_middle(96, "Take the pot, or play one more round for a bigger one. A wipe costs you all of it.", 17, DIM)
	var at: Array = sim.rounds[sim.pull + 1]
	for side in 2:
		var p: Dictionary = [now, next][side]
		var r := Rect2(300 + side * 350, 126, 330, 214)
		draw_rect(r.grow(2), COACH if side == 0 else GOLD)
		draw_rect(r, PANEL)
		_middle(154, "In the pot now" if side == 0 else "After the next round", 16, DIM, r.position.x, r.size.x)
		_middle(204, "%d seals" % p.seals, 34, GOLD, r.position.x, r.size.x)
		_middle(236, "%d epic item%s" % [p["items"], "" if p["items"] == 1 else "s"] if p["items"] else "No items yet", 17, Loot.RARITY_COLORS[2] if p["items"] else DIM, r.position.x, r.size.x)
		_middle(262, "and a relic" if p.relic else "", 17, Loot.RELIC_COLOR, r.position.x, r.size.x)
		if side == 1:
			var m: int = Matches.of(sim.class_id, at[0], at[1])
			_middle(296, "Next: " + Sim.DUNGEONS[at[0]].fights[at[1]].name, 17, INK, r.position.x, r.size.x)
			var twist: String = sim.extras[sim.pull + 1]
			_middle(320, ["Even", "Suits you", "A challenge"][m] + (", and " + Loot.TWISTS[twist].text if twist else ""), 13, MATCH_COLORS[m], r.position.x, r.size.x)
	_button(Rect2(300, 360, 330, 54), "Take the pot", _cash, false)
	_button(Rect2(650, 360, 330, 54), "Risk it  (Space)", _next, true)
	_middle(446, "Leaving also takes the pot.", 14, DIM)


func _summary() -> void:
	var s: Dictionary = sim.stats
	var made: float = s.healing + s.absorbed
	_middle(56, "Dungeon cleared", 38, GOLD)
	var rank := "Flawless: nobody died" if s.deaths == 0 else ("Solid: deaths along the way: %d" % s.deaths if s.wipes == 0 else "Persistent: it took %d tries" % (s.wipes + 1))
	if treasure.got.get("bounty", false):
		rank += ".  Bounty done: an epic item and four times the dust!"
	_middle(88, rank, 18)
	_gear_button(Rect2(1060, 24, 190, 40))
	treasure.reveal(500, 750, 116)
	var rows := [
		["Healing done", "%d" % s.healing], ["Damage absorbed", "%d" % s.absorbed],
		["Healing wasted on full health", "%d%%" % (100 * s.over / maxf(1, s.healing + s.over))],
		["Healing and absorbs per second", "%d" % (made / maxf(1, s.time))],
		["Damage you dealt", "%d" % s.damage], ["Magic effects purified", "%d" % s.purified],
	]
	var from: Array = s.by.keys()
	from.sort_custom(func(a, b): return s.by[a] > s.by[b])
	for f in from.slice(0, 2):
		rows.insert(rows.size() - 2, ["Healing from " + f, "%d%%" % (100 * s.by[f] / maxf(1, s.healing))])
	if s.absorbed < 1:
		rows.remove_at(1)
	for i in rows.size():
		_text(Vector2(60, 140 + i * 25), rows[i][0], 16, DIM)
		_text(Vector2(340, 140 + i * 25), rows[i][1], 16, INK, 110, HORIZONTAL_ALIGNMENT_RIGHT)
	var best: int = loot.fitting()
	if best > sim.rung and treasure.done():
		_middle(452, "Your gear is ready for %s." % Loot.rung_name(best), 16, COACH)
	elif sim.rung == loot.highest() - 1 and sim.rung > 1 and treasure.done():
		_middle(452, "%s is open." % Loot.rung_name(loot.highest()), 16, COACH)
	if sim.dungeon < 2:
		_button(Rect2(385, 396, 240, 50), "Back to the menu", _home)
		_button(Rect2(655, 396, 240, 50), "Next dungeon", func():
			dungeon = sim.dungeon + 1
			_fit()
			_play(Loot.rung_name(rung)), true)
	else:
		_button(Rect2(520, 396, 240, 50), "Back to the menu", _home, true)


func _menu() -> void:
	for i in 40:
		draw_circle(Vector2(980, 160), 420 - i * 10, Color(1, 0.72, 0.3, 0.005))
	_text(Vector2(90, 72), "Keep them alive", 46)
	_text(Vector2(92, 104), "Dungeons for one healer and four friends who stand in the wrong place.", 17, DIM)
	_text(Vector2(868, 104), "%d seals      %d dust" % [loot.seals, loot.dust], 17, GOLD, 322, HORIZONTAL_ALIGNMENT_RIGHT)
	_button(Rect2(868, 36, 166, 40), "Journal  (J)", func(): journal.show(mini(dungeon, 3) * 3))
	_button(Rect2(1044, 36, 146, 40), "Keys  (K)", func(): keys_open = true)
	var n := 0
	var about := class_id
	for id in Sim.HEALERS:
		var h: GDScript = Sim.HEALERS[id]
		var r := Rect2(92 + (n % 5) * 221, 126 + (n / 5) * 84, 210, 70)
		var on: bool = id == class_id
		if r.has_point(mouse):
			about = id
		draw_rect(r.grow(3), GOLD if on else Color("2b2e38"))
		draw_rect(r, PANEL.lightened(0.05 if on or r.has_point(mouse) else 0.0))
		_text(r.position + Vector2(10, 26), h.NAME, 17, GOLD if on else INK if n < 7 else COACH)
		_text(r.position + Vector2(176, 26), str(loot.level_of(id)), 14, DIM, 26, HORIZONTAL_ALIGNMENT_RIGHT)
		if loot.xp.get(id, 0) > 0:
			treasure.xp_bar(Rect2(r.position + Vector2(0, 67), Vector2(210, 3)), id)
		for i in h.SPELLS.size():
			var icon: String = h.DECK[[0, 3, 5][i]] if h.SPELLS[i].id.begins_with("card") else h.SPELLS[i].id
			Icons.draw(self, icon, Rect2(r.position + Vector2(10 + i * 19.3, 42), Vector2(18, 18)))
		clicks.append([r, func(): class_id = id])
		n += 1
	_text(Vector2(92, 388), Sim.HEALERS[about].ABOUT, 17, Color("ffdca0"))
	var over := -1
	for i in Sim.DUNGEONS.size():
		if Rect2(92 + i * 221, 428, 210, 92).has_point(mouse):
			over = i
	if over < 0:
		_text(Vector2(92, 411), "Good at:  " + Sim.HEALERS[about].GOOD, 15, MATCH_COLORS[1])
		_text(Vector2(641, 411), "Harder:  " + Sim.HEALERS[about].BAD, 15, MATCH_COLORS[-1])
	elif Sim.DUNGEONS[over].fights.is_empty():
		_text(Vector2(92, 411), "Five random bosses, each a bit harder. After every round you take the pot or risk it. One wipe and it is gone.", 15, GOLD)
	else:
		for i in 3:
			var m: int = Matches.of(about, over, i)
			_text(Vector2(92 + i * 373, 411), "%s: %s" % [Sim.DUNGEONS[over].fights[i].name, Matches.WORDS[m]], 15, MATCH_COLORS[m])
	for i in Sim.DUNGEONS.size():
		var d: Dictionary = Sim.DUNGEONS[i]
		var r := Rect2(92 + i * 221, 428, 210, 92)
		var on := i == dungeon
		var wager: bool = d.get("wager", false)
		var shut: bool = d.get("epic", false) and not loot.open.has(str(i))
		draw_rect(r.grow(3), GOLD if on else Loot.RARITY_COLORS[2].darkened(0.4) if d.get("epic", false) else Color("2b2e38"))
		draw_rect(r, d.floor[0].darkened(0.3).lightened(0.06 if on or r.has_point(mouse) else 0.0))
		draw_circle(r.position + Vector2(198, 13), 4.5 + sin(clock * 7 + i), d.fire.darkened(0.6 if shut else 0.0))
		_text(r.position + Vector2(12, 25), d.name, 17, GOLD if on else INK)
		draw_multiline_string(font, r.position + Vector2(12, 45), d.about, HORIZONTAL_ALIGNMENT_LEFT, 192, 13, 2, DIM)
		var far := -1
		for l in loot.cleared.get(str(i), {}):
			far = maxi(far, int(l))
		var say := "Cleared: " + Loot.rung_name(far) if far >= 0 else "Not cleared yet"
		if wager:
			say = "%d seals for every try" % Loot.STAKE
		elif d.get("epic", false):
			say = "Opens for %d seals" % Loot.OPEN if shut else "Open until you win"
		_text(r.position + Vector2(12, 82), say, 13, GOLD if wager or shut else COACH if far >= 0 or d.has("epic") else Color(DIM, 0.6))
		if not wager:
			for k in 3:
				_match_mark(r.position + Vector2(160 + k * 18, 77), Matches.of(about, i, k))
		clicks.append([r, func(): dungeon = i])
	_ladder()
	if notice_t > 0:
		_text(Vector2(480, 64), notice, 17, DANGER, 376, HORIZONTAL_ALIGNMENT_RIGHT)


## Green arrow up: this fight suits the class. Orange arrow down: a challenge. A line: neither.
func _match_mark(p: Vector2, m: int) -> void:
	if m == 0:
		draw_rect(Rect2(p - Vector2(5, 1.5), Vector2(10, 3)), MATCH_COLORS[0])
	else:
		draw_colored_polygon(PackedVector2Array([p + Vector2(0, -6 * m), p + Vector2(7, 5 * m), p + Vector2(-7, 5 * m)]), MATCH_COLORS[m])


func _gear_button(r: Rect2) -> void:
	_button(r, "Gear  (G)", func(): gear_open = true)


func _play_text() -> String:
	var d: Dictionary = Sim.DUNGEONS[dungeon]
	if d.get("wager", false):
		return "Bet %d seals  (Space)" % Loot.STAKE
	if d.get("epic", false) and not loot.open.has(str(dungeon)):
		return "Open for %d seals  (Space)" % Loot.OPEN
	return "Play  (Space)"


## How hard, and what it gives.
func _ladder() -> void:
	var score := loot.score()
	var asks := Loot.asks(rung)
	_button(Rect2(92, 546, 46, 58), "<", _step.bind(-1))
	_button(Rect2(480, 546, 46, 58), ">", _step.bind(1))
	draw_rect(Rect2(142, 546, 334, 58), PANEL)
	_middle(572, Loot.rung_name(rung), 24, GOLD, 142, 334)
	var c := COACH if score >= asks else Color("ffb35c") if score >= asks * 0.75 else DANGER
	_middle(594, "No gear needed" if asks == 0 else "Gear score %d or more, you have %d" % [asks, score], 14, c, 142, 334)
	_button(Rect2(556, 546, 400, 58), _play_text(), _go, true)
	_button(Rect2(976, 546, 214, 58), "Gear  %d" % score, func(): gear_open = true)
	var tell: String = ["Half the damage. Start here.", "The bosses ask for a plan.", "For people who miss raiding."][rung] if rung < 3 else "Hits %d%% harder than Normal." % roundi(Loot.damage(rung) * pow(0.92, Loot.twists(rung, dungeon).size()) * 100 - 100)
	var twists := Loot.twists(rung, dungeon)
	if twists:
		tell += " Here, " + ", and ".join(twists.map(func(t): return Loot.TWISTS[t].text)) + "."
	_text(Vector2(92, 632), tell, 16)
	_text(Vector2(92, 656), "Drops level %d gear. Relic chance per boss: %d%%.  %d seals for a boss." % [rung + 1, roundi(loot.relic_chance(rung) * 100), Loot.earns(rung, true)] + ("  Your gear fits %s." % Loot.rung_name(fitted) if rung != fitted else "  This fits your gear."), 15, DIM)
	var open: bool = class_id == loot.bounty.who and dungeon == loot.bounty.dungeon
	var line := "Bounty: clear %s as %s for a sure epic item and four times the dust." % [Sim.DUNGEONS[loot.bounty.dungeon].name, Sim.HEALERS[loot.bounty.who].NAME]
	var b := Rect2(92, 670, 1098, 32)
	draw_rect(b, Color(Loot.RARITY_COLORS[2], 0.28 if open or b.has_point(mouse) else 0.14))
	_text(Vector2(106, 692), line, 16, Color("e3c8ff"))
	_text(Vector2(1000, 692), "Chosen" if open else "Click to choose", 14, COACH if open else DIM, 176, HORIZONTAL_ALIGNMENT_RIGHT)
	clicks.append([b, func():
		class_id = loot.bounty.who
		dungeon = loot.bounty.dungeon])


# --- Pictures for checking ---

func _film() -> void:
	DirAccess.make_dir_recursive_absolute(shots)
	await _shot("menu", 0.3)
	if "--play" in OS.get_cmdline_user_args():
		# The classes that work in their own way, in the middle of a fight.
		for id in ["hourkeeper", "alchemist", "threadweaver", "holy"]:
			class_id = id
			bot = Bot.new()
			_play("Normal")
			sim.pull = 2
			sim._prepare()
			if id == "hourkeeper":
				sim.pull = 0
				sim._prepare()
				await _shot(id + "_first", 0.3)
				sim.pull = 2
				sim._prepare()
			await _shot(id + "_start", 0.3)
			mouse = Vector2(sim_left() + 2 * (BUTTON + 8) + 20, BAR_Y + 20)
			await _shot(id + "_start_tip", 0.1)
			mouse = Vector2.ZERO
			sim.start()
			await _shot(id + "_fight", 14.0)
			if id == "hourkeeper":
				bot.style = "none"
				for p in sim.party:
					p.hp = p.max_hp * 0.5
				sim.party[0].took = [[sim.fight_time, 600.0]]
				sim.press("hrewind", sim.party[0])
				sim.cds.repeat = 0.0
				sim.charges.repeat = 1
				sim.press("repeat")
				sim.own.ghost.todo[-1].at = 3.0
				sim.me.pos += Vector2(0, 120)
				await _shot(id + "_ghost", 0.15)
				sim.press("mend", sim.party[1])
				sim.cds.repeat = 0.0
				sim.charges.repeat = 1
				sim.healer._note(sim, "hrewind", [[sim.party[0], 600.0]])
				mouse = Vector2(sim_left() + 3 * (BUTTON + 8) + 20, BAR_Y + 20)
				await _shot(id + "_tip", 0.1)
				mouse = Vector2(sim_left() + 20, BAR_Y + 20)
				await _shot(id + "_tip2", 0.1)
			if id == "alchemist":
				bot.style = "none"
				sim.own.belt = [{id = "draught", age = 9.0}, {id = "steam", age = 3.0}, {id = "glass", age = 9.0}]
				sim.own.mix = "ember"
				await _shot(id + "_half", 0.1)
		get_tree().quit()
	if "--lessons" in OS.get_cmdline_user_args():
		# What a new player sees: the lessons, one after the other.
		teach = true
		for id in ["hourkeeper", "alchemist"]:
			class_id = id
			loot.taught = []
			bot = null
			_play("Normal")
			sim.start()
			for i in 6:
				RenderingServer.render_loop_enabled = false
				if i > 2 and sim.pull < 2:
					sim.pull = 2
					sim._prepare()
					sim.start()
				for k in 1200:
					await get_tree().physics_frame
					# Nobody heals in between, so that nobody may die.
					for p in sim.party:
						p.hp = maxf(p.hp, p.max_hp * 0.55)
					if lesson:
						break
				await _shot("%s_lesson%d" % [id, i], 0.1)
				if lesson and lesson.id:
					_cast(lesson.id)
				elif lesson:
					_taught()
		get_tree().quit()
		return
	if "--moon" in OS.get_cmdline_user_args():
		loot.known = Sim.Dungeons.LESSONS.keys()
		loot.seals = 57
		dungeon = 3
		mouse = Vector2(1000, 470)
		await _shot("moon_menu", 0.2)
		_go()
		await _shot("moon_ready", 0.2)
		bot = Bot.new()
		sim.start()
		await _shot("moon_chains", 8.0)
		await _shot("moon_verdict", 9.5)
		sim.pull = 1
		sim._prepare()
		sim.start()
		await _shot("moon_greed", 8.2)
		await _shot("moon_dark", 6.0)
		sim.pull = 2
		sim._prepare()
		sim.start()
		await _shot("moon_king", 10.5)
		dungeon = 4
		mouse = Vector2.ZERO
		loot.seals = 30
		_go()
		sim.pull = 1
		sim._prepare()
		sim.phase = "won"
		await _shot("wager_pot", 0.2)
		_cash()
		await _shot("wager_cash", 3.0)
		sim = null
		class_id = "druid"
		gear_open = true
		treasure.picked = "mirror"
		await _shot("moon_gear", 0.2)
		journal.show(11)
		gear_open = false
		await _shot("moon_page", 0.2)
		get_tree().quit()
		return
	if "--journal" in OS.get_cmdline_user_args():
		class_id = "disc"
		_play("Normal")
		await _shot("new_ready", 0.2)
		sim.pull = 2
		sim._prepare()
		await _shot("new_boss", 0.2)
		sim.start()
		bot = Bot.new()
		await _shot("new_fight", 9.6)
		bot.style = "none"
		sim.party[1].hp = 1.0
		while sim.phase == "fight":
			await get_tree().process_frame
		await _shot("new_page", 0.3)
		journal.close()
		await _shot("new_lost", 0.3)
		_next()
		await _shot("new_again", 0.3)
		get_tree().quit()
		return
	loot.known = Sim.Dungeons.LESSONS.keys()
	if "--loot" in OS.get_cmdline_user_args():
		await _film_loot()
		return
	# With --dungeons only the later dungeons.
	for id in [] if "--dungeons" in OS.get_cmdline_user_args() else Sim.HEALERS.keys():
		class_id = id
		bot = null
		_play("Normal")
		await _shot(id + "_ready", 0.3)
		bot = Bot.new()
		sim.pull = 2
		sim._prepare()
		sim.start()
		await _shot(id + "_boss", 17.4)
	# The warnings, one picture with all of them.
	for id in ["disc", "threadweaver", "shepherd"]:
		class_id = id
		bot = Bot.new()
		_play("Normal")
		sim.pull = 2
		sim._prepare()
		await _shot(id + "_ready3", 0.2)
		sim.start()
		await _shot(id + "_later", 11.0)
		sim.party[3].magic = {name = "Grave Mark", left = 12.0, tick = 1.0, damage = 42.0, grow = 6.0}
		sim.party[0].hp = 700.0
		bot.style = "none"
		sim.foe.cast = {name = "Crushing Blow", left = 1.6, total = 2.6, target = sim.party[0], damage = 860, kind = "tank"}
		await _shot(id + "_warn", 0.1)
		sim.foe.cast = {name = "Toll", left = 1.2, total = 3.0, target = null, damage = 370, kind = "all"}
		await _shot(id + "_toll", 0.1)
		bot.style = "good"
	# Every fight of the later dungeons, at moments when something happens.
	class_id = "druid"
	bot.style = "good"
	for which in [1, 2]:
		dungeon = which
		for n in 3:
			_play("Normal")
			sim.pull = n
			sim._prepare()
			var title := "d%d_%d" % [which + 1, n + 1]
			await _shot(title + "_ready", 0.2)
			sim.start()
			for i in 3:
				await _shot("%s_%d" % [title, i], [9.0, 7.5, 9.5][i])
	sim.foe.hp = sim.foe.max_hp * 0.69
	await _shot("d3_3_fly", 6.0)
	# Geysers, and a bomb whose carrier still has to run.
	for what in [[1, "Geysers", 0.8], [2, "Living Bomb", 0.4]]:
		dungeon = what[0]
		_play("Normal")
		sim.pull = 2
		sim._prepare()
		sim.start()
		await _shot("wait", 4.0)
		for k in sim.foe.moves:
			if k.name == what[1]:
				sim._land(sim.foe, k.merged({target = sim.party[4]}))
		await _shot(what[1].to_lower().replace(" ", "_"), what[2])
	dungeon = 0
	_play("Normal")
	sim.pull = 2
	sim._prepare()
	sim.start()
	bot.style = "none"
	RenderingServer.render_loop_enabled = false
	while sim.phase == "fight":
		await get_tree().process_frame
	await _shot("lost", 0.4)
	sim.pull = 2
	sim.phase = "won"
	await _shot("summary", 0.2)
	get_tree().quit()


## The menu, the gear screen and the reveal, with a made-up collection.
func _film_loot() -> void:
	loot.rng.seed = 12
	for i in 9:
		loot.reward("disc", 2, i % 3, true, true)
	for id in ["twin_flame", "phoenix", "golden_lute", "grimoire"]:
		if id not in loot.relics:
			loot.relics.append(id)
	loot.active.disc = "twin_flame"
	for i in loot.bag.duplicate():
		if Loot.item_score(i) > Loot.item_score(loot.worn[i.slot]):
			loot.wear(i)
	loot.clear_dungeon(0, 2, "Discipline Priest")
	_fit(true)
	await _shot("loot_menu", 0.3)
	rung = 3
	gear_open = true
	mouse = Vector2(140, 440)
	await _shot("loot_gear", 0.2)
	treasure.picked = loot.bag[0]
	mouse = Vector2.ZERO
	await _shot("loot_item", 0.2)
	gear_open = false
	for id in ["bard", "threadweaver"]:
		class_id = id
		_fit(true)
		gear_open = false
		sim = null
		mouse = Vector2(300, 470) if id == "bard" else Vector2.ZERO
		await _shot("match_" + id, 0.2)
	for id in ["bloodbinder", "tinker", "tarot"]:
		class_id = id
		_play("Normal")
		sim.pull = 1
		sim._prepare()
		await _shot("magic_%s_ready" % id, 0.2)
		sim.start()
		sim.party[3].magic = {name = "Rot", left = 12.0, tick = 1.0, damage = 42.0, grow = 6.0}
		await _shot("magic_" + id, 0.2)
	class_id = "disc"
	sim = null
	sheet = true
	await _shot("icons", 0.1)
	sheet = false
	keys_open = true
	await _shot("keys", 0.2)
	keys_open = false
	_play("Depth 1")
	await _shot("loot_ready", 0.2)
	sim.phase = "won"
	var got := loot.reward("disc", 3, 0, true, true)
	got.drops = [{item = loot.bag[-1]}, {item = loot.bag[-2]}, {relic = "phoenix"}]
	treasure.show(got)
	await _shot("loot_won_a", 1.5)
	await _shot("loot_won_b", 1.3)
	sim.pull = 2
	await _shot("loot_summary", 1.5)
	get_tree().quit()


## All spells of all classes on one picture.
func _icon_sheet() -> void:
	draw_rect(Rect2(0, 0, 1280, 720), Color("0d0e12"))
	var y := 6.0
	for id in Sim.HEALERS:
		_text(Vector2(8, y + 28), Sim.HEALERS[id].NAME, 13)
		var x := 150.0
		for s in Sim.HEALERS[id].SPELLS:
			if not s.id.begins_with("card"):
				Icons.draw(self, s.id, Rect2(x, y, 42, 42))
				_text(Vector2(x + 46, y + 26), s.name.left(9), 11, DIM)
			x += 112
		y += 47


func _shot(what: String, seconds: float) -> void:
	# Nothing is drawn while waiting, which is much quicker. Needs --fixed-fps 60.
	RenderingServer.render_loop_enabled = false
	await get_tree().create_timer(seconds).timeout
	RenderingServer.render_loop_enabled = true
	for i in 3:
		await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/%s.png" % [shots, what])
