extends VBoxContainer
## The report after the game. The simulation plays every decision again with
## other choices and sends how each would have ended; this only writes it down.

const Calls := preload("res://ships/calls.gd")
const Helm := preload("res://ships/helm.gd")
const GOOD := Color("8fe388")
const BAD := Color("ffb347")
## A difference this small is luck, not a better choice.
const LUCK := 1

var _names := {}
var _moments := []
## Orders of the captain, in words.
var _steered := []
var _safe := 0
var _done := 0
var _total := 0
## What the three laws did, in words.
var laws := []
var _crew := Label.new()
var _head := Label.new()
var _list := VBoxContainer.new()
var _scroll := ScrollContainer.new()


func _init() -> void:
	add_theme_constant_override("separation", 6)
	for l in [_crew, _head]:
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		l.custom_minimum_size.x = 900
		l.add_theme_font_size_override("font_size", 14)
		add_child(l)
	_scroll.custom_minimum_size = Vector2(900, 0)
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_list.add_theme_constant_override("separation", 5)
	_scroll.add_child(_list)
	add_child(_scroll)


func forget() -> void:
	_moments.clear()
	_steered.clear()
	laws.clear()
	_done = 0
	_total = 0
	_crew.text = ""
	_write()


func real(safe: int) -> void:
	_safe = safe
	_write()


func finished() -> bool:
	return _done >= 3 or _moments.is_empty()


func crew(w: PackedStringArray) -> void:
	var how := ["without air", "in a blast", "burnt", "crushed", "sucked out", "hit by shots and splinters", "drowned", "electric shock"]
	var died: Array[String] = []
	for i in how.size():
		if int(w[i + 1]) > 0:
			died.append("%s %s" % [w[i + 1], how[i]])
	if int(w[18]) > 0:
		died.append("%s bled to death" % w[18])
	var did: Array[String] = []
	var things := ["lost their head", "stupid things done in panic", "holes covered by the crew", "fires put out by the crew", "people carried to safety", "plugs and plates blown off again", "doors turned by hand", "attempts that failed", "died while trying to help"]
	for i in things.size():
		if int(w[i + 9]) > 0:
			did.append("%s %s" % [w[i + 9], things[i]])
	for i in 3:
		if int(w[i + 19]) > 0:
			did.append("%s %s" % [w[i + 19], ["wounds dressed", "wounded brought to a bed", "people still pressing on a wound"][i]])
	var stopped: int = laws.filter(func(l): return l[0]).size()
	if not laws.is_empty():
		did.append("the laws stopped %d of your orders or answers and gave %d by themselves" % [stopped, laws.size() - stopped])
	_crew.text = ("Died: " + ", ".join(died) + "\n" if not died.is_empty() else "Nobody died.\n") + ("Crew: " + ", ".join(did) if not did.is_empty() else "")


func moment(w: PackedStringArray, names: Dictionary) -> void:
	_names = names
	var given := PackedFloat32Array() if w[7] == "-" else Marshalls.base64_to_raw(w[7]).to_float32_array()
	var place := String(names.get(int(w[4]), "ship")).capitalize()
	_moments.append({at = float(w[2]), ask = "" if w[3] == "own" else Calls.question(w[3], place, int(w[5]), int(w[6])), given = given, tried = []})
	_write()


## An order of a captain, and the best one by the computer's estimate at that moment.
func captain(w: PackedStringArray) -> void:
	var given := float(w[3])
	var best := float(w[5])
	var line := "%.1f s   Captain: \"%s\"." % [float(w[1]), Helm.said(int(w[2]))]
	var bad := given > best + 0.25 and given >= 1.0
	if bad:
		line += " %s: \"%s\"." % ["That would hit. This would have missed" if best < 1.0 else "This would have done less harm", Helm.said(int(w[4]))]
	elif given < 1.0:
		line += " Good: it should just miss."
	else:
		line += " It would hit anyway; nothing was much better."
	_steered.append([line, BAD if bad else GOOD if given < 1.0 else Color("c3ccd3")])
	_write()


func tried(w: PackedStringArray, orders: PackedFloat32Array) -> void:
	_moments[int(w[1])].tried.append({orders = orders, safe = int(w[3]) + int(w[4]), lost = int(w[5])})
	_done = int(w[6])
	_total = int(w[7])
	_write()


func text() -> String:
	var out := "\n" + _crew.text + "\n" + _head.text
	for s in _steered:
		out += "\n" + s[0]
	for m in _moments:
		out += "\n" + _judge(m)[0]
	return out


## What to say about one decision, and in which colour.
func _judge(m: Dictionary) -> Array:
	var line := "%.1f s   " % m.at
	line += m.ask if m.ask != "" else "Your own order."
	line += "\n          You: %s." % (Calls.words(m.given, _names) if not m.given.is_empty() else "nothing")
	if m.tried.is_empty():
		return [line + " Still being worked out.", Color.WHITE]
	var best: Dictionary = m.tried[0]
	for t in m.tried:
		if t.safe > best.safe:
			best = t
	var paint := GOOD
	if best.safe > _safe + LUCK:
		line += "  Better: %s. %d more people safe." % [Calls.words(best.orders, _names) if not best.orders.is_empty() else "nothing", best.safe - _safe]
		paint = BAD
	else:
		var worst: Dictionary = m.tried[0]
		for t in m.tried:
			if t.safe < worst.safe:
				worst = t
		if worst.safe < _safe - LUCK:
			line += "  Best choice. With \"%s\" %d fewer would be safe." % [Calls.words(worst.orders, _names) if not worst.orders.is_empty() else "nothing", _safe - worst.safe]
		else:
			line += "  Made no difference: nothing that was tried would have saved more."
			paint = Color("c3ccd3")
	return [line, paint]


func _write() -> void:
	var mistakes := 0
	var most := 0
	for c in _list.get_children():
		_list.remove_child(c)
		c.queue_free()
	for m in _steered.map(func(s): return {said = s, tried = []}) + _moments:
		var said: Array = m.said if m.has("said") else _judge(m)
		var label := Label.new()
		label.text = said[0]
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.custom_minimum_size.x = 880
		label.add_theme_font_size_override("font_size", 14)
		label.add_theme_color_override("font_color", said[1])
		_list.add_child(label)
		var gain := 0
		for t in m.tried:
			gain = maxi(gain, t.safe - _safe)
		if gain > LUCK:
			mistakes += 1
			most = maxi(most, gain)
	_head.text = ""
	if not _moments.is_empty():
		_head.text = "Your %d decisions, each played again with other choices" % _moments.size()
		if _done < _total or _total == 0:
			_head.text += " (%d of %s done)" % [_done, str(_total) if _total > 0 else "?"]
		_head.text += ".\n" + ("%d could have been better. The biggest one cost %s." % [mistakes, Calls.people(most)] if mistakes > 0 else "No better choice found so far." if _done < _total or _total == 0 else "None of the other choices would have saved more people.")
	_scroll.custom_minimum_size.y = minf(_moments.size() * 48.0 + _steered.size() * 26.0, 225.0)
	_scroll.visible = not (_moments.is_empty() and _steered.is_empty())
