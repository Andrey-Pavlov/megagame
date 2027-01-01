extends RefCounted
## Spell pictures, drawn from simple shapes.

const COLORS := {
	shield = Color("f2d68a"), flash = Color("fff1b8"), penance = Color("ffd24a"), smite = Color("ff9d4a"),
	radiance = Color("ffe27a"), purify = Color("8fd8ff"), pain = Color("ff6a4a"), suppress = Color("9fb4ff"),
	evangelism = Color("ffc93c"), fiend = Color("b07aff"),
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
		"flash":
			_cross(c, m, 15 * s, 5 * s, col)
		"penance":
			for i in 3:
				var o := Vector2(-9 + i * 9, 6 - i * 6) * s
				c.draw_line(m + o + Vector2(-6, 8) * s, m + o + Vector2(6, -8) * s, col, 4 * s)
		"smite":
			c.draw_colored_polygon(_at(m, s, [3, -17, -10, 3, -1, 3, -4, 17, 10, -4, 1, -4]), col)
		"radiance":
			c.draw_circle(m, 7 * s, col)
			for i in 8:
				var d := Vector2.from_angle(i * TAU / 8)
				c.draw_line(m + d * 10 * s, m + d * 17 * s, col, 3 * s)
		"purify":
			c.draw_arc(m, 12 * s, 0, TAU, 28, col, 3 * s)
			c.draw_line(m + Vector2(-5, 0) * s, m + Vector2(-1, 5) * s, col, 3 * s)
			c.draw_line(m + Vector2(-1, 5) * s, m + Vector2(6, -5) * s, col, 3 * s)
		"pain":
			c.draw_colored_polygon(_at(m, s, [0, -17, 9, -2, 10, 8, 0, 16, -10, 8, -8, -3, -3, 1]), col)
			c.draw_circle(m + Vector2(0, 8) * s, 4 * s, Color("ffe0a0"))
		"suppress":
			c.draw_arc(m + Vector2(0, 5) * s, 15 * s, PI, TAU, 20, col, 5 * s)
			c.draw_circle(m + Vector2(0, 5) * s, 5 * s, col)
			c.draw_line(m + Vector2(-15, 9) * s, m + Vector2(15, 9) * s, col, 3 * s)
		"evangelism":
			c.draw_arc(m, 15 * s, 0, TAU, 28, col, 2 * s)
			_cross(c, m, 11 * s, 3 * s, col)
		"fiend":
			c.draw_colored_polygon(_at(m, s, [-14, -14, -6, -6, 6, -6, 14, -14, 12, 5, 0, 15, -12, 5]), col)
			c.draw_circle(m + Vector2(-5, 1) * s, 2.5 * s, Color.BLACK)
			c.draw_circle(m + Vector2(5, 1) * s, 2.5 * s, Color.BLACK)


static func _cross(c: CanvasItem, m: Vector2, a: float, w: float, col: Color) -> void:
	c.draw_rect(Rect2(m - Vector2(w, a), Vector2(w, a) * 2), col)
	c.draw_rect(Rect2(m - Vector2(a, w), Vector2(a, w) * 2), col)


static func _at(m: Vector2, s: float, n: Array) -> PackedVector2Array:
	var out := PackedVector2Array()
	for i in range(0, n.size(), 2):
		out.append(m + Vector2(n[i], n[i + 1]) * s)
	return out
