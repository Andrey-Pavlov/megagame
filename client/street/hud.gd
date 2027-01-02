extends Control
## Crosshair, readings and help.

const HELP := """W A S D  walk      Shift  run      C  crouch      Space  jump, climb
Left mouse  fire      Right mouse  aim      X  automatic / single shots
4  AK-103      5  KRISS Vector      6  endless laser, sets fire      7  Barrett .50      8  sniper rifle      9  pistol
G  throw a grenade      Sniper rifle: let go of the left mouse button to work the bolt
B  change bullets: hard / soft hollow point
Q  slow motion on / off      Mouse wheel  how slow
F  debug lines      V  follow my bullets in slow motion
1  nearby (12 m)      2  100 m      3  200 m
T  fire on / off      Y  smoke and dust on / off      O  new / old physics      0  sound: simple / past real walls / the same for headphones
R  repair everything      L  picture quality      H  hide this help      Esc  free the mouse, again: menu"""

const BATTLE_HELP := """W A S D  walk      Shift  run      C  crouch, or from lying to your knees      Ctrl  lie down
Left mouse  fire      Right mouse  aim      X  automatic / single shots
R  reload, clear a jam      B  other bullets: hard / hollow point      1  rifle      2  pistol
4  AK-103      5  KRISS Vector      6  endless laser      7  Barrett .50      8  sniper rifle: let go of the left mouse button to work the bolt      U  take a weapon      K  kick
G  hold: aim a grenade, let go: throw. Left mouse: cook it. Right mouse: put it away (not once it is cooked). At a live one: throw it back
Cover works by itself near walls: aim to lean out, fire without aiming to shoot blindly.      E  run to the cover you look at
Space  jump, climb over what is ahead, or with A, S or D: dodge
Z  hold: stop bleeding, yours or a friend's, also while the friend walks to cover      P  heal yourself completely
Q  slow motion      V  follow my bullets      Mouse wheel  how slow      M  danger sense
N  new battle      J  light, medium or heavy gear      I  who speaks English or Russian      L  picture quality
T  fire      Y  smoke      O  new / old physics      0  sound      H  hide this      Esc  free the mouse, again: menu"""

var help := HELP
var aim := Vector2.ZERO
var info := ""
var shot := ""
var banner := ""
var problem := ""
## Fades from 1 to 0 after the player was hit.
var hurt := 0.0
var hurt_text := ""
var show_help := true

var _left: Label
var _right: Label
var _help: Label
var _banner: Label


func _ready() -> void:
	_left = _label(PRESET_TOP_LEFT, Vector2(18, 14), HORIZONTAL_ALIGNMENT_LEFT)
	_right = _label(PRESET_TOP_RIGHT, Vector2(-18, 14), HORIZONTAL_ALIGNMENT_RIGHT)
	_right.grow_horizontal = GROW_DIRECTION_BEGIN
	_help = _label(PRESET_BOTTOM_LEFT, Vector2(18, -14), HORIZONTAL_ALIGNMENT_LEFT)
	_help.grow_vertical = GROW_DIRECTION_BEGIN
	_banner = _label(PRESET_CENTER_TOP, Vector2(0, 14), HORIZONTAL_ALIGNMENT_CENTER)
	_banner.grow_horizontal = GROW_DIRECTION_BOTH
	_banner.add_theme_font_size_override("font_size", 24)


func _label(preset: int, offset: Vector2, side: int) -> Label:
	var l := Label.new()
	l.horizontal_alignment = side
	l.add_theme_font_size_override("font_size", 17)
	l.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.75))
	l.add_theme_constant_override("outline_size", 6)
	add_child(l)
	l.set_anchors_and_offsets_preset(preset)
	l.position += offset
	return l


func _process(delta: float) -> void:
	hurt = maxf(hurt - delta * 0.5, 0.0)
	_left.text = info
	_right.text = shot
	_help.text = help if show_help else "H  help"
	_banner.text = problem if problem else (hurt_text if hurt > 0.0 else banner)
	queue_redraw()


func _draw() -> void:
	if hurt > 0.0:
		draw_rect(Rect2(Vector2.ZERO, size), Color(0.8, 0.05, 0.02, 0.35 * hurt))
	if aim == Vector2.ZERO:
		return
	for c in [[Color(0, 0, 0, 0.7), 4.0], [Color.WHITE, 2.0]]:
		draw_circle(aim, c[1] * 0.8, c[0])
		for way in [Vector2.LEFT, Vector2.RIGHT, Vector2.DOWN]:
			draw_line(aim + way * 8, aim + way * 17, c[0], c[1])
