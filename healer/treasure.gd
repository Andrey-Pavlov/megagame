extends RefCounted
## Draws loot: the reveal after a fight, and the gear screen. `m` is main.gd, which has the drawing helpers.

const Loot := preload("res://loot.gd")
const Sets := preload("res://sets.gd")
const Icons := preload("res://icons.gd")

var m
var loot: Loot
var got := {}          ## What the last fight gave, see Loot.reward.
var age := 0.0         ## Seconds since then.
var heard := 0         ## Cards whose sound was played.
var picked = null      ## Item or relic id that the gear screen describes.


func _init(main, l: Loot) -> void:
	m = main
	loot = l


func show(g: Dictionary) -> void:
	got = g
	age = 0.0
	heard = 0


func opens(i: int) -> float:
	return 0.7 + i * 0.75


func done() -> bool:
	return got.is_empty() or age > opens(got.drops.size() - 1) + 0.3


func hurry() -> void:
	age = maxf(age, opens(got.drops.size()))


func tick(dt: float) -> void:
	if got.is_empty():
		return
	age += dt
	while heard < got.drops.size() and age >= opens(heard):
		var d: Dictionary = got.drops[heard]
		heard += 1
		if d.has("relic") or d.has("piece"):
			m.sounds.play("legend")
			m.shake = 9.0
		else:
			m.sounds.play(["loot", "loot_rare", "loot_epic"][d.item.rarity])


func color_of(d: Dictionary) -> Color:
	return Loot.RELIC_COLOR if d.has("relic") else Sets.COLOR if d.has("piece") else Loot.item_color(d.item)


## The cards of the last fight, in the middle of this space.
func reveal(x: float, w: float, y: float) -> void:
	if got.is_empty():
		return
	var n: int = got.drops.size()
	for i in n:
		_card(got.drops[i], i, Rect2(x + (w - n * 226 + 16) / 2 + i * 226, y, 210, 176))
	if n == 0:
		m._middle(y + 60, "" if m.sim.rounds else "No item this time. Bosses always drop one.", 17, m.DIM, x, w)
	var who: String = m.sim.class_id
	var now := loot.level_of(who)
	var line := "+%d dust   +%d seals" % [got.dust, got.seals]
	if m.sim.rounds:
		line = "" if got.drops else "No items in this pot"
	if got.scrapped:
		line += "   (your bag was full, the weakest went to dust)"
	m._middle(y + 204, line, 15, Color("d9c58a"), x, w)
	xp_bar(Rect2(x + w / 2 - 170, y + 218, 340, 12), who, minf(1, age / 1.2))
	m._middle(y + 250, ("Level up! %s is level %d: +0.5%% healing" if now > got.level else "%s, level %d") % [m.sim.healer.NAME, now], 15, m.GOLD if now > got.level else m.DIM, x, w)


func xp_bar(r: Rect2, who: String, part := 1.0) -> void:
	var n := loot.level_of(who)
	var from := Loot.xp_at(n)
	var fill := 1.0 if n >= 20 else clampf(float(loot.xp.get(who, 0) - from) / (Loot.xp_at(n + 1) - from), 0, 1)
	m.draw_rect(r, Color("2b2e38"))
	m.draw_rect(Rect2(r.position, Vector2(r.size.x * fill * part, r.size.y)), m.COACH)


func _card(d: Dictionary, i: int, r: Rect2) -> void:
	var t := age - opens(i)
	var c := color_of(d)
	if t < 0:
		# Still face down. The edge already gives a hint just before it turns.
		var hint := clampf(1 + t * 2.5, 0, 1)
		r = r.grow(sin(age * 40) * 2 * hint)
		m.draw_rect(r.grow(3), Color("3a3d49").lerp(c, hint))
		m.draw_rect(r, Color("1d2029"))
		m._middle(r.get_center().y + 16, "?", 48, Color("5a5e6c").lerp(c, hint), r.position.x, r.size.x)
		return
	var open := clampf(t / 0.22, 0.02, 1)
	var wide := r.size.x * open
	r = Rect2(r.get_center().x - wide / 2, r.position.y, wide, r.size.y)
	var glow := 0.0 if c == Loot.RARITY_COLORS[0] else 1.0
	if glow:
		var strong := (0.07 if d.has("item") else 0.13) * (1.0 + 2.5 * maxf(0, 1 - t))
		for k in 7:
			m.draw_rect(r.grow(5 + k * 5), Color(c, strong * (1 - k / 7.0)))
		if not d.has("item"):
			var mid := r.get_center()
			for k in 14:
				var a: float = k * TAU / 14 + m.clock * 0.35
				m.draw_colored_polygon(PackedVector2Array([mid, mid + Vector2.from_angle(a) * 190, mid + Vector2.from_angle(a + 0.16) * 190]), Color(c, 0.09))
	m.draw_rect(r.grow(3), c)
	m.draw_rect(r, m.PANEL.lerp(c, 0.10 + 0.5 * maxf(0, 0.4 - t)))
	if open < 1:
		return
	if d.has("relic"):
		_relic_card(d.relic, r)
	elif d.has("piece"):
		_piece_card(d, r)
	else:
		_item_card(d.item, r)


func _relic_card(id: String, r: Rect2) -> void:
	var x: Dictionary = Loot.RELICS[id]
	m._middle(r.position.y + 20, "LEGENDARY RELIC", 13, Loot.RELIC_COLOR, r.position.x, r.size.x)
	Icons.draw(m, x.icon, Rect2(r.position + Vector2(10, 30), Vector2(40, 40)))
	_wrap(x.name, Rect2(r.position + Vector2(58, 46), Vector2(146, 40)), 16, Loot.RELIC_COLOR)
	_wrap(x.text, Rect2(r.position + Vector2(10, 90), Vector2(190, 60)), 13, m.INK)
	var who: String = m.sim.class_id
	m._middle(r.end.y - 9, "You carry it now" if loot.relic_of(who) == id else "For your " + m.Sim.HEALERS[x.who].NAME if x.who not in ["", who] else "Choose it under Gear", 13, m.COACH, r.position.x, r.size.x)


func _piece_card(d: Dictionary, r: Rect2) -> void:
	var set: Dictionary = Sets.SETS[d.who]
	var have := loot.found(d.who).size()
	m._middle(r.position.y + 20, "SET PIECE, %d OF 3" % have, 13, Sets.COLOR, r.position.x, r.size.x)
	glyph(d.piece, Rect2(r.position + Vector2(10, 30), Vector2(40, 40)), Sets.COLOR)
	_wrap(set.names[Loot.SLOTS.find(d.piece)], Rect2(r.position + Vector2(58, 46), Vector2(146, 40)), 16, Sets.COLOR)
	_wrap("+2% healing. Find one more piece to change how you play." if have == 1 else m._numbers((set.two if have == 2 else set.three)[0]), Rect2(r.position + Vector2(10, 90), Vector2(190, 60)), 13, m.INK)
	m._middle(r.end.y - 9, "You wear it now", 13, m.COACH, r.position.x, r.size.x)


## The set of the class at the bottom of the gear screen: what you have, where the rest is, what it does.
func _class_set(who: String) -> void:
	var set: Dictionary = Sets.SETS[who]
	var have := loot.found(who)
	m._text(Vector2(92, 624), "%s, the set of your %s: %d of 3" % [set.name, m.Sim.HEALERS[who].NAME, have.size()], 16, Sets.COLOR)
	for i in 3:
		var r := Rect2(92 + i * 138, 634, 130, 66)
		var on: bool = Loot.SLOTS[i] in have
		m.draw_rect(r.grow(2), Sets.COLOR if on else Color("2b2e38"))
		m.draw_rect(r, m.PANEL)
		glyph(Loot.SLOTS[i], Rect2(r.position + Vector2(6, 8), Vector2(30, 30)), Sets.COLOR if on else Color("555965"))
		_wrap(set.names[i], Rect2(r.position + Vector2(42, 20), Vector2(86, 36)), 12, m.INK if on else m.DIM)
		m._text(r.position + Vector2(6, 60), "You wear it" if on else m.Sim.DUNGEONS[set.from[i]].name, 12, m.COACH if on else m.DIM)
	var rows := [[1, "Each piece: +2% healing and shields, only for this class."], [2, set.two[0]], [3, set.three[0]]]
	for i in 3:
		var on: bool = have.size() >= rows[i][0]
		m._text(Vector2(516, 648 + i * 23), "%d" % rows[i][0], 16, Sets.COLOR if on else m.DIM)
		m._text(Vector2(534, 648 + i * 23), _plain(rows[i][1]), 15, m.INK if on else m.DIM)


## Numbers in {braces} without a fight to scale them.
func _plain(text: String) -> String:
	return text.replace("{", "").replace("}", "")


func _item_card(item: Dictionary, r: Rect2) -> void:
	glyph(item.slot, Rect2(r.position + Vector2(10, 10), Vector2(40, 40)), Loot.item_color(item))
	_wrap(item.name, Rect2(r.position + Vector2(58, 26), Vector2(146, 40)), 15, Loot.item_color(item))
	m._text(r.position + Vector2(10, 74), "%s, level %d, score %d" % [Loot.RARITY[item.rarity], item.level, Loot.item_score(item)], 13, m.DIM)
	m._text(r.position + Vector2(10, 94), Loot.item_text(item), 14)
	if item.fx:
		_wrap(Loot.FX[item.fx].text, Rect2(r.position + Vector2(10, 112), Vector2(194, 34)), 12, Color("d9b6ff"))
	if is_same(loot.worn.get(item.slot), item):
		m._middle(r.end.y - 9, "You wear it", 14, m.COACH, r.position.x, r.size.x)
	elif loot._find(item) < 0:
		m._middle(r.end.y - 9, "Now dust", 14, m.DIM, r.position.x, r.size.x)
	else:
		var more := Loot.item_score(item) - _worn_score(item.slot)
		m._button(Rect2(r.position.x + 8, r.end.y - 32, r.size.x - 16, 26), "Wear it  (%+d)" % more, _wear.bind(item), more > 0)


func _worn_score(slot: String) -> int:
	return Loot.item_score(loot.worn[slot]) if loot.worn.has(slot) else 0


func _wear(item: Dictionary) -> void:
	loot.wear(item)
	m.sounds.play("shield")
	m.changed_gear()


func _wrap(text: String, r: Rect2, size: int, color: Color) -> void:
	m.draw_multiline_string(m.font, r.position, text, HORIZONTAL_ALIGNMENT_LEFT, r.size.x, size, -1, color)


## A staff, a robe or a ring.
func glyph(slot: String, r: Rect2, c: Color) -> void:
	m.draw_rect(r, c.darkened(0.72))
	var o := r.get_center()
	var s := r.size.x / 40
	match slot:
		"staff":
			m.draw_line(o + Vector2(-10, 14) * s, o + Vector2(7, -7) * s, c.darkened(0.2), 4 * s, true)
			m.draw_circle(o + Vector2(9, -9) * s, 6.5 * s, c)
			m.draw_circle(o + Vector2(7.5, -11) * s, 2 * s, Color(1, 1, 1, 0.7))
		"robe":
			var p := PackedVector2Array()
			for v in [[-5, -14], [5, -14], [14, -7], [10, -1], [7, -3], [11, 15], [-11, 15], [-7, -3], [-10, -1], [-14, -7]]:
				p.append(o + Vector2(v[0], v[1]) * s)
			m.draw_colored_polygon(p, c)
			m.draw_line(o + Vector2(0, -12) * s, o + Vector2(0, 15) * s, c.darkened(0.4), 2 * s)
			m.draw_line(o + Vector2(-8, 3) * s, o + Vector2(8, 3) * s, c.darkened(0.4), 2 * s)
		"ring":
			m.draw_arc(o + Vector2(0, 4) * s, 9 * s, 0, TAU, 30, c.darkened(0.15), 4 * s, true)
			m.draw_colored_polygon(PackedVector2Array([o + Vector2(-6, -9) * s, o + Vector2(0, -15) * s, o + Vector2(6, -9) * s, o + Vector2(0, -2) * s]), c.lightened(0.3))


# --- The gear screen ---

func screen() -> void:
	var who: String = m.class_id
	m._text(Vector2(90, 62), "Gear", 38)
	m._text(Vector2(200, 60), "Gear score %d" % loot.score(), 24, m.GOLD)
	m._text(Vector2(430, 60), "%d dust      %d seals" % [loot.dust, loot.seals], 20, Color("d9c58a"))
	m._button(Rect2(1030, 32, 160, 42), "Back  (Esc)", m.close_gear, true)
	var look = null
	m._text(Vector2(92, 104), "You wear. All classes share these.", 15, m.DIM)
	for i in 3:
		var slot: String = Loot.SLOTS[i]
		var r := Rect2(92, 116 + i * 82, 300, 72)
		var item = loot.worn.get(slot)
		_tile(r, item and is_same(picked, item), Loot.item_color(item) if item else Color("2b2e38"))
		glyph(slot, Rect2(r.position + Vector2(10, 12), Vector2(48, 48)), Loot.item_color(item) if item else Color("555965"))
		if item == null:
			m._text(r.position + Vector2(70, 42), "No %s yet" % slot, 16, m.DIM)
			continue
		m._text(r.position + Vector2(70, 28), item.name, 15 if item.name.length() < 24 else 13, Loot.item_color(item))
		m._text(r.position + Vector2(70, 50), "Level %d    score %d" % [item.level, Loot.item_score(item)], 14, m.DIM)
		if r.has_point(m.mouse):
			look = item
		m.clicks.append([r, func(): picked = item])
	m._text(Vector2(422, 104), "Your bag, %d of %d" % [loot.bag.size(), Loot.BAG], 15, m.DIM)
	for i in Loot.BAG:
		var r := Rect2(422 + (i % 6) * 62, 116 + (i / 6) * 62, 54, 54)
		if i >= loot.bag.size():
			m.draw_rect(r, Color("15171d"))
			continue
		var item: Dictionary = loot.bag[i]
		_tile(r, is_same(picked, item), Loot.item_color(item))
		glyph(item.slot, r.grow(-3), Loot.item_color(item))
		m._text(r.position + Vector2(4, 50), str(item.level), 13)
		if Loot.item_score(item) > _worn_score(item.slot):
			m.draw_colored_polygon(PackedVector2Array([r.position + Vector2(38, 16), r.position + Vector2(50, 16), r.position + Vector2(44, 5)]), m.COACH)
		if r.has_point(m.mouse):
			look = item
		m.clicks.append([r, func(): picked = item])
	var weak := _weaker()
	if weak:
		var sum := 0
		for i in weak:
			sum += Loot.worth(i)
		m._button(Rect2(422, 312, 364, 38), "Turn %d weaker item%s into %d dust" % [weak.size(), "" if weak.size() == 1 else "s", sum], _scrap_weaker)
	m._text(Vector2(92, 396), "Relics, %d of %d found. Each class carries one; click to choose it for your %s." % [loot.relics.size(), Loot.RELICS.size(), m.Sim.HEALERS[who].NAME], 15, m.DIM)
	var ids := Loot.RELICS.keys()
	for i in ids.size():
		var id: String = ids[i]
		var x: Dictionary = Loot.RELICS[id]
		var r := Rect2(92 + (i % 12) * 92, 410 + (i / 12) * 96, 84, 86)
		var have: bool = id in loot.relics
		var mine: bool = x.who in ["", who]
		var on := loot.relic_of(who) == id
		_tile(r, on, Loot.RELIC_COLOR if have and mine else Loot.RELIC_COLOR.darkened(0.55) if have else Color("23262f"))
		Icons.draw(m, x.icon, Rect2(r.position + Vector2(21, 8), Vector2(41, 41)))
		if not have:
			m.draw_rect(Rect2(r.position + Vector2(20, 7), Vector2(43, 43)), Color(0.06, 0.065, 0.08, 0.86))
			m._middle(r.position.y + 38, "?", 26, Color("6a6e7c"), r.position.x, r.size.x)
		elif not mine:
			m.draw_rect(Rect2(r.position + Vector2(20, 7), Vector2(43, 43)), Color(0.06, 0.065, 0.08, 0.5))
		var whose: String = "Everyone" if x.who == "" else m.Sim.HEALERS[x.who].NAME
		m._middle(r.position.y + 67, whose if m.font.get_string_size(whose, 0, -1, 12).x < 80 else whose.split(" ")[-1], 12, m.GOLD if mine else m.DIM, r.position.x, r.size.x)
		m._middle(r.position.y + 81, "In use" if on else "", 12, m.COACH, r.position.x, r.size.x)
		if r.has_point(m.mouse):
			look = id
		m.clicks.append([r, _use.bind(id)])
	_class_set(who)
	_details(look if look != null else picked)


func _buy(id: String) -> void:
	m.sounds.play("legend" if loot.buy_relic(id, m.class_id) else "no")
	m.changed_gear()


func _tile(r: Rect2, on: bool, edge: Color) -> void:
	m.draw_rect(r.grow(4 if on else 2), m.GOLD if on else edge)
	m.draw_rect(r, m.PANEL.lightened(0.06 if r.has_point(m.mouse) else 0.0))


func _use(id: String) -> void:
	picked = id
	if loot.fits(id, m.class_id):
		loot.use_relic(id, m.class_id)
		m.sounds.play("power")
		m.changed_gear()


## Items in the bag that are no better than what you wear. Ones with an effect you have to throw away yourself.
func _weaker() -> Array:
	return loot.bag.filter(func(i): return i.fx == "" and Loot.item_score(i) <= _worn_score(i.slot))


func _scrap_weaker() -> void:
	for i in _weaker():
		loot.scrap(i)
	picked = null
	m.sounds.play("purify")
	m.changed_gear()


func _details(what) -> void:
	var r := Rect2(816, 116, 374, 248)
	m.draw_rect(r, m.PANEL)
	if what == null:
		_wrap("Point at something to see what it does. Click it to wear it, make it stronger or turn it into dust.\n\nDust makes the gear you like stronger, up to level %d. Clear a harder level to raise that.\n\nRelics come from bosses. Every boss without one raises the chance, now %d%%." % [loot.limit(), roundi(loot.relic_chance(m.rung) * 100)], Rect2(r.position + Vector2(16, 34), Vector2(342, 200)), 15, m.DIM)
		return
	var at := r.position + Vector2(16, 30)
	if what is String:
		var x: Dictionary = Loot.RELICS[what]
		var have: bool = what in loot.relics
		m._text(at, x.name, 20, Loot.RELIC_COLOR)
		m._text(at + Vector2(0, 24), "Relic for %s" % ("everyone" if x.who == "" else m.Sim.HEALERS[x.who].NAME), 14, m.DIM)
		_wrap(x.text, Rect2(at + Vector2(0, 54), Vector2(342, 90)), 17, m.INK)
		var say: String = "Not found yet." if not have else "You carry it. Click to put it away." if loot.relic_of(m.class_id) == what else "Click to carry it." if loot.fits(what, m.class_id) else "Choose that class in the menu to use it."
		if not have and x.get("epic", false):
			say = "Only in The Hollow Moon, from the last boss."
		elif not have and picked == what:
			var enough := loot.seals >= Loot.RELIC
			m._button(Rect2(at.x, r.end.y - 52, 342, 38), ("Get it for %d seals" if enough else "Needs %d seals") % Loot.RELIC, _buy.bind(what), enough)
			return
		elif not have:
			say = "Not found yet. Click to get it for seals."
		m._text(at + Vector2(0, 186), say, 15, m.COACH if have else m.DIM)
		return
	var item: Dictionary = what
	var on := is_same(loot.worn.get(item.slot), item)
	m._text(at, item.name, 18, Loot.item_color(item))
	m._text(at + Vector2(0, 24), "%s %s, level %d, score %d" % [Loot.RARITY[item.rarity], item.slot, item.level, Loot.item_score(item)], 14, m.DIM)
	m._text(at + Vector2(0, 52), Loot.item_text(item), 17)
	if item.fx:
		_wrap(Loot.FX[item.fx].text, Rect2(at + Vector2(0, 78), Vector2(342, 44)), 15, Color("d9b6ff"))
	if not on and loot.worn.has(item.slot):
		var old: Dictionary = loot.worn[item.slot]
		m._text(at + Vector2(0, 116), "You wear: %s%s" % [Loot.item_text(old), ", " + Loot.FX[old.fx].name if old.fx else ""], 14, m.DIM)
	if not is_same(picked, item):
		m._text(at + Vector2(0, 190), "Click it for more", 14, m.DIM)
		return
	var y := r.end.y - 88
	if item.level >= loot.limit():
		m._text(Vector2(at.x, y + 24), "As strong as it can be for now", 15, m.DIM)
	else:
		var enough := loot.dust >= Loot.price(item)
		m._button(Rect2(at.x, y, 342, 36), "Stronger for %d dust" % Loot.price(item) if enough else "Stronger: needs %d dust" % Loot.price(item), _upgrade.bind(item), enough)
	if not on:
		m._button(Rect2(at.x, y + 42, 166, 36), "Wear it", _wear.bind(item), true)
		m._button(Rect2(at.x + 176, y + 42, 166, 36), "Into %d dust" % Loot.worth(item), _scrap.bind(item))


func _upgrade(item: Dictionary) -> void:
	m.sounds.play("loot_rare" if loot.upgrade(item) else "no")
	m.changed_gear()


func _scrap(item: Dictionary) -> void:
	loot.scrap(item)
	picked = null
	m.sounds.play("purify")
	m.changed_gear()
