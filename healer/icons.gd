extends RefCounted
## Spell pictures, drawn from simple shapes.

const COLORS := {
	shield = Color("f2d68a"), flash = Color("fff1b8"), penance = Color("ffd24a"), smite = Color("ff9d4a"),
	radiance = Color("ffe27a"), purify = Color("8fd8ff"), suppress = Color("9fb4ff"), evangelism = Color("ffc93c"),
	rejuv = Color("7fd957"), regrowth = Color("b6e86a"), swiftmend = Color("4fe0a0"), lifebloom = Color("ff8fc0"),
	growth = Color("5cc46a"), cure = Color("8fd8ff"), ironbark = Color("c79a63"), tranquility = Color("7fe8d8"),
	shock = Color("ffd24a"), fol = Color("fff1b8"), glory = Color("ffb347"), hammer = Color("e0905a"),
	dawn = Color("ffe27a"), cleanse = Color("8fd8ff"), blessing = Color("9fb4ff"), hands = Color("fff6d0"),
	riptide = Color("4fb8ff"), surge = Color("9fe4ff"), stream = Color("58d0e8"), chain = Color("7fe0c0"),
	rain = Color("5a9cff"), spirit = Color("8fd8ff"), stone = Color("b89a70"), tide = Color("3fd0d0"),
	serenity = Color("fff0a0"), hflash = Color("fff1b8"), mending = Color("ffd27a"), prayer = Color("ffe9a8"),
	sanctify = Color("ffdf60"), hpurify = Color("8fd8ff"), guardian = Color("d8e4ff"), hymn = Color("ffc93c"),
	mist = Color("6fe8b0"), vivify = Color("9cf0c8"), kick = Color("ffa24a"), palm = Color("ffcf7a"),
	wave = Color("3fd898"), detox = Color("8fd8ff"), cocoon = Color("7fffd0"), revival = Color("c8ffe0"),
	reversion = Color("c8b06a"), flame = Color("ffb060"), breath = Color("60e090"), echo = Color("ffe08a"),
	blossom = Color("50d878"), natural = Color("8fd8ff"), dilation = Color("d8b870"), rewind = Color("f0d080"),
	hrewind = Color("e8c890"), mend = Color("fff1d0"), anchor = Color("8ab8e8"), repeat = Color("d8a8ff"),
	slow = Color("a8b8d8"), undo = Color("8fd8ff"), stasis = Color("c0f0ff"), back = Color("ffd080"),
	transfuse = Color("ff6070"), drain = Color("d03848"), brother = Color("ff90a0"), even = Color("e87888"),
	brain = Color("f04858"), draw = Color("c890ff"), scab = Color("b06050"), drop = Color("ff3048"),
	warm = Color("8ff08a"), ward = Color("fff0b0"), chorus = Color("ffb0e0"), sharp = Color("ff9d6a"),
	mindblast = Color("c080ff"), barrier = Color("ffe9a0"), well = Color("fff4b0"), apotheosis = Color("ffffff"),
	dwrath = Color("b8e060"), flourish = Color("a0ff90"), beacon = Color("ffe060"), wrath = Color("ffc040"),
	bolt = Color("70c8ff"), swift = Color("c0f0ff"), tea = Color("90e8a0"), roll = Color("80e0c0"),
	embrace = Color("58e0a0"), flight = Color("80ffc0"), payback = Color("e8c890"), holyfire = Color("ffb040"), sacrifice = Color("ff5060"),
	fermata = Color("ffc0e8"), dissonance = Color("ff6060"),
	knot = Color("f0a0d0"), stitch = Color("ffd0e8"), tug = Color("d890e0"), needle = Color("d0d8e8"), web = Color("e8b0ff"),
	silk = Color("ff90c8"), lifeline = Color("a0c8ff"), cut = Color("ff78a8"),
	ember = Color("ff7040"), dew = Color("50b0ff"), moss = Color("70c850"), throw = Color("e8e0d0"), uncork = Color("ffd070"),
	antidote = Color("8fd8ff"), turn = Color("c0c0c8"), philo = Color("ff5080"), draught = Color("ff4848"), glass = Color("b0e0ff"),
	sap = Color("90d840"), steam = Color("f0e0ff"), haze = Color("60d0a0"), powder = Color("ffa030"),
	hare = Color("e8d0b0"), tortoise = Color("90b070"), owl = Color("c8a888"), stroke = Color("ffe0c0"), herd = Color("d8c080"),
	lick = Color("8fd8ff"), fox = Color("ff8840"), shell = Color("80a860"), bear = Color("b08058"),
	sun = Color("ffd040"), star = Color("a0d0ff"), tower = Color("c8b8a8"), cups = Color("ff90a8"), swords = Color("d0d8e0"),
	wheel = Color("d0a0ff"), hanged = Color("90c0a0"), shuffle = Color("e0d8c8"), twice = Color("ffb0ff"), rite = Color("8fd8ff"),
	omen = Color("a080e0"), world = Color("60e0c0"),
	weld = Color("ffb050"), patch = Color("c8d0d8"), vent = Color("ff8050"), rivet = Color("a8b0b8"), drone = Color("70d0e0"),
	flush = Color("8fd8ff"), coolant = Color("60c0ff"), plating = Color("b0b8c8"), overdrive = Color("ff4020"), generator = Color("60e0ff"),
	hour = Color("ffe0a0"), fortune = Color("ffc878"), lullaby = Color("a0a8ff"), tone = Color("8fd8ff"), steady = Color("9fb4ff"), encore = Color("ff80c0"),
}


## What a spell is for. Background and edge show it, the same for every class. Everything not named here heals.
const KIND_COLORS := {heal = Color("58cc66"), protect = Color("4f98ff"), attack = Color("ff5a40"), magic = Color("b06cff"), boost = Color("f2c040")}
const KIND_NAMES := {heal = "Heals", protect = "Protects", attack = "Attacks", magic = "Removes magic", boost = "Makes you stronger"}
const KIND := {
	protect = ["shield", "suppress", "barrier", "guardian", "ironbark", "blessing", "stone", "cocoon", "dilation", "anchor", "stasis", "slow", "scab", "brother",
		"ward", "lullaby", "dissonance", "lifeline", "dew", "glass", "tortoise", "shell", "tower", "hanged", "plating", "generator"],
	attack = ["penance", "smite", "mindblast", "hammer", "dwrath", "bolt", "kick", "palm", "drain", "sharp", "needle", "fox", "swords", "omen", "rivet", "powder", "payback", "holyfire"],
	magic = ["purify", "cure", "cleanse", "spirit", "hpurify", "detox", "natural", "undo", "draw"],
	boost = ["evangelism", "apotheosis", "flourish", "beacon", "wrath", "swift", "tea", "roll", "echo", "drop", "fermata", "encore", "silk",
		"turn", "philo", "overdrive", "coolant", "shuffle", "twice", "wheel"],
}
const PARTY := ["hpurify", "spirit", "radiance", "barrier", "sanctify", "prayer", "hymn", "growth", "tranquility", "dawn", "chain", "rain", "tide", "wave", "revival", "breath",
	"blossom", "flight", "back", "hour", "even", "brain", "chorus", "lullaby", "slow", "web", "cut", "uncork", "herd", "bear", "cups", "fortune",
	"world", "vent", "generator", "steam", "haze", "stone"]


static func kind(id: String) -> String:
	for k in KIND:
		if id in KIND[k]:
			return k
	return "heal"


static func draw(c: CanvasItem, id: String, r: Rect2) -> void:
	var col: Color = COLORS[id]
	var tone: Color = KIND_COLORS[kind(id)]
	var s := r.size.x / 48.0
	var m := r.get_center()
	c.draw_rect(r, tone.darkened(0.72))
	c.draw_circle(m, 19 * s, tone.darkened(0.55))
	_picture(c, id, m, s, col)
	c.draw_rect(r.grow(-1.2 * s), tone, false, 2.4 * s)
	# Three heads: it reaches the whole party.
	if id in PARTY and id != "even":   # Its picture shows them already.
		var at := Rect2(r.position + Vector2(13, 35) * s, Vector2(22, 12) * s)
		c.draw_rect(at, Color(0.03, 0.04, 0.05, 0.85))
		people(c, at.position, s)


static func people(c: CanvasItem, at: Vector2, s: float) -> void:
	for k in 3:
		var h := at + Vector2(4 + k * 7, 4) * s
		c.draw_circle(h, 2.3 * s, Color.WHITE)
		c.draw_arc(h + Vector2(0, 6.5) * s, 2.2 * s, PI, TAU, 8, Color.WHITE, 2.4 * s)


static func _picture(c: CanvasItem, id: String, m: Vector2, s: float, col: Color) -> void:
	match id:
		"purify", "cure", "cleanse", "spirit", "hpurify", "detox", "natural", "undo", "draw":
			# The purple effect, crossed out.
			for k in 6:
				c.draw_circle(m + Vector2.from_angle(k * TAU / 6) * 10 * s, 5 * s, Color("8a40d8"))
			c.draw_circle(m, 11 * s, Color("8a40d8"))
			match id:
				"cure":
					_leaf(c, m, s, 0.85, 0.6, Color("a8f070"))
				"spirit":
					c.draw_rect(Rect2(m + Vector2(-5, -15) * s, Vector2(10, 30) * s), Color.WHITE)
					c.draw_rect(Rect2(m + Vector2(-12, -9) * s, Vector2(24, 6) * s), Color.WHITE)
				"natural":
					c.draw_colored_polygon(_at(m, s, [0, -17, 9, -2, 10, 8, 0, 16, -10, 8, -8, -3, -3, 1]), Color("ffb050"))
				"undo":
					for k in 2:
						c.draw_colored_polygon(_at(m + Vector2(-11 + k * 11, 0) * s, s, [0, -10, 11, 0, 0, 10]), Color.WHITE)
				"draw":
					_drop(c, m + Vector2(0, -1) * s, s, 0.9, Color("ff4058"))
				"cleanse":
					_cross(c, m, 12 * s, 3.5 * s, Color("ffe27a"))
				_:
					c.draw_line(m + Vector2(-11, -11) * s, m + Vector2(11, 11) * s, Color.WHITE, 5 * s)
					c.draw_line(m + Vector2(11, -11) * s, m + Vector2(-11, 11) * s, Color.WHITE, 5 * s)
		"suppress", "blessing", "ironbark", "dilation", "scab", "plating", "guardian":
			var dark := col.darkened(0.6)
			if id == "guardian":
				for side in [-1, 1]:
					for k in 3:
						c.draw_line(m + Vector2(side * 7, -2 + k * 4) * s, m + Vector2(side * (19 - k * 2), -13 + k * 7) * s, Color.WHITE, 3.5 * s)
			_shield(c, m, s * (0.8 if id == "guardian" else 1.0), col)
			match id:
				"suppress":
					for k in 2:
						c.draw_polyline(_at(m + Vector2(0, -6 + k * 8) * s, s, [-7, -3, 0, 3, 7, -3]), dark, 3.5 * s)
				"blessing", "guardian":
					_cross(c, m, 8 * s, 2.5 * s, dark)
				"ironbark":
					for k in 3:
						c.draw_line(m + Vector2(-7 + k * 7, -11) * s, m + Vector2(-5 + k * 5, 8) * s, dark, 2.5 * s)
				"dilation":
					_glass(c, m, s * 0.6, dark)
				"scab":
					_drop(c, m + Vector2(0, 1) * s, s, 0.6, Color("ff3048"))
				"plating":
					for v in [[-8, -9], [8, -9], [-7, 3], [7, 3]]:
						c.draw_circle(m + Vector2(v[0], v[1]) * s, 2.4 * s, dark)
					c.draw_line(m + Vector2(-11, -3) * s, m + Vector2(11, -3) * s, dark, 2 * s)
		"stone":
			c.draw_rect(Rect2(m + Vector2(-9, -17) * s, Vector2(18, 29) * s), col)
			c.draw_line(m + Vector2(-9, -6) * s, m + Vector2(9, -6) * s, col.darkened(0.5), 2 * s)
			for side in [-1, 1]:
				c.draw_circle(m + Vector2(side * 4, -11) * s, 2 * s, Color("20160c"))
			_shield(c, m + Vector2(0, 2) * s, s * 0.45, KIND_COLORS.protect)
		"barrier", "generator":
			c.draw_arc(m + Vector2(0, 9) * s, 18 * s, PI, TAU, 26, col, 4 * s)
			c.draw_arc(m + Vector2(0, 9) * s, 14 * s, PI, TAU, 26, Color(col, 0.35), 5 * s)
			if id == "generator":
				c.draw_colored_polygon(_at(m + Vector2(0, 2) * s, s * 0.6, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), Color("ffe060"))
			else:
				_cross(c, m + Vector2(0, 2) * s, 6 * s, 2 * s, col)
		"serenity":
			_cross(c, m, 17 * s, 7 * s, col)
			_cross(c, m, 9 * s, 2 * s, Color.WHITE)
		"mending":
			_cross(c, m + Vector2(-8, 6) * s, 8 * s, 2.8 * s, col)
			c.draw_arc(m + Vector2(3, 2) * s, 12 * s, -PI * 0.85, -0.1, 16, col, 3 * s)
			c.draw_colored_polygon(_at(m, s, [9, 0, 21, 0, 15, 9]), col)
		"prayer":
			for side in [-1, 1]:
				c.draw_colored_polygon(_at(m, s, [side * 1, -15, side * 6, -10, side * 9, 6, side * 9, 12, side * 1, 12]), col.darkened(0.0 if side < 0 else 0.2))
			for k in 3:
				var d := Vector2.from_angle(-PI / 2 + (k - 1) * 0.8)
				c.draw_line(m + d * 15 * s, m + d * 20 * s, Color.WHITE, 2 * s)
		"revival":
			_heart(c, m + Vector2(0, -3) * s, s, col)
			_cross(c, m + Vector2(0, -4) * s, 7 * s, 2.3 * s, Color("1d7a4a"))
		"stroke", "hands", "palm":
			# An open hand.
			var o := m + Vector2(0, 2) * s
			for k in 4:
				c.draw_line(o + Vector2(-7.5 + k * 5, 3) * s, o + Vector2(-9 + k * 6, -13 - 3 * (k in [1, 2] as int)) * s, col, 4 * s)
			c.draw_line(o + Vector2(7, 9) * s, o + Vector2(15, 0) * s, col, 4 * s)
			c.draw_circle(o + Vector2(0, 7) * s, 9 * s, col)
			if id != "palm":
				_cross(c, o + Vector2(0, 7) * s, 6 * s, 2 * s, Color("208040"))
			else:
				_burst(c, o + Vector2(0, 7) * s, s * 0.45, Color("ff5030"))
		"kick":
			c.draw_colored_polygon(_at(m, s, [-9, -16, 1, -16, 2, 1, 13, 5, 14, 11, -9, 11]), col)
			for k in 3:
				c.draw_line(m + Vector2(-19, -9 + k * 8) * s, m + Vector2(-12, -9 + k * 8) * s, col, 2.5 * s)
		"mindblast":
			_burst(c, m, s * 1.1, col)
			c.draw_circle(m, 5 * s, Color("301048"))
		"omen", "dissonance":
			if id == "omen":
				c.draw_colored_polygon(_at(m, s, [-17, 0, -7, -9, 7, -9, 17, 0, 7, 9, -7, 9]), col)
				c.draw_circle(m, 6 * s, Color("ff4030"))
				c.draw_circle(m, 2.5 * s, Color.BLACK)
			else:
				_note(c, m, s, col)
				c.draw_line(m + Vector2(-14, -14) * s, m + Vector2(14, 14) * s, Color.WHITE, 4 * s)
		"shock":
			_cross(c, m + Vector2(-7, 5) * s, 9 * s, 3 * s, Color("a8ff9a"))
			c.draw_colored_polygon(_at(m + Vector2(8, -3) * s, s * 0.8, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), col)
		"bolt":
			c.draw_colored_polygon(_at(m, s, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), col)
			c.draw_line(m + Vector2(-15, -12) * s, m + Vector2(-9, -4) * s, col, 2.5 * s)
			c.draw_line(m + Vector2(15, 12) * s, m + Vector2(9, 4) * s, col, 2.5 * s)
		"dwrath":
			_burst(c, m, s * 0.95, col)
			_leaf(c, m, s, 0.55, 0.6, Color("2c6a20"))
		"hammer":
			c.draw_line(m + Vector2(-12, 16) * s, m + Vector2(3, -3) * s, Color("a07850"), 5 * s)
			c.draw_colored_polygon(_at(m, s, [-9, -10, 2, -19, 17, -1, 6, 8]), col)
		"rivet":
			c.draw_rect(Rect2(m + Vector2(-15, -9) * s, Vector2(23, 9) * s), col)
			c.draw_colored_polygon(_at(m, s, [-13, -1, -4, -1, -7, 14, -15, 14]), col.darkened(0.25))
			for k in 2:
				c.draw_line(m + Vector2(11 + k * 5, -5) * s, m + Vector2(13 + k * 5, -5) * s, Color("ffd060"), 4 * s)
		"fox":
			c.draw_colored_polygon(_at(m, s, [-14, -15, -6, -7, 6, -7, 14, -15, 13, 2, 0, 16, -13, 2]), col)
			c.draw_colored_polygon(_at(m, s, [-9, 5, 0, 1, 9, 5, 0, 16]), Color("fff0e0"))
			for side in [-1, 1]:
				c.draw_circle(m + Vector2(side * 5, -1) * s, 2 * s, Color("15130f"))
		"needle":
			c.draw_line(m + Vector2(-14, 14) * s, m + Vector2(9, -9) * s, col, 3.5 * s)
			c.draw_colored_polygon(_at(m, s, [4, -9, 9, -4, 18, -18]), Color.WHITE)
			c.draw_arc(m + Vector2(-11, 9) * s, 6 * s, 0.5, 4.5, 12, Color("ff90c8"), 2 * s)
		"beacon":
			c.draw_colored_polygon(_at(m, s, [-5, 16, 5, 16, 3, -4, -3, -4]), col)
			c.draw_circle(m + Vector2(0, -8) * s, 5 * s, Color.WHITE)
			for side in [-1, 1]:
				c.draw_colored_polygon(_at(m, s, [side * 6, -8, side * 19, -15, side * 19, -2]), Color(col, 0.7))
		"evangelism", "apotheosis", "wrath":
			# Arrows up: your other spells get better.
			if id == "wrath":
				for side in [-1, 1]:
					for k in 3:
						c.draw_line(m + Vector2(side * 4, 0 + k * 4) * s, m + Vector2(side * (19 - k * 2), -14 + k * 8) * s, col, 4 * s)
				c.draw_line(m + Vector2(0, -15) * s, m + Vector2(0, 14) * s, Color.WHITE, 4 * s)
				c.draw_line(m + Vector2(-6, 7) * s, m + Vector2(6, 7) * s, Color.WHITE, 3 * s)
			else:
				if id == "apotheosis":
					c.draw_arc(m + Vector2(0, -14) * s, 7 * s, 0, TAU, 20, Color("ffe060"), 2.5 * s)
				_cross(c, m + Vector2(-5, 3) * s, 11 * s, 3.5 * s, col)
				_up(c, m + Vector2(11, 2) * s, s * 0.8, Color.WHITE)
		"well":
			c.draw_rect(Rect2(m + Vector2(-12, 1) * s, Vector2(24, 13) * s), Color("a09078"))
			c.draw_line(m + Vector2(-15, 1) * s, m + Vector2(15, 1) * s, Color("d0c0a0"), 4 * s)
			for k in 3:
				c.draw_line(m + Vector2(-7 + k * 7, -3) * s, m + Vector2(-9 + k * 9, -16) * s, col, 3 * s)
		"lifeline", "brother", "even":
			# Friends tied together.
			var n := 3 if id == "even" else 2
			var y := -2.0 if n == 3 else 0.0
			c.draw_line(m + Vector2(-11, y + 2) * s, m + Vector2(11, y + 2) * s, Color("ff4058") if id != "lifeline" else col, 4 * s)
			for k in n:
				_man(c, m + Vector2(-12 + k * 24.0 / (n - 1), y) * s, s * (0.75 if n == 3 else 1.0), col)
		"drop":
			_drop(c, m, s, 1.1, col)
			_up(c, m + Vector2(0, 4) * s, s * 0.7, Color.WHITE)
		"coolant", "stasis":
			for k in 3:
				var d := Vector2.from_angle(k * PI / 3 + PI / 6) * 16 * s
				c.draw_line(m - d, m + d, col, 3 * s)
				for e in [m - d * 0.65, m + d * 0.65]:
					c.draw_circle(e, 2.8 * s, col)
			if id == "stasis":
				c.draw_arc(m, 17 * s, 0, TAU, 30, Color.WHITE, 2 * s)
		"overdrive":
			c.draw_arc(m + Vector2(0, 7) * s, 15 * s, PI, TAU, 24, Color("807060"), 5 * s)
			c.draw_arc(m + Vector2(0, 7) * s, 15 * s, TAU - 1.1, TAU, 12, col, 5 * s)
			c.draw_line(m + Vector2(0, 7) * s, m + Vector2(11, -2) * s, Color.WHITE, 3 * s)
			c.draw_circle(m + Vector2(0, 7) * s, 4 * s, Color.WHITE)
		"tide":
			for k in 2:
				var p := PackedVector2Array()
				for i in 13:
					p.append(m + Vector2(-16 + i * 32.0 / 12, -7 + k * 10 + sin(i * 1.05) * 4) * s)
				c.draw_polyline(p, col, 4 * s)
			_cross(c, m + Vector2(0, -12) * s, 5 * s, 1.8 * s, Color.WHITE)
		"hymn":
			_note(c, m + Vector2(-7, -2) * s, s * 0.9, col)
			_cross(c, m + Vector2(9, -5) * s, 8 * s, 2.6 * s, Color.WHITE)
		"payback":
			# An hourglass that is emptied over someone.
			c.draw_colored_polygon(_at(m, s, [-14, -16, 6, -16, -4, -3]), col)
			c.draw_colored_polygon(_at(m, s, [-4, -3, 6, 10, -14, 10]), col)
			c.draw_line(m + Vector2(-16, -17) * s, m + Vector2(8, -17) * s, Color.WHITE, 3 * s)
			c.draw_line(m + Vector2(-16, 11) * s, m + Vector2(8, 11) * s, Color.WHITE, 3 * s)
			c.draw_line(m + Vector2(6, 0) * s, m + Vector2(13, 7) * s, Color("ff5a40"), 4 * s)
			c.draw_colored_polygon(_at(m, s, [18, 13, 8, 10, 15, 2]), Color("ff5a40"))
		"slow", "swift", "roll":
			if id == "slow":
				c.draw_arc(m + Vector2(3, -3) * s, 9 * s, 0, TAU, 20, col, 4 * s)
				c.draw_circle(m + Vector2(3, -3) * s, 3 * s, col)
				c.draw_line(m + Vector2(-16, 8) * s, m + Vector2(16, 8) * s, Color("c8d890"), 4 * s)
				c.draw_line(m + Vector2(-14, 8) * s, m + Vector2(-17, -3) * s, Color("c8d890"), 3 * s)
			else:
				for k in 2:
					c.draw_polyline(_at(m + Vector2(-5 + k * 11, 0) * s, s, [-6, -11, 5, 0, -6, 11]), col, 5 * s)
		"repeat":
			_cross(c, m, 7 * s, 2.5 * s, col)
			for k in 2:
				var a := k * PI
				c.draw_arc(m + Vector2(0, -1) * s, 14 * s, a + 0.5, a + PI - 0.3, 14, col, 3 * s)
				var e := m + Vector2(0, -1) * s + Vector2.from_angle(a + PI - 0.2) * 14 * s
				c.draw_circle(e, 4 * s, Color.WHITE)
		"world":
			c.draw_circle(m + Vector2(0, -3) * s, 14 * s, Color("3080d0"))
			c.draw_circle(m + Vector2(-5, -7) * s, 6 * s, col)
			c.draw_circle(m + Vector2(6, 1) * s, 5 * s, col)
			c.draw_arc(m + Vector2(0, -3) * s, 14 * s, 0, TAU, 28, Color.WHITE, 2 * s)
		"fortune":
			c.draw_rect(Rect2(m + Vector2(-11, -18) * s, Vector2(22, 30) * s), Color("f4ead4"))
			_heart(c, m + Vector2(0, -5) * s, s * 0.6, Color("e04060"))
		"sacrifice":
			_heart(c, m, s, col)
			c.draw_line(m + Vector2(0, 9) * s, m + Vector2(0, -6) * s, Color.WHITE, 3 * s)
			c.draw_colored_polygon(_at(m, s, [-6, -4, 6, -4, 0, -12]), Color.WHITE)
		"hour", "back":
			c.draw_arc(m + Vector2(0, -2) * s, 13 * s, -PI * 0.6, PI * 1.1, 26, col, 3.5 * s)
			c.draw_colored_polygon(_at(m, s, [-5, -21, -5, -9, -14, -14]), col)
			if id == "hour":
				c.draw_line(m + Vector2(0, -2) * s, m + Vector2(0, -10) * s, Color.WHITE, 3 * s)
				c.draw_line(m + Vector2(0, -2) * s, m + Vector2(6, 1) * s, Color.WHITE, 3 * s)
			else:
				_cross(c, m + Vector2(0, -2) * s, 7 * s, 2.5 * s, Color.WHITE)
		"shield":
			c.draw_colored_polygon(_at(m, s, [-13, -13, 0, -17, 13, -13, 11, 5, 0, 17, -11, 5]), col)
			c.draw_line(m + Vector2(0, -11) * s, m + Vector2(0, 10) * s, col.darkened(0.5), 3 * s)
		"flash", "fol", "hflash", "surge", "mend":
			_cross(c, m, 15 * s, 5 * s, col)
		"penance":
			for i in 3:
				var o := Vector2(-9 + i * 9, 6 - i * 6) * s
				c.draw_line(m + o + Vector2(-6, 8) * s, m + o + Vector2(6, -8) * s, col, 4 * s)
		"smite":
			c.draw_colored_polygon(_at(m, s, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), col)
		"radiance", "dawn", "sanctify", "sun":
			c.draw_circle(m, 7 * s, col)
			for i in 8:
				var d := Vector2.from_angle(i * TAU / 8)
				c.draw_line(m + d * 10 * s, m + d * 17 * s, col, 3 * s)
		"-purify":
			c.draw_arc(m, 12 * s, 0, TAU, 28, col, 3 * s)
			c.draw_line(m + Vector2(-5, 0) * s, m + Vector2(-1, 5) * s, col, 3 * s)
			c.draw_line(m + Vector2(-1, 5) * s, m + Vector2(6, -5) * s, col, 3 * s)
		"-suppress":
			c.draw_arc(m + Vector2(0, 5) * s, 15 * s, PI, TAU, 20, col, 5 * s)
			c.draw_circle(m + Vector2(0, 5) * s, 5 * s, col)
			c.draw_line(m + Vector2(-15, 9) * s, m + Vector2(15, 9) * s, col, 3 * s)
		"-evangelism":
			c.draw_arc(m, 15 * s, 0, TAU, 28, col, 2 * s)
			_cross(c, m, 11 * s, 3 * s, col)
		"rejuv", "moss":
			_leaf(c, m, s, 1.0, 0.6, col)
		"regrowth":
			_leaf(c, m + Vector2(-6, 2) * s, s, 0.75, 0.1, col)
			_leaf(c, m + Vector2(7, 2) * s, s, 0.75, 1.1, col)
		"growth", "flourish":
			for k in 5:
				var a := k * TAU / 5
				_leaf(c, m + Vector2.from_angle(a) * 10 * s, s, 0.5, a + PI / 2, col)
		"swiftmend":
			_leaf(c, m, s, 0.95, 0.6, col)
			_cross(c, m, 7 * s, 2 * s, col.darkened(0.7))
		"lifebloom":
			for k in 5:
				c.draw_circle(m + Vector2.from_angle(k * TAU / 5 - PI / 2) * 9 * s, 6.5 * s, col)
			c.draw_circle(m, 5 * s, Color("ffe27a"))
		"tranquility":
			for k in 3:
				c.draw_arc(m, (6 + k * 5) * s, k, k + TAU * 0.75, 24, col, 2.5 * s)
		"riptide", "dew", "transfuse":
			_drop(c, m, s, 1.0, col)
			if id == "transfuse":
				_cross(c, m + Vector2(0, 4) * s, 5 * s, 1.5 * s, Color.WHITE)
		"rain", "brain":
			for k in 3:
				_drop(c, m + Vector2(-10 + k * 10, -6 + (k % 2) * 11) * s, s, 0.55, col)
		"stream":
			c.draw_rect(Rect2(m + Vector2(-5, -15) * s, Vector2(10, 31) * s), col)
			c.draw_rect(Rect2(m + Vector2(-12, -9) * s, Vector2(24, 6) * s), col)
			c.draw_circle(m + Vector2(0, 5) * s, 3 * s, col.darkened(0.7))
		"chain", "vivify":
			var at: Array = {chain = [Vector2(-12, 9), Vector2(-2, -8), Vector2(7, 7), Vector2(14, -9)],
				even = [Vector2(-13, 0), Vector2(0, 0), Vector2(13, 0)], brother = [Vector2(-9, 5), Vector2(9, -5)],
				vivify = [Vector2(-10, 9), Vector2(0, -11), Vector2(10, 9), Vector2(-10, 9)]}[id]
			for k in at.size():
				if k > 0:
					c.draw_line(m + at[k - 1] * s, m + at[k] * s, col.darkened(0.2), 3 * s)
				c.draw_circle(m + at[k] * s, 5.5 * s, col)
		"-serenity":
			_cross(c, m, 8 * s, 2.5 * s, col)
			var n: int = {serenity = 1, mending = 5, prayer = 3, guardian = 2, revival = 4}[id]
			for k in n:
				c.draw_arc(m, 14 * s, k * TAU / n + 0.25, (k + 1) * TAU / n - 0.25, 12, col, 3 * s)
		"mist", "wave":
			for k in 3:
				c.draw_arc(m + Vector2(-6 + k * 6, -8 + k * 8) * s, 8 * s, PI, TAU, 14, col, 3 * s)
				if id == "wave":
					c.draw_line(m + Vector2(-16, 15) * s, m + Vector2(16, 15) * s, col, 3 * s)
		"-kick":
			c.draw_arc(m + Vector2(0, 8) * s, 11 * s, PI, TAU, 18, col, 4 * s)
			for k in 3:
				var d := Vector2.from_angle(-PI / 2 + (k - 1) * 0.8)
				c.draw_line(m + Vector2(0, 8) * s + d * 15 * s, m + Vector2(0, 8) * s + d * 22 * s, col, 3 * s)
		"-palm":
			c.draw_circle(m + Vector2(0, 6) * s, 9 * s, col)
			for k in 4:
				c.draw_circle(m + Vector2(-12 + k * 8, -6 - 5 * (k in [1, 2] as int)) * s, 4 * s, col)
		"cocoon":
			c.draw_arc(m, 14 * s, 0, TAU, 28, col, 4 * s)
			c.draw_circle(m, 6 * s, col.darkened(0.2))
		"flame", "ember", "holyfire":
			c.draw_colored_polygon(_at(m, s, [0, -17, 9, -2, 10, 8, 0, 16, -10, 8, -8, -3, -3, 1]), col)
		"breath":
			for k in 3:
				c.draw_arc(m + Vector2(-14, 0) * s, (9 + k * 8) * s, -0.6, 0.6, 12, col, 4 * s)
		"echo":
			for k in 3:
				c.draw_arc(m, (5 + k * 5) * s, 0, TAU, 24, Color(col, 1 - k * 0.28), 2.5 * s)
		"blossom":
			for k in 6:
				_leaf(c, m + Vector2.from_angle(k * TAU / 6) * 9 * s, s, 0.5, k * TAU / 6 + PI / 2, col)
			c.draw_circle(m, 4 * s, Color("fff0a0"))
		"wheel", "turn", "reversion", "hrewind", "rewind":
			c.draw_arc(m, 12 * s, -PI * 0.5, PI * 1.1, 24, col, 3 * s)
			c.draw_colored_polygon(_at(m, s, [0, -19, 0, -6, -9, -12]), col)
			if id in ["hrewind", "rewind"]:
				c.draw_line(m, m + Vector2(0, -7) * s, col, 3 * s)
				c.draw_line(m, m + Vector2(5, 3) * s, col, 3 * s)
			elif id == "back":
				c.draw_circle(m, 5 * s, col)
		"anchor":
			c.draw_arc(m + Vector2(0, -12) * s, 4 * s, 0, TAU, 14, col, 2.5 * s)
			c.draw_line(m + Vector2(0, -8) * s, m + Vector2(0, 14) * s, col, 3 * s)
			c.draw_arc(m + Vector2(0, 2) * s, 12 * s, 0.1, PI - 0.1, 18, col, 3 * s)
		"-slow":
			c.draw_colored_polygon(_at(m, s, [-11, -15, 11, -15, 0, 0]), col)
			c.draw_colored_polygon(_at(m, s, [0, 0, 11, 15, -11, 15]), col)
		"-stasis":
			for k in 3:
				var d := Vector2.from_angle(k * PI / 3) * 15 * s
				c.draw_line(m - d, m + d, col, 3 * s)
		"drain":
			c.draw_colored_polygon(_at(m, s, [-12, -11, -3, -11, -7, 8]), col)
			c.draw_colored_polygon(_at(m, s, [3, -11, 12, -11, 7, 8]), col)
			c.draw_circle(m + Vector2(0, 14) * s, 3 * s, col)
		"warm", "ward", "sharp":
			_note(c, m, s, col)
			if id == "ward":
				c.draw_arc(m, 16 * s, 0, TAU, 28, col, 2 * s)
			elif id == "sharp":
				c.draw_line(m + Vector2(-14, -12) * s, m + Vector2(-5, -12) * s, col, 2 * s)
				c.draw_line(m + Vector2(-14, -7) * s, m + Vector2(-5, -7) * s, col, 2 * s)
		"chorus", "encore":
			for k in 3:
				_note(c, m + Vector2(-11 + k * 10, 4 - k * 4) * s, s * 0.7, col)
			if id == "encore":
				c.draw_line(m + Vector2(-16, 16) * s, m + Vector2(16, 16) * s, col, 3 * s)
		"lullaby":
			c.draw_circle(m, 13 * s, col)
			c.draw_circle(m + Vector2(6, -4) * s, 11 * s, col.darkened(0.6))
		"draught", "glass", "sap", "steam", "haze", "powder", "throw", "tea":
			c.draw_rect(Rect2(m + Vector2(-4, -17) * s, Vector2(8, 12) * s), col.darkened(0.35))
			c.draw_circle(m + Vector2(0, 5) * s, 11 * s, col)
			if id in ["steam", "haze"]:
				for k in 3:
					c.draw_circle(m + Vector2(-5 + k * 5, 5) * s, 2 * s, col.darkened(0.7))
			elif id == "powder":
				c.draw_circle(m + Vector2(0, 5) * s, 5 * s, Color("fff0a0"))
			elif id == "draught":
				_cross(c, m + Vector2(0, 5) * s, 6 * s, 2 * s, Color.WHITE)
		"uncork":
			for k in 3:
				c.draw_circle(m + Vector2(-10 + k * 10, 6 - 8 * (k % 2)) * s, 6 * s, [Color("ff4848"), Color("f0e0ff"), Color("90d840")][k])
		"philo":
			c.draw_colored_polygon(_at(m, s, [0, -17, 14, -4, 0, 17, -14, -4]), col)
			c.draw_line(m + Vector2(-14, -4) * s, m + Vector2(14, -4) * s, col.darkened(0.5), 2 * s)
		"knot", "silk", "web", "cut":
			if id == "web":
				for k in 6:
					c.draw_line(m, m + Vector2.from_angle(k * TAU / 6) * 17 * s, col, 2 * s)
				c.draw_arc(m, 8 * s, 0, TAU, 7, col, 2 * s)
				c.draw_arc(m, 14 * s, 0, TAU, 7, col, 2 * s)
			else:
				c.draw_arc(m + Vector2(-5, 0) * s, 8 * s, 0, TAU, 20, col, 3 * s)
				c.draw_arc(m + Vector2(5, 0) * s, 8 * s, 0, TAU, 20, col, 3 * s)
				if id == "cut":
					c.draw_line(m + Vector2(-12, 14) * s, m + Vector2(12, -14) * s, Color.WHITE, 3 * s)
				elif id == "silk":
					c.draw_line(m + Vector2(-17, 0) * s, m + Vector2(17, 0) * s, col, 3 * s)
				elif id == "lifeline":
					c.draw_line(m + Vector2(-16, 14) * s, m + Vector2(16, 14) * s, col, 3 * s)
		"stitch":
			c.draw_line(m + Vector2(-13, 13) * s, m + Vector2(12, -12) * s, col, 3.5 * s)
			c.draw_circle(m + Vector2(12, -12) * s, 4 * s, col)
			if id == "stitch":
				_cross(c, m + Vector2(8, 8) * s, 6 * s, 2 * s, col)
		"tug", "embrace", "flight":
			for k in 1 if id == "tug" else 2 if id == "embrace" else 3:
				var o := Vector2(0, 7 - k * 8) * s
				c.draw_line(m + o + Vector2(-12, 5) * s, m + o + Vector2(0, -6) * s, col, 4 * s)
				c.draw_line(m + o + Vector2(0, -6) * s, m + o + Vector2(12, 5) * s, col, 4 * s)
			if id == "tug":
				c.draw_circle(m + Vector2(0, 12) * s, 4 * s, col)
		"hare", "owl", "bear", "tortoise", "shell", "herd":
			match id:
				"hare":
					c.draw_line(m + Vector2(-5, -2) * s, m + Vector2(-8, -16) * s, col, 5 * s)
					c.draw_line(m + Vector2(5, -2) * s, m + Vector2(8, -16) * s, col, 5 * s)
				"owl":
					c.draw_colored_polygon(_at(m, s, [-12, -15, -2, -5, -12, 2]), col)
					c.draw_colored_polygon(_at(m, s, [12, -15, 2, -5, 12, 2]), col)
				"bear":
					c.draw_circle(m + Vector2(-9, -8) * s, 5 * s, col)
					c.draw_circle(m + Vector2(9, -8) * s, 5 * s, col)
			if id in ["tortoise", "shell"]:
				c.draw_arc(m + Vector2(0, 6) * s, 9 * s, PI, TAU, 16, col, 12 * s)
				c.draw_line(m + Vector2(-16, 9) * s, m + Vector2(17, 9) * s, col.lightened(0.3), 4 * s)
			elif id == "herd":
				for k in 3:
					c.draw_circle(m + Vector2(-10 + k * 10, 5 - 10 * (k % 2)) * s, 6 * s, [COLORS.hare, COLORS.owl, COLORS.tortoise][k])
			else:
				c.draw_circle(m + Vector2(0, 4) * s, 11 * s, col)
				c.draw_circle(m + Vector2(-4, 2) * s, 2.2 * s, Color("15130f"))
				c.draw_circle(m + Vector2(4, 2) * s, 2.2 * s, Color("15130f"))
		"star", "twice":
			var p := PackedVector2Array()
			for k in 10:
				p.append(m + Vector2.from_angle(-PI / 2 + k * TAU / 10) * (17 if k % 2 == 0 else 7) * s)
			c.draw_colored_polygon(p, col)
			if id == "twice":
				c.draw_circle(m, 4 * s, Color("402040"))
		"tower":
			c.draw_rect(Rect2(m + Vector2(-8, -9) * s, Vector2(16, 25) * s), col)
			for k in 3:
				c.draw_rect(Rect2(m + Vector2(-11 + k * 8, -16) * s, Vector2(6, 8) * s), col)
		"cups":
			for k in 3:
				c.draw_arc(m + Vector2(-10 + k * 10, 2 - 9 * (k % 2)) * s, 5 * s, 0, PI, 12, col, 4 * s)
		"swords":
			c.draw_line(m + Vector2(0, -17) * s, m + Vector2(0, 15) * s, col, 4 * s)
			c.draw_line(m + Vector2(-9, 6) * s, m + Vector2(9, 6) * s, col, 4 * s)
		"hanged":
			c.draw_line(m + Vector2(-12, -15) * s, m + Vector2(12, -15) * s, col, 3 * s)
			c.draw_line(m + Vector2(0, -15) * s, m + Vector2(0, 6) * s, col, 3 * s)
			c.draw_circle(m + Vector2(0, 11) * s, 5 * s, col)
		"shuffle":
			for k in 3:
				c.draw_set_transform(m, (k - 1) * 0.4)
				c.draw_rect(Rect2(Vector2(-6, -14) * s, Vector2(12, 22) * s), col.darkened(0.3 - k * 0.15))
			c.draw_set_transform(Vector2.ZERO)
			if id == "world":
				c.draw_arc(m, 17 * s, 0, TAU, 28, col, 2 * s)
		"patch":
			c.draw_circle(m, 13 * s, col)
			if id == "patch":
				_cross(c, m, 8 * s, 2.5 * s, col.darkened(0.7))
			elif id == "well":
				c.draw_circle(m, 8 * s, Color("3080c0"))
			else:
				c.draw_circle(m + Vector2(4, -3) * s, 7 * s, col.darkened(0.6))
		"vent":
			for k in 3:
				c.draw_line(m + Vector2(-9 + k * 9, 14) * s, m + Vector2(-9 + k * 9, -4 - 8 * (k % 2)) * s, col, 5 * s)
		"-rivet":
			for k in 4:
				c.draw_circle(m + Vector2(-8 + (k % 2) * 16, -8 + (k / 2) * 16) * s, 5 * s, col)
		"drone":
			c.draw_circle(m, 8 * s, col)
			c.draw_line(m + Vector2(-16, -11) * s, m + Vector2(-5, -11) * s, col, 3 * s)
			c.draw_line(m + Vector2(5, -11) * s, m + Vector2(16, -11) * s, col, 3 * s)
			c.draw_circle(m, 3 * s, Color("10202a"))
		"fermata":
			c.draw_arc(m + Vector2(0, 6) * s, 14 * s, PI, TAU, 20, col, 4 * s)
			c.draw_circle(m + Vector2(0, 4) * s, 4 * s, col)
		"-shock":
			c.draw_colored_polygon(_at(m, s, [0, -17, 4, -4, 17, 0, 4, 4, 0, 17, -4, 4, -17, 0, -4, -4]), col)
		"glory":
			_cross(c, m, 11 * s, 3.5 * s, col)
			for k in 4:
				c.draw_circle(m + Vector2.from_angle(k * TAU / 4 + TAU / 8) * 13 * s, 3 * s, col)
		"weld":
			c.draw_line(m + Vector2(-9, 15) * s, m + Vector2(4, -4) * s, col.darkened(0.3), 4 * s)
			c.draw_colored_polygon(_at(m, s, [-7, -10, 3, -17, 14, -2, 4, 5]), col)
			_cross(c, m + Vector2(10, 11) * s, 6 * s, 2.2 * s, Color.WHITE)
		"-hands":
			c.draw_circle(m + Vector2(0, -8) * s, 6 * s, col)
			c.draw_arc(m + Vector2(0, -6) * s, 17 * s, 0.3, PI - 0.3, 20, col, 5 * s)


static func _shield(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_colored_polygon(_at(m, s, [-14, -14, 0, -18, 14, -14, 12, 5, 0, 18, -12, 5]), col)


static func _heart(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_circle(m + Vector2(-6.5, -5) * s, 8 * s, col)
	c.draw_circle(m + Vector2(6.5, -5) * s, 8 * s, col)
	c.draw_colored_polygon(_at(m, s, [-13.5, -1, 0, -6, 13.5, -1, 0, 15]), col)


static func _man(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_circle(m + Vector2(0, -7) * s, 5 * s, col)
	c.draw_colored_polygon(_at(m, s, [-7, 10, -6, 0, 6, 0, 7, 10]), col)


static func _up(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_line(m + Vector2(0, 11) * s, m + Vector2(0, -3) * s, col, 5 * s)
	c.draw_colored_polygon(_at(m, s, [-8, -2, 8, -2, 0, -13]), col)


static func _burst(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	var p := PackedVector2Array()
	for k in 16:
		p.append(m + Vector2.from_angle(k * TAU / 16) * (17 if k % 2 == 0 else 9) * s)
	c.draw_colored_polygon(p, col)


static func _glass(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_colored_polygon(_at(m, s, [-11, -15, 11, -15, 0, 0]), col)
	c.draw_colored_polygon(_at(m, s, [0, 0, 11, 15, -11, 15]), col)


static func _drop(c: CanvasItem, m: Vector2, s: float, size: float, col: Color) -> void:
	c.draw_circle(m + Vector2(0, 5) * s * size, 10 * s * size, col)
	c.draw_colored_polygon(_at(m, s * size, [0, -17, 9, 1, -9, 1]), col)


static func _note(c: CanvasItem, m: Vector2, s: float, col: Color) -> void:
	c.draw_circle(m + Vector2(-3, 9) * s, 5.5 * s, col)
	c.draw_line(m + Vector2(2, 9) * s, m + Vector2(2, -13) * s, col, 2.5 * s)
	c.draw_line(m + Vector2(2, -13) * s, m + Vector2(10, -7) * s, col, 3 * s)


static func _leaf(c: CanvasItem, m: Vector2, s: float, size: float, turn: float, col: Color) -> void:
	var p := PackedVector2Array()
	for q in [Vector2(0, -16), Vector2(8, -6), Vector2(8, 5), Vector2(0, 14), Vector2(-8, 5), Vector2(-8, -6)]:
		p.append(m + (q * size * s).rotated(turn))
	c.draw_colored_polygon(p, col)
	c.draw_line(p[0], p[3], col.darkened(0.5), 2 * s * size)


static func _cross(c: CanvasItem, m: Vector2, a: float, w: float, col: Color) -> void:
	c.draw_rect(Rect2(m - Vector2(w, a), Vector2(w, a) * 2), col)
	c.draw_rect(Rect2(m - Vector2(a, w), Vector2(a, w) * 2), col)


static func _at(m: Vector2, s: float, n: Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in range(0, n.size(), 2):
		out.append(m + Vector2(n[i], n[i + 1]) * s)
	return out
