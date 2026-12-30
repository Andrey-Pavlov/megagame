extends Control
## Shows every room of a ship from the side, one row per deck, each deck split
## into left, middle and right. So the crew can see what is wrong.

const STEP := 4.6
const ROW := 5.0

var ship: Node3D
var title := ""


func _draw() -> void:
	if ship == null or ship.boxes.is_empty():
		return
	var font := get_theme_default_font()
	draw_string(font, Vector2(0, 13), title, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("dfe8ee"))
	for r in ship.boxes:
		var b: Array = ship.boxes[r]
		var lane := 0.0 if b[0].z < 4 else (2.0 if b[0].z > 6 else 1.0)
		var wide: float = b[1].z
		var tall: float = 3.0 if wide > 6 else 1.0
		if wide > 6:
			lane = 0.0
		var deck: float = 6.0 - b[0].y - b[1].y * 0.5
		var box := Rect2((b[0].x - b[1].x * 0.5) * STEP, 20 + deck * (ROW * 3 + 3) + lane * ROW,
			b[1].x * STEP - 1, (tall + (b[1].y - 1) * 3.6) * ROW - 1)
		draw_rect(box, colour(r))
		if ship.values.size() > r * 8 + 7 and ship.values[r * 8 + 5] < 0.5 and not ship.tanks[r]:
			draw_rect(Rect2(box.position, Vector2(box.size.x, 1)), Color(0, 0, 0, 0.8))


func colour(r: int) -> Color:
	if ship.values.size() <= r * 8 + 7:
		return Color("3f7fa0")
	var v: PackedFloat32Array = ship.values.slice(r * 8, r * 8 + 8)
	if v[3] > 1.0:
		return Color("ff7a1a")
	if ship.tanks[r]:
		var full := {"fuel": Color("d8a02a"), "water": Color("3a8fe0"), "oxygen": Color("8fe0c8")}
		var how: float = v[0] / 6.0 if ship.kinds[r] == "oxygen" else v[6]
		return Color("16202a").lerp(full.get(ship.kinds[r], Color.WHITE), clampf(how, 0.0, 1.0))
	if v[0] > 1.6:
		return Color("f2d24a")
	if v[2] > 340.0 and v[0] > 0.1:
		return Color("c0452a")
	return Color("10161d").lerp(Color("4aa3c8"), clampf(v[0], 0.0, 1.0))
