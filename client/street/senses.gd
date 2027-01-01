extends Control
## What the player feels: danger just ahead, the state of the body, and what that
## does to eyes and ears.

var camera: Camera3D
var health := {state = 0, blood = 1.0, oxygen = 1.0, pain = 0.0, sight = 1.0, smeared = 0.0, hearing = 1.0, ringing = 0.0, stunned = 0.0,
	arms = [1.0, 1.0], legs = [1.0, 1.0], outside = 0.0, inside = 0.0, aids = -1}
## What the wounds do. A wound that is not felt yet is not told either.
var ails := {guts = 0.0, breath = 1.0, throat = 0.0, back = false, clear = 1.0, reels = 0.0, pulse = 75, numb = false}
var gear := {weapon = "-", rounds = 0, magazine = 0, spares = 0, heat = 0.0, jammed = false, broken = false, busy = "", grenades = 0, other = "-"}
var sides := {west = 10, east = 10, near = "-", cover = false, focus = 1.0}
var dangers: Array[Dictionary] = []
## The grenade in the hand, and the way it would fly.
var arc := {state = 0, seconds = 0.0, way = PackedVector3Array()}

var _over := ColorRect.new()
var _double := ColorRect.new()
var _paint := ShaderMaterial.new()
var _blur := ShaderMaterial.new()
var _shown := {smeared = 0.0, dark = 0.0, pain = 0.0}


func _ready() -> void:
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE
	_paint.shader = preload("res://street/overlay.gdshader")
	_blur.shader = preload("res://street/blur.gdshader")
	for pair in [[_double, _blur], [_over, _paint]]:
		pair[0].material = pair[1]
		pair[0].set_anchors_and_offsets_preset(PRESET_FULL_RECT)
		pair[0].mouse_filter = MOUSE_FILTER_IGNORE
		pair[0].show_behind_parent = true
		add_child(pair[0])


func receive(w: PackedStringArray) -> bool:
	match w[0]:
		"danger":
			dangers.clear()
			var l := Marshalls.base64_to_raw(w[1]).to_float32_array() if w[1] != "-" else PackedFloat32Array()
			for i in range(0, l.size(), 10):
				dangers.append({at = Vector3(l[i], l[i + 1], l[i + 2]), kind = int(l[i + 3]), time = l[i + 4], miss = l[i + 5], joules = l[i + 6], way = Vector3(l[i + 7], l[i + 8], l[i + 9])})
		"arc":
			var l := Marshalls.base64_to_raw(w[3]).to_float32_array() if w[3] != "-" else PackedFloat32Array()
			var way := PackedVector3Array()
			for i in range(0, l.size() - 2, 3):
				way.append(Vector3(l[i], l[i + 1], l[i + 2]))
			arc = {state = int(w[1]), seconds = float(w[2]), way = way}
		"health":
			var old: float = health.smeared
			var keys := ["blood", "oxygen", "pain", "sight", "smeared", "hearing", "ringing", "stunned"]
			health.state = int(w[1])
			for i in keys.size():
				health[keys[i]] = float(w[i + 2])
			health.arms = [float(w[10]), float(w[11])]
			health.legs = [float(w[12]), float(w[13])]
			health.outside = float(w[14])
			health.inside = float(w[15])
			health.aids = int(w[16])
			if health.smeared > old + 0.1:
				_paint.set_shader_parameter("luck", Vector2(randf(), randf()) * 40.0)
		"ails": ails = {guts = float(w[1]), breath = float(w[2]), throat = float(w[3]), back = w[4] == "1", clear = float(w[5]), reels = float(w[6]), pulse = int(w[7]) * 5, numb = w[8] == "1"}
		"gear":
			gear = {weapon = w[1].replace("_", " "), rounds = int(w[2]), magazine = int(w[3]), spares = int(w[4]), heat = float(w[5]), jammed = w[6] == "1", broken = w[7] == "1",
				busy = w[8] if w[8] != "0" else "", grenades = int(w[9]), other = w[10].replace("_", " ")}
		"sides": sides = {west = int(w[1]), east = int(w[2]), near = w[3].replace("_", " "), cover = w[4] == "1", focus = float(w[5])}
		_: return false
	return true


## How much of the world is still heard, 0 to 1.
func hears() -> float:
	return clampf(health.hearing / (1.0 + 0.25 * health.ringing), 0.03, 1.0) if health.state == 0 else 0.12


## Shows everything once, so that it does not stutter later.
func sample(on: bool) -> void:
	set_process(not on)
	_over.visible = on
	_double.visible = on


func _process(delta: float) -> void:
	var k := 1.0 - exp(-7.0 * delta)
	var dark := clampf((0.80 - health.blood) * 1.6, 0.0, 0.7) + clampf(1.0 - health.oxygen, 0.0, 1.0) * 0.7
	if health.state:
		dark = 1.0 if health.state == 1 else 0.86
	_shown.smeared = lerpf(_shown.smeared, health.smeared, k * (2.0 if health.smeared > _shown.smeared else 0.4))
	_shown.dark = lerpf(_shown.dark, clampf(dark, 0.0, 1.0), k * 0.3)
	_shown.pain = lerpf(_shown.pain, clampf(health.pain, 0.0, 1.3), k)
	_over.visible = _shown.smeared + _shown.dark + _shown.pain > 0.02 or health.sight < 0.99
	if _over.visible:
		for n in _shown:
			_paint.set_shader_parameter(n, _shown[n])
		_paint.set_shader_parameter("sight", health.sight)
		_paint.set_shader_parameter("wide", size.x / maxf(size.y, 1.0))
	var much := clampf(health.stunned * 0.6 + (1.0 - health.oxygen) * 0.8, 0.0, 1.0)
	_double.visible = much > 0.04
	if _double.visible:
		_blur.set_shader_parameter("much", much)
	queue_redraw()


## Marks on everything that is about to hurt. What comes from outside the picture
## gets an arrow at the edge.
func _draw() -> void:
	if camera == null:
		return
	var middle := size * 0.5
	if sides.focus < 0.99 and health.state == 0:
		# How long danger can still slow time down.
		var bar := Rect2(middle.x - 90, 48, 180, 6)
		draw_rect(bar, Color(0, 0, 0, 0.45))
		draw_rect(Rect2(bar.position, Vector2(180 * sides.focus, 6)), Color("ffd24a") if sides.focus > 0.0 else Color.RED)
	if arc.state > 0:
		var lit: bool = arc.state == 2
		var paint := Color("ff7a1e") if lit else Color("7ee04a")
		for i in range(1, arc.way.size()):
			if not (camera.is_position_behind(arc.way[i]) or camera.is_position_behind(arc.way[i - 1])):
				# Dark below, so that it shows against a bright wall as well.
				for under in [true, false]:
					draw_line(camera.unproject_position(arc.way[i - 1]), camera.unproject_position(arc.way[i]), Color(0, 0, 0, 0.55) if under else paint, 7.0 if under else 3.5, true)
		if arc.way.size() > 1 and not camera.is_position_behind(arc.way[-1]):
			draw_arc(camera.unproject_position(arc.way[-1]), 11.0, 0, TAU, 20, Color(0, 0, 0, 0.55), 7.0, true)
			draw_arc(camera.unproject_position(arc.way[-1]), 11.0, 0, TAU, 20, paint, 3.5, true)
		var words := "Burning for %.1f s. Let go of G to throw!" % arc.seconds if lit else "Let go of G: throw      Left mouse: cook it      Right mouse: put it away"
		var wide := ThemeDB.fallback_font.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 18).x
		draw_string_outline(ThemeDB.fallback_font, Vector2(middle.x - wide * 0.5, size.y * 0.72), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 18, 6, Color(0, 0, 0, 0.7))
		draw_string(ThemeDB.fallback_font, Vector2(middle.x - wide * 0.5, size.y * 0.72), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 18, paint)
	for d in dangers:
		var hits: bool = d.kind == 0 and d.miss < 0.30
		var colour := Color("ff3524") if hits else Color("ffb02e")
		if d.kind == 1:
			colour = Color("ffe25a")
		elif d.kind == 2:
			colour = Color("ff7a1e")
		var here := camera.unproject_position(d.at)
		var seen := not camera.is_position_behind(d.at) and Rect2(Vector2.ZERO, size).grow(-24).has_point(here)
		var soon := clampf(1.0 - d.time / (0.35 if d.kind != 2 else 3.0), 0.0, 1.0)
		if seen:
			var r := 10.0 + 26.0 * soon if d.kind == 0 else 16.0 + 6.0 * sin(Time.get_ticks_msec() * 0.02)
			draw_arc(here, r, 0, TAU, 24, Color(colour, 0.9), 2.5, true)
			if d.kind == 0:
				# The way it will go.
				var to: Vector3 = d.at + d.way * d.time
				var last: Vector2 = here
				for i in range(1, 9):
					var p: Vector3 = d.at.lerp(to, i / 8.0)
					if camera.is_position_behind(p):
						break
					var q := camera.unproject_position(p)
					draw_line(last, q, Color(colour, 0.75 - 0.06 * i), 3.0 if hits else 1.6, true)
					last = q
				draw_circle(here, 3.5, colour)
			elif d.kind == 2:
				draw_string(ThemeDB.fallback_font, here + Vector2(24, 6), "%.1f s%s" % [d.time, "   G: throw it back!   K: kick it" if d.joules > 0.5 else ""], HORIZONTAL_ALIGNMENT_LEFT, -1, 20, colour)
		else:
			var side: Vector3 = camera.global_transform.basis.inverse() * (d.at - camera.global_position)
			var way := Vector2(side.x, -side.y if absf(side.z) < absf(side.y) else side.z).normalized()
			var tip := middle + way * minf(size.x, size.y) * (0.40 - 0.06 * soon)
			var across := way.orthogonal() * (12.0 + 12.0 * soon)
			draw_colored_polygon(PackedVector2Array([tip + way * (20.0 + 14.0 * soon), tip + across, tip - across]), Color(colour, 0.55 + 0.4 * soon))


# ---- in words ----

func body_text() -> String:
	var h := health
	var t := ""
	if h.state == 1:
		return "Unconscious"
	if h.state == 2:
		return ""
	if ails.numb:
		# Not noticed yet, so not told either. The blood on the ground says it.
		pass
	elif h.outside > 0.02:
		t += "\nBleeding %.1f litres a minute: hold Z" % h.outside if h.outside >= 0.1 else "\nBleeding a little: hold Z"
	if h.inside > 0.05:
		t += "\nBleeding inside: no first aid for that"
	if h.blood < 0.93:
		t += "\nBlood left %d%%" % roundi(h.blood * 100)
	for i in 2:
		var title: String = ["left", "right"][i]
		if h.arms[i] < 0.75:
			t += "\n%s arm %s" % [title.capitalize(), "useless" if h.arms[i] < 0.2 else "weak"]
		if h.legs[i] < 0.75:
			t += "\n%s leg %s" % [title.capitalize(), "useless" if h.legs[i] < 0.35 else "weak"]
	if h.sight < 0.9:
		t += "\nBlind" if h.sight < 0.25 else "\nOne eye lost"
	if h.hearing < 0.8:
		t += "\nEardrums torn"
	if ails.back:
		t += "\nSpine hit: the legs are gone"
	if ails.guts > 0.15:
		t += "\nBelly torn: you can't stand straight or run"
	if ails.throat > 0.3:
		t += "\nThroat open"
	if ails.breath < 0.9:
		t += "\nLung hit: %d%% of your breath" % roundi(ails.breath * 100)
	if ails.reels > 0.25:
		t += "\nDizzy" if ails.clear > 0.5 else "\nFading"
	if ails.pulse > 105 and t != "":
		t += "\nPulse %d" % ails.pulse
	if h.oxygen < 0.7:
		t += "\nFainting"
	if h.aids >= 0:
		t += "\nBinding %s…" % ("your wound" if h.aids == 0 else "a friend's wound")
	return t


func gear_text() -> String:
	var g := gear
	if g.weapon == "-":
		return "No weapon" + ("\nU  take the %s" % sides.near if sides.near != "-" else "")
	var t := "%s   %d / %d   %d full magazine%s" % [g.weapon.to_upper(), g.rounds, g.magazine, g.spares, "" if g.spares == 1 else "s"]
	if g.broken:
		t += "\nSHOT TO PIECES: press 2 or take another"
	elif g.busy:
		var p: PackedStringArray = g.busy.split(":")
		t += "\n%s… %s s" % [p[0].capitalize(), p[1]]
	elif g.jammed:
		t += "\nJAMMED: press R"
	elif g.rounds == 0:
		t += "\nEMPTY: press R"
	if g.heat > 150.0:
		t += "\nBarrel %d °C%s" % [roundi(g.heat), ": it may jam" if g.heat > 190 else ""]
	if g.other != "-":
		t += "\nAlso: %s" % g.other
	t += "\nGrenades: %d" % g.grenades
	if sides.near != "-":
		t += "\nU  take the %s" % sides.near
	return t
