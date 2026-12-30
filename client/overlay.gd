extends Control
## Text and the flight map on top of the 3D view, and the mouse for its camera.

const INK := Color("1b2529")
const SOFT := Color("4a5a60")
const MARK := Color("b02a14")
const PANEL := 460.0
const ROW := 84.0
const MAP_TOP := 104.0
const TRACK_LEFT := 96.0
const TRACK_RIGHT := 420.0

var state: Node
var range_3d: Node3D
var _pressed_at := Vector2.ZERO
var _selected := -1


func _text(pos: Vector2, text: String, font_size := 15, color := INK) -> void:
	draw_string(get_theme_default_font(), pos, text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, color)


func _draw() -> void:
	if state.problem != "":
		draw_rect(Rect2(Vector2.ZERO, size), Color("dfe5e4"))
		draw_multiline_string(get_theme_default_font(), Vector2(24, 50), state.problem,
			HORIZONTAL_ALIGNMENT_LEFT, size.x - 48, 18, -1, MARK)
		return
	if state.blocks.is_empty():
		return
	var one: bool = state.blocks.size() == 1
	draw_rect(Rect2(0, 0, size.x, 76) if one else Rect2(0, 0, PANEL, size.y), Color("f1f5f4", 0.88))
	if one:
		_draw_one(state.blocks[0])
		return
	_text(Vector2(24, 38), "AK-103, one shot per second", 24)
	_text(Vector2(24, 76), "%.2f s" % state.time, 24)
	if state.slow:
		_text(Vector2(126, 75), "slow motion", 17, MARK)
	elif not state.awake and not state.hits.is_empty():
		_text(Vector2(126, 75), "finished, click a shot to look closer", 17, SOFT)
	for i in state.blocks.size():
		_draw_row(state.blocks[i], i, MAP_TOP + ROW * (i + 0.5))


func _draw_one(b: Dictionary) -> void:
	_text(Vector2(24, 34), "AK-103 into %d cm of ballistic gel" % roundi(b.thickness * 100), 24)
	var line := "%.2f ms" % (state.time * 1000.0)
	if not b.bullet.is_empty():
		if b.bullet.flight == "flying":
			line += "     bullet %d m/s, %d J" % [roundi(b.bullet.speed), roundi(b.bullet.energy)]
		else:
			line += "     the gel is still moving" if state.awake else "     finished"
	_text(Vector2(24, 60), line, 17, SOFT)


func _draw_row(b: Dictionary, id: int, middle: float) -> void:
	if id == _selected:
		draw_rect(Rect2(10, middle - ROW / 2 + 3, PANEL - 20, ROW - 6), Color("e6b35a", 0.45))
	var y := middle - 16
	var per_metre: float = (TRACK_RIGHT - TRACK_LEFT) / state.blocks[0].distance
	var start: float = TRACK_RIGHT - b.distance * per_metre
	_text(Vector2(24, y + 6), state.distance_name(b), 18)
	draw_line(Vector2(start, y), Vector2(TRACK_RIGHT, y), Color(SOFT, 0.4), 1.5)
	draw_rect(Rect2(start - 3, y - 5, 3, 10), SOFT)
	draw_rect(Rect2(TRACK_RIGHT, y - 8, 16, 16), Color("e6b35a"))
	var fired: Dictionary = state.find(b, "fired")
	if fired.is_empty():
		return
	var left := Vector2(TRACK_LEFT, middle + 10)
	var hit: Dictionary = state.find(b, "entered_block")
	if hit.is_empty():
		var spot := Vector2(TRACK_RIGHT + b.bullet.x * per_metre, y) if not b.bullet.is_empty() else Vector2(start, y)
		draw_line(Vector2(start, y), spot, MARK, 2.0)
		draw_circle(spot, 5, MARK)
		_text(left, "flying, %d m/s" % roundi(b.bullet.get("speed", fired.speed)), 15, MARK)
		return
	draw_line(Vector2(start, y), Vector2(TRACK_RIGHT, y), MARK, 2.0)
	_text(left, "Hit %d of %d after %s in the air" % [state.hits.find(id) + 1, state.blocks.size(),
		state.short_time(hit.time - fired.time)])
	var line := "in %d m/s, %d J" % [roundi(hit.speed), roundi(hit.energy)]
	var out: Dictionary = state.find(b, "left_block")
	var stop: Dictionary = state.find(b, "stopped_in_block")
	if not out.is_empty():
		line += "    out %d m/s, %d J" % [roundi(out.speed), roundi(out.energy)]
	elif not stop.is_empty():
		line += "    stops at %d cm" % roundi(stop.depth * 100)
	_text(left + Vector2(0, 20), line, 15, SOFT)


func _row_at(pos: Vector2) -> int:
	var row := floori((pos.y - MAP_TOP) / ROW)
	return row if state.blocks.size() > 1 and pos.x < PANEL and row >= 0 and row < state.blocks.size() else -1


func select(row: int) -> void:
	_selected = row
	range_3d.look_at_lane(row)
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		if _row_at(_pressed_at) < 0:
			range_3d.turn(event.relative)
	elif event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				range_3d.zoom(0.9)
			MOUSE_BUTTON_WHEEL_DOWN:
				range_3d.zoom(1.1)
			MOUSE_BUTTON_LEFT:
				_pressed_at = event.position
				var row := _row_at(event.position)
				if row >= 0:
					select(-1 if row == _selected else row)
				elif event.double_click:
					select(-1)
