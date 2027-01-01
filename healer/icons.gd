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
	lullaby = Color("a0a8ff"), tone = Color("8fd8ff"), steady = Color("9fb4ff"), encore = Color("ff80c0"),
}


static func draw(c: CanvasItem, id: String, r: Rect2) -> void:
	var col: Color = COLORS[id]
	var m := r.get_center()
	var s := r.size.x / 48.0
	c.draw_rect(r, col.darkened(0.78))
	c.draw_circle(m, 19 * s, col.darkened(0.6))
	match id:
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
		"radiance", "dawn", "sanctify":
			c.draw_circle(m, 7 * s, col)
			for i in 8:
				var d := Vector2.from_angle(i * TAU / 8)
				c.draw_line(m + d * 10 * s, m + d * 17 * s, col, 3 * s)
		"purify", "cure", "cleanse", "spirit", "hpurify", "detox", "natural", "undo", "tone":
			c.draw_arc(m, 12 * s, 0, TAU, 28, col, 3 * s)
			c.draw_line(m + Vector2(-5, 0) * s, m + Vector2(-1, 5) * s, col, 3 * s)
			c.draw_line(m + Vector2(-1, 5) * s, m + Vector2(6, -5) * s, col, 3 * s)
		"suppress", "blessing", "ironbark", "stone", "dilation", "scab", "steady":
			c.draw_arc(m + Vector2(0, 5) * s, 15 * s, PI, TAU, 20, col, 5 * s)
			c.draw_circle(m + Vector2(0, 5) * s, 5 * s, col)
			c.draw_line(m + Vector2(-15, 9) * s, m + Vector2(15, 9) * s, col, 3 * s)
		"evangelism":
			c.draw_arc(m, 15 * s, 0, TAU, 28, col, 2 * s)
			_cross(c, m, 11 * s, 3 * s, col)
		"rejuv":
			_leaf(c, m, s, 1.0, 0.6, col)
		"regrowth":
			_leaf(c, m + Vector2(-6, 2) * s, s, 0.75, 0.1, col)
			_leaf(c, m + Vector2(7, 2) * s, s, 0.75, 1.1, col)
		"growth":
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
		"tranquility", "hymn", "tide":
			for k in 3:
				c.draw_arc(m, (6 + k * 5) * s, k, k + TAU * 0.75, 24, col, 2.5 * s)
		"riptide", "drop", "transfuse", "draw":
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
		"chain", "even", "brother", "vivify":
			var at: Array = {chain = [Vector2(-12, 9), Vector2(-2, -8), Vector2(7, 7), Vector2(14, -9)],
				even = [Vector2(-13, 0), Vector2(0, 0), Vector2(13, 0)], brother = [Vector2(-9, 5), Vector2(9, -5)],
				vivify = [Vector2(-10, 9), Vector2(0, -11), Vector2(10, 9), Vector2(-10, 9)]}[id]
			for k in at.size():
				if k > 0:
					c.draw_line(m + at[k - 1] * s, m + at[k] * s, col.darkened(0.2), 3 * s)
				c.draw_circle(m + at[k] * s, 5.5 * s, col)
		"serenity", "mending", "prayer", "guardian", "revival":
			_cross(c, m, 8 * s, 2.5 * s, col)
			var n: int = {serenity = 1, mending = 5, prayer = 3, guardian = 2, revival = 4}[id]
			for k in n:
				c.draw_arc(m, 14 * s, k * TAU / n + 0.25, (k + 1) * TAU / n - 0.25, 12, col, 3 * s)
		"mist", "wave":
			for k in 3:
				c.draw_arc(m + Vector2(-6 + k * 6, -8 + k * 8) * s, 8 * s, PI, TAU, 14, col, 3 * s)
				if id == "wave":
					c.draw_line(m + Vector2(-16, 15) * s, m + Vector2(16, 15) * s, col, 3 * s)
		"kick":
			c.draw_arc(m + Vector2(0, 8) * s, 11 * s, PI, TAU, 18, col, 4 * s)
			for k in 3:
				var d := Vector2.from_angle(-PI / 2 + (k - 1) * 0.8)
				c.draw_line(m + Vector2(0, 8) * s + d * 15 * s, m + Vector2(0, 8) * s + d * 22 * s, col, 3 * s)
		"palm":
			c.draw_circle(m + Vector2(0, 6) * s, 9 * s, col)
			for k in 4:
				c.draw_circle(m + Vector2(-12 + k * 8, -6 - 5 * (k in [1, 2] as int)) * s, 4 * s, col)
		"cocoon":
			c.draw_arc(m, 14 * s, 0, TAU, 28, col, 4 * s)
			c.draw_circle(m, 6 * s, col.darkened(0.2))
		"flame":
			c.draw_colored_polygon(_at(m, s, [0, -17, 9, -2, 10, 8, 0, 16, -10, 8, -8, -3, -3, 1]), col)
		"breath":
			for k in 3:
				c.draw_arc(m + Vector2(-14, 0) * s, (9 + k * 8) * s, -0.6, 0.6, 12, col, 4 * s)
		"echo", "repeat":
			for k in 3:
				c.draw_arc(m, (5 + k * 5) * s, 0, TAU, 24, Color(col, 1 - k * 0.28), 2.5 * s)
		"blossom":
			for k in 6:
				_leaf(c, m + Vector2.from_angle(k * TAU / 6) * 9 * s, s, 0.5, k * TAU / 6 + PI / 2, col)
			c.draw_circle(m, 4 * s, Color("fff0a0"))
		"reversion", "hrewind", "rewind", "back":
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
		"slow":
			c.draw_colored_polygon(_at(m, s, [-11, -15, 11, -15, 0, 0]), col)
			c.draw_colored_polygon(_at(m, s, [0, 0, 11, 15, -11, 15]), col)
		"stasis":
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
		"shock":
			c.draw_colored_polygon(_at(m, s, [0, -17, 4, -4, 17, 0, 4, 4, 0, 17, -4, 4, -17, 0, -4, -4]), col)
		"glory":
			_cross(c, m, 11 * s, 3.5 * s, col)
			for k in 4:
				c.draw_circle(m + Vector2.from_angle(k * TAU / 4 + TAU / 8) * 13 * s, 3 * s, col)
		"hammer":
			c.draw_line(m + Vector2(-9, 15) * s, m + Vector2(4, -4) * s, col.darkened(0.3), 4 * s)
			c.draw_colored_polygon(_at(m, s, [-7, -10, 3, -17, 14, -2, 4, 5]), col)
		"hands":
			c.draw_circle(m + Vector2(0, -8) * s, 6 * s, col)
			c.draw_arc(m + Vector2(0, -6) * s, 17 * s, 0.3, PI - 0.3, 20, col, 5 * s)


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
