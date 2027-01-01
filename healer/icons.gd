extends RefCounted
## Spell pictures, drawn from simple shapes.

const COLORS := {
	shield = Color("f2d68a"), flash = Color("fff1b8"), penance = Color("ffd24a"), smite = Color("ff9d4a"),
	radiance = Color("ffe27a"), purify = Color("8fd8ff"), suppress = Color("9fb4ff"), evangelism = Color("ffc93c"),
	rejuv = Color("7fd957"), regrowth = Color("b6e86a"), swiftmend = Color("4fe0a0"), lifebloom = Color("ff8fc0"),
	growth = Color("5cc46a"), cure = Color("8fd8ff"), ironbark = Color("c79a63"), tranquility = Color("7fe8d8"),
	shock = Color("ffd24a"), fol = Color("fff1b8"), glory = Color("ffb347"), hammer = Color("e0905a"),
	dawn = Color("ffe27a"), cleanse = Color("8fd8ff"), blessing = Color("9fb4ff"), hands = Color("fff6d0"),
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
		"flash", "fol":
			_cross(c, m, 15 * s, 5 * s, col)
		"penance":
			for i in 3:
				var o := Vector2(-9 + i * 9, 6 - i * 6) * s
				c.draw_line(m + o + Vector2(-6, 8) * s, m + o + Vector2(6, -8) * s, col, 4 * s)
		"smite":
			c.draw_colored_polygon(_at(m, s, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), col)
		"radiance", "dawn":
			c.draw_circle(m, 7 * s, col)
			for i in 8:
				var d := Vector2.from_angle(i * TAU / 8)
				c.draw_line(m + d * 10 * s, m + d * 17 * s, col, 3 * s)
		"purify", "cure", "cleanse":
			c.draw_arc(m, 12 * s, 0, TAU, 28, col, 3 * s)
			c.draw_line(m + Vector2(-5, 0) * s, m + Vector2(-1, 5) * s, col, 3 * s)
			c.draw_line(m + Vector2(-1, 5) * s, m + Vector2(6, -5) * s, col, 3 * s)
		"suppress", "blessing", "ironbark":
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
		"tranquility":
			for k in 3:
				c.draw_arc(m, (6 + k * 5) * s, k, k + TAU * 0.75, 24, col, 2.5 * s)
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
