extends RefCounted
## What you know about the fights. A danger is explained here only after you lived through it, won or lost.
## The texts are LESSONS in dungeons.gd, what you know is `known` in loot.gd.

const Dungeons := preload("res://dungeons.gd")
## Experience for everything you meet for the first time, so that a wipe pays too.
const PAYS := 8
const FIGHTS := 12     ## Every dungeon but The Wager, which has no dangers of its own.

var m: Control         ## main.gd
var open := false
var fresh := []        ## What the last fight taught you.
var at := 0            ## The fight on the page, counted through all dungeons.


func _init(main: Control) -> void:
	m = main


func knows(what: String) -> bool:
	return what not in Dungeons.LESSONS or what in m.loot.known


## All dangers of a fight, in the order you usually meet them.
static func of(dungeon: int, pull: int) -> Array:
	return Dungeons.DUNGEONS[dungeon].fights[pull].learn


func missing(dungeon: int, pull: int) -> int:
	return of(dungeon, pull).filter(func(x): return not knows(x)).size()


func unread() -> int:
	return range(FIGHTS).reduce(func(sum, i): return sum + missing(i / 3, i % 3), 0)


## After a fight: writes down what was new, and opens the page when there is something to read.
func learn() -> void:
	fresh = m.sim.met.filter(func(x): return not knows(x))
	if fresh.is_empty():
		return
	m.loot.known.append_array(fresh)
	var who: String = m.sim.class_id
	m.loot.xp[who] = m.loot.xp.get(who, 0) + PAYS * fresh.size()
	show(here())
	m._save()


func here() -> int:
	return m.sim.where()[0] * 3 + m.sim.where()[1]


func show(page: int) -> void:
	at = posmod(page, FIGHTS)
	open = true


func close() -> void:
	open = false
	fresh = []


func input(e: InputEvent) -> bool:
	if not (e is InputEventKey and e.pressed and not e.echo):
		return false
	var k: int = e.physical_keycode if e.physical_keycode else e.keycode
	match k:
		KEY_SPACE, KEY_ENTER, KEY_ESCAPE, KEY_J:
			close()
		KEY_UP, KEY_W, KEY_LEFT:
			at = posmod(at - 1, FIGHTS)
		KEY_DOWN, KEY_S, KEY_RIGHT:
			at = posmod(at + 1, FIGHTS)
	return true


func screen() -> void:
	m.draw_rect(Rect2(0, 0, 1280, 720), Color("0d0e12"))
	m._text(Vector2(60, 66), "New in your journal" if fresh else "Journal", 36, m.GOLD)
	var line := "You learn by living through it. A wipe costs nothing."
	if fresh:
		line = "%s for the next try, and %d experience." % ["One thing you know now" if fresh.size() == 1 else "%d things you know now" % fresh.size(), PAYS * fresh.size()]
	m._text(Vector2(62, 96), line, 16, m.DIM)
	m._button(Rect2(1010, 36, 210, 44), "Go on  (Space)" if fresh else "Close  (Space)", close, true)
	var y := 112.0
	for i in FIGHTS:
		if i % 3 == 0:
			m._text(Vector2(62, y + 14), Dungeons.DUNGEONS[i / 3].name, 15, m.DIM)
			y += 21
		var all := of(i / 3, i % 3).size()
		var left := missing(i / 3, i % 3)
		var r := Rect2(60, y, 300, 36)
		m.draw_rect(r.grow(2), m.GOLD if i == at else Color("2b2e38"))
		m.draw_rect(r, m.PANEL.lightened(0.06 if i == at or r.has_point(m.mouse) else 0.0))
		# Names of fights you never saw would give away who waits there.
		m._text(r.position + Vector2(12, 24), _name(i), 16, m.INK if left < all else m.DIM)
		m._text(r.position + Vector2(0, 24), "%d of %d" % [all - left, all], 15, m.COACH if left == 0 else m.DIM, 288, HORIZONTAL_ALIGNMENT_RIGHT)
		m.clicks.append([r, func(): at = i])
		y += 42
	_page()


func _name(i: int) -> String:
	return Dungeons.DUNGEONS[i / 3].fights[i % 3].name


func _page() -> void:
	var x := 400.0
	m._text(Vector2(x, 150), _name(at), 24, m.GOLD)
	var y := 172.0
	for what in of(at / 3, at % 3):
		var l: Array = Dungeons.LESSONS[what]
		var r := Rect2(x, y, 820, 80)
		var new: bool = what in fresh
		if new:
			m.draw_rect(r.grow(2), m.GOLD)
		m.draw_rect(r, m.PANEL)
		if not knows(what):
			m.draw_rect(Rect2(r.position, Vector2(6, r.size.y)), Color("3a3d49"))
			m._text(r.position + Vector2(20, 47), "???", 20, m.DIM)
			m._text(r.position + Vector2(76, 46), "Not met yet.", 15, m.DIM)
		else:
			var c: Color = m.KINDS[l[0]]
			m.draw_rect(Rect2(r.position, Vector2(6, r.size.y)), c)
			m._text(r.position + Vector2(20, 23), what, 18, c.lightened(0.3))
			m._text(r.position + Vector2(0, 23), "New" if new else "", 15, m.GOLD, 808, HORIZONTAL_ALIGNMENT_RIGHT)
			m._text(r.position + Vector2(20, 46), l[1], 15)
			m._text(r.position + Vector2(20, 68), m.keys.text(answer(l[0])), 14, m.COACH)
		y += 88


## What the class you play has against this kind of danger.
func answer(kind: String) -> String:
	var who: String = m.sim.class_id if m.sim else m.class_id
	var h: GDScript = m.Sim.HEALERS[who]
	if kind == "magic":
		return h.CURE
	if kind not in ["tank", "all", "judge"]:
		return ""
	var names := []
	for id in h.ANSWER["heavy" if kind == "tank" else "all"]:
		for s in h.SPELLS:
			if s.id == id:
				names.append("%s (%s)" % [s.name, OS.get_keycode_string(s.key)])
	return "As %s:  %s" % [h.NAME, " or ".join(names)] if names else ""
