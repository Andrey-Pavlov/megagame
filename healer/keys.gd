extends RefCounted
## Which key casts which spell. Spells name a slot (their `key`); every slot means the same in all classes.
## Here the player can put another key or mouse button on a slot. `m` is main.gd.

const Icons := preload("res://icons.gd")
const SLOTS := {
	KEY_1: "Your everyday heal", KEY_2: "Your other heal", KEY_3: "What your class is about", KEY_4: "More of your class",
	KEY_5: "The whole party", KEY_Q: "Against purple magic", KEY_E: "Attack, or help in quiet moments",
	KEY_R: "Protect from a heavy hit", KEY_F: "Your big rescue", KEY_T: "A second big spell",
}
const TAKEN := [KEY_W, KEY_A, KEY_S, KEY_D, KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SPACE, KEY_ENTER, KEY_TAB, KEY_H, KEY_G, KEY_K,
	KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_F5, KEY_SHIFT, KEY_CTRL, KEY_ALT, KEY_META]
const MOUSE := 1 << 20   ## Added to the number of a mouse button. Shift and Ctrl use Godot's own marks.
const MODS := KEY_MASK_SHIFT | KEY_MASK_CTRL

var m
var mine := {}        ## slot -> code, only where it differs.
var waiting := 0      ## Slot that waits for its new key.
var say := ""


func _init(main) -> void:
	m = main


func code(slot: int) -> int:
	return mine.get(slot, slot)


## Which slot this event casts, 0 for none. Shift + a key without its own slot counts as the key alone.
func slot_of(e: InputEvent) -> int:
	var c := read(e)
	for want in [c, c & ~MODS]:
		for s in SLOTS:
			if c and code(s) == want:
				return s
	return 0


static func read(e: InputEvent) -> int:
	var c := 0
	if e is InputEventKey:
		# Where the key is, not what is printed on it, so AZERTY works too.
		c = e.physical_keycode if e.physical_keycode else e.keycode
	elif e is InputEventMouseButton:
		c = MOUSE + e.button_index
	if c and e.shift_pressed:
		c |= KEY_MASK_SHIFT
	if c and e.ctrl_pressed:
		c |= KEY_MASK_CTRL
	return c


## The new key for the waiting slot. A key of another slot is traded.
func take(c: int) -> bool:
	var plain := c & ~MODS
	if plain in TAKEN or plain == MOUSE + MOUSE_BUTTON_LEFT:
		say = "%s is used for something else" % label(plain)
		return false
	for s in SLOTS:
		if s != waiting and code(s) == c:
			mine[s] = code(waiting)
			say = "%s and %s traded places" % [label(c), label(mine[s])]
	mine[waiting] = c
	waiting = 0
	return true


func label(c: int, short := false) -> String:
	var front := ("S" if short else "Shift+") if c & KEY_MASK_SHIFT else ""
	front += ("C" if short else "Ctrl+") if c & KEY_MASK_CTRL else ""
	c &= ~MODS
	if c & MOUSE and c < MOUSE * 2:
		var b := c - MOUSE
		var names := {2: "Right mouse", 3: "Middle mouse", 4: "Wheel up", 5: "Wheel down", 8: "Mouse 4", 9: "Mouse 5"}
		var shorts := {2: "RM", 3: "MM", 4: "W+", 5: "W-", 8: "M4", 9: "M5"}
		return front + (shorts if short else names).get(b, ("M%d" if short else "Mouse %d") % b)
	var at := c if DisplayServer.get_name() == "headless" else int(DisplayServer.keyboard_get_keycode_from_physical(c))
	var t := OS.get_keycode_string(at if at else c)
	return front + (t.left(3) if short else t)


func of(slot: int, short := false) -> String:
	return label(code(slot), short)


## Texts are written with the normal keys, like "Flash Heal (2)". This puts in the real ones.
func text(t: String) -> String:
	if mine.is_empty() and of(KEY_Q) == "Q" and label(KEY_W) == "W":
		return t
	var re := RegEx.create_from_string("\\(([1-5QERFT])\\)|\\b([1-3])\\+([1-3])\\b|(?<=[Pp]ress )Q\\b|Keys 1, 2 and 3|W A S D")
	var out := ""
	var at := 0
	for hit in re.search_all(t):
		out += t.substr(at, hit.get_start() - at)
		at = hit.get_end()
		var s := hit.get_string()
		if s == "W A S D":
			out += " ".join([KEY_W, KEY_A, KEY_S, KEY_D].map(func(k): return label(k)))
		elif s.begins_with("Keys"):
			out += "Keys %s, %s and %s" % [of(KEY_1), of(KEY_2), of(KEY_3)]
		elif s == "Q":
			out += of(KEY_Q)
		elif hit.get_string(1):
			out += "(%s)" % of(OS.find_keycode_from_string(hit.get_string(1)))
		else:
			out += "%s+%s" % [of(OS.find_keycode_from_string(hit.get_string(2))), of(OS.find_keycode_from_string(hit.get_string(3)))]
	return out + t.substr(at)


func save(path: String) -> void:
	var f := ConfigFile.new()
	for s in mine:
		f.set_value("keys", OS.get_keycode_string(s), mine[s])
	f.save(path)


func load_from(path: String) -> void:
	var f := ConfigFile.new()
	if f.load(path) != OK or not f.has_section("keys"):
		return
	var used := []
	for k in f.get_section_keys("keys"):
		var s := int(OS.find_keycode_from_string(k))
		var c = f.get_value("keys", k)
		if SLOTS.has(s) and c is int and c & ~MODS not in TAKEN:
			mine[s] = c
	# Two slots on one key can only come from a damaged file.
	for s in SLOTS:
		if code(s) in used:
			mine = {}
			return
		used.append(code(s))


# --- The screen ---

func screen() -> void:
	var who: GDScript = m.sim.healer if m.sim else m.Sim.HEALERS[m.class_id]
	m._text(Vector2(90, 62), "Keys", 38)
	m._text(Vector2(210, 60), "The same kind of spell is on the same key in every class.", 17, m.DIM)
	m._button(Rect2(1030, 32, 160, 42), "Back  (Esc)", m.close_keys, true)
	m._text(Vector2(520, 104), "For your " + who.NAME, 15, m.DIM)
	var y := 114
	for s in SLOTS:
		var r := Rect2(92, y, 1098, 44)
		var on: bool = waiting == s
		m.draw_rect(r, m.PANEL.lightened(0.07 if on or r.has_point(m.mouse) else 0.0))
		var box := Rect2(98, y + 5, 150, 34)
		m.draw_rect(box, m.GOLD if on else Color("2b2e38"))
		m.draw_string(m.font, box.position + Vector2(0, 24), "Press a key" if on else of(s), HORIZONTAL_ALIGNMENT_CENTER, 150, 17, Color("1b1508") if on else m.GOLD if mine.get(s, s) != s else m.INK)
		m._text(Vector2(266, y + 28), SLOTS[s], 16)
		if s == KEY_Q and not who.SPELLS.any(func(x): return x.key == KEY_Q):
			m._text(Vector2(530, y + 28), text(who.CURE), 15, m.MAGIC.lightened(0.4))
		for sp in who.SPELLS:
			if sp.key == s:
				Icons.draw(m, who.DECK[[0, 3, 5][s - KEY_1]] if sp.id.begins_with("card") else sp.id, Rect2(530, y + 6, 32, 32))
				m._text(Vector2(576, y + 28), sp.name, 16, Color("ffdca0"))
				var id: String = who.DECK[[0, 3, 5][s - KEY_1]] if sp.id.begins_with("card") else sp.id
				if not sp.id.begins_with("card"):
					m._text(Vector2(800, y + 28), Icons.KIND_NAMES[Icons.kind(id)] + (", whole party" if id in Icons.PARTY else ""), 15, Icons.KIND_COLORS[Icons.kind(id)].lightened(0.25))
		m.clicks.append([r, func():
			waiting = s
			say = ""])
		y += 48
	m._middle(618, say if say else "Click a line, then press a key. Shift or Ctrl with a key works too, and so do the right, middle and side buttons of your mouse.", 15, m.COACH if say else Color("ffdca0"))
	m._middle(646, text("Always the same:  W A S D walk     Space start, or stop a cast     Tab next enemy     F1 to F5 choose a friend     Esc pause     H coach     G gear"), 15, m.DIM)
	m._middle(670, "Hold Alt with a spell to cast it on yourself.", 15, m.DIM)
	if not mine.is_empty():
		m._button(Rect2(540, 682, 200, 30), "All keys back", func():
			mine = {}
			waiting = 0
			say = ""
			m.save_keys())


## True when the event was for this screen.
func input(e: InputEvent) -> bool:
	if not e.is_pressed() or e.is_echo():
		return false
	if e is InputEventKey and read(e) & ~MODS == KEY_ESCAPE:
		if waiting:
			waiting = 0
		else:
			m.close_keys()
		return true
	if waiting == 0:
		if e is InputEventKey and read(e) == KEY_K:
			m.close_keys()
		return e is InputEventKey
	if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		return false
	if e is InputEventKey and read(e) & ~MODS in [KEY_SHIFT, KEY_CTRL, KEY_ALT, KEY_META]:
		return true   # Waits for the key that comes with it.
	if e is InputEventKey or e is InputEventMouseButton:
		if take(read(e)):
			m.save_keys()
		return true
	return false
