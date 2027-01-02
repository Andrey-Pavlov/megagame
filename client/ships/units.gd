extends SceneTree
## Small tests of the parts of the ship's picture, each on its own, without a game. They take a second:
## godot --headless --path client --script ships/units.gd

var _bad := 0
var _ship: Node3D
var _plan: Node3D
var _homes: PackedVector3Array


func _init() -> void:
	var begun := Time.get_ticks_msec()
	_build()
	for name_of in ["moments_arrive_whole", "the_plan_is_steady_while_the_ship_turns", "the_middle_stays_when_a_room_breaks_off", "doors_and_hatches_stand_in_their_walls",
			"pods_hang_outside", "damage_lies_in_the_wall_it_belongs_to", "torn_walls_side_by_side_are_one_hole", "small_holes_can_be_seen", "the_flow_runs_on", "wounded_are_counted_per_room", "the_report_names_wounds", "the_laws_speak", "the_card_says_what_the_crew_does"]:
		var wrong: String = call(name_of)
		print("UNIT %s %s%s" % ["ok" if wrong == "" else "FAILED", name_of.replace("_", " "), "" if wrong == "" else ": " + wrong])
		_bad += int(wrong != "")
	print("UNITS %s in %d ms" % ["ok" if _bad == 0 else "FAILED: %d" % _bad, Time.get_ticks_msec() - begun])
	_ship.free()
	_plan.free()
	quit(mini(_bad, 1))


## Three rooms, each 4 squares long, one deck high and 4 wide: two behind each other, one above and beside them.
func _build() -> void:
	_ship = preload("res://ships/vessel.gd").new()
	get_root().add_child(_ship)
	_ship.setup(Color.WHITE, Color.WHITE, false)
	var plates := PackedInt32Array()
	var looks := PackedInt32Array()
	for r in 3:
		var at: Vector3 = [Vector3(0, 0, 0), Vector3(4, 0, 0), Vector3(0, 1, 2)][r]
		_ship.names[r] = "room"
		_ship.kinds[r] = "plain"
		_ship.tanks[r] = false
		_ship.boxes[r] = [at + Vector3(2, 0.5, 2), Vector3(4, 1, 4)]
		for k in 8:
			_homes.append((at + Vector3(4 if k & 1 else 0, 1 if k & 2 else 0, 4 if k & 4 else 0)) * Vector3(2, 3, 2))
		for side in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6]]:
			for c in side:
				plates.append(r * 8 + c)
			looks.append_array([0, 0, r, -1])
	_ship.shape(plates, looks, _homes)
	_plan = preload("res://ships/inside.gd").new()
	get_root().add_child(_plan)
	_plan.setup(_ship)
	_plan.straight = 1.0
	_put(Transform3D.IDENTITY, 0.0)


## The real ship lies there, and its metal shivers a little.
func _put(at: Transform3D, shiver: float, torn := 0.0) -> void:
	var raw := PackedVector3Array()
	for n in _homes.size():
		raw.append(at * (_homes[n] + Vector3(sin(n * 7.0), sin(n * 3.0), sin(n * 5.0)) * shiver + (Vector3(torn, 0, 0) if n / 8 == 1 else Vector3.ZERO)))
	_plan.move(raw.to_byte_array())
	_plan.move(raw.to_byte_array())
	_plan.lie(1.0, _plan.heart)
	_plan.draw_at(Vector3(0, 100, 100), 0.0, 1.0)


func moments_arrive_whole() -> String:
	var m: RefCounted = preload("res://ships/moments.gd").new()
	var got := []
	for line in ["joints a", "ship b", "things c", "tempo d", "joints e", "begin f", "tempo g"]:
		got.append(m.take(PackedStringArray(line.split(" "))).map(func(w): return w[1]))
	return "" if got == [[], ["b"], [], ["a", "c", "d"], [], ["f"], ["g"]] else str(got)


## Turning, flying and shivering, the real ship stays where the plan is.
func the_plan_is_steady_while_the_ship_turns() -> String:
	var worst := 0.0
	for n in 200:
		_put(Transform3D(Basis(Vector3(1, 2, 3).normalized(), n * 0.07), Vector3(n * 50.0, n * -3.0, n * 20.0)), 0.02)
		worst = maxf(worst, _plan.slip().length())
	return "" if worst < 0.05 else "slipped %.3f m" % worst


func the_middle_stays_when_a_room_breaks_off() -> String:
	_put(Transform3D.IDENTITY, 0.0)
	var before: Vector3 = _plan.heart
	_put(Transform3D.IDENTITY, 0.0, 0.2)
	_plan.broken = {1: true}
	_plan.lie(1.0, _plan.heart)
	var far: float = _plan.heart.distance_to(before)
	_plan.broken = {}
	_put(Transform3D.IDENTITY, 0.0)
	return "" if far < 0.3 else "jumped %.2f m" % far


func _share(r: int, at: Vector3) -> Vector3:
	return _plan._shown[r].affine_inverse() * at + Vector3.ONE * 0.5


func doors_and_hatches_stand_in_their_walls() -> String:
	# Between the rooms, in the side a bit further in than the plan, and stairs in the ceiling.
	for t in [[Vector3(4, 0.5, 2.5), 0, false, 0, 1.0], [Vector3(1.5, 0.5, 0.6), 2, true, 2, 0.0], [Vector3(1.5, 1, 1.5), 1, false, 1, _plan.height(0)]]:
		for p in _plan.opening(0, t[0], t[1], t[2]):
			if absf(_share(0, p)[t[3]] - t[4]) > 0.01:
				return "%s is at %s" % [t, _share(0, p)]
	return ""


func pods_hang_outside() -> String:
	for z in [0.0, 4.0]:
		var b: Array = _plan.berth(0, Vector3(1.5, 0.5, z))
		var out: float = _share(0, b[0]).z
		if (out > -0.05 if z == 0.0 else out < 1.05) or b[1].z * (z - 2.0) <= 0.0:
			return "a pod at %s points to %s" % [_share(0, b[0]), b[1]]
	# Before the rooms have been drawn for the first time.
	var drawn: Dictionary = _plan._shown.duplicate()
	_plan._shown.clear()
	var early: Array = _plan.berth(0, Vector3(1.5, 0.5, 4))
	_plan._shown.merge(drawn)
	return "" if early.size() == 2 and early[1].is_finite() else "no place for a pod in the first picture"


func _damage(rows: Array) -> void:
	var list := PackedFloat32Array()
	for r in rows:
		list.append_array(PackedFloat32Array(r))
	_plan.damage(list)


func damage_lies_in_the_wall_it_belongs_to() -> String:
	_damage([[0, 0, -1, 1.5, 0.5, 0.4, 2, 1], [0, 0, 1, 4, 0.5, 2.5, 0, 1], [0, 1, -1, 5.5, 1, 1.5, 1, 1], [0, 7, -1, 0, 0, 0, 0, 1]])
	if _plan.damaged.size() != 3:
		return "%d shown" % _plan.damaged.size()
	var want := [[2, -0.5], [0, 0.5], [1, _plan.height(1) - 0.5]]
	for i in 3:
		var at: Vector3 = _plan.damaged[i].lies.origin
		if absf(at[want[i][0]] - want[i][1]) > 0.01:
			return "number %d is at %s" % [i, at]
	return ""


func torn_walls_side_by_side_are_one_hole() -> String:
	_damage([[0, 0, -1, 0.5, 0.5, 0, 2, 1], [0, 0, -1, 1.5, 0.5, 0, 2, 1], [0, 0, -1, 1.5, 0.5, 4, 2, 1]])
	var sides: Array = _plan.damaged.map(func(d): return d.sides)
	return "" if sides == [2, 1, 0] else str(sides)


func small_holes_can_be_seen() -> String:
	_damage([[1, 0, -1, 1.5, 0.9, 0, 2, 0.02]])
	var lies: Transform3D = _plan.damaged[0].lies
	var wide: float = lies.basis.x.length() * 4.0
	var top: float = lies.origin.y + lies.basis.y.length() * 0.5 + 0.5
	return "" if wide > 0.3 and top <= _plan.height(0) + 0.01 else "%.2f squares wide, top at %.2f" % [wide, top]


## When a light leaves one stretch of pipe, it enters the next at the same moment.
func the_flow_runs_on() -> String:
	var marks: Script = preload("res://ships/marks.gd")
	var seen := 0
	for n in 400:
		var t := n * 0.01
		var at: float = marks.pulse(t, 2.0)
		var after: float = marks.pulse(t + 1.0 / marks.FLOW, 3.0)
		if absf(at - after) > 0.01 and absf(at - after) < 0.99:
			return "%.2f and then %.2f" % [at, after]
		seen += int(at >= 0.0)
	return "" if seen > 50 else "seen only %d times" % seen


func wounded_are_counted_per_room() -> String:
	var none: PackedInt32Array = _plan.hurt(1)
	_plan.wounded = PackedFloat32Array([0, 0, 4, 0, 2, 1, -1, 1, 0, 0, -1, 0])
	var got := [none, _plan.hurt(0), _plan.hurt(1), _plan.all_hurt()]
	return "" if got == [PackedInt32Array([0, 0, -1, 0]), PackedInt32Array([0, 0, 4, 0]), PackedInt32Array([2, 1, -1, 1]), 3] else str(got)


func the_report_names_wounds() -> String:
	var report: Node = preload("res://ships/report.gd").new()
	report.crew("crew_story 0 0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 3 2 1 4".split(" "))
	var text: String = report.text()
	report.free()
	for want in ["1 hit by shots", "3 bled to death", "2 wounds dressed", "1 wounded brought to a bed", "4 people still pressing"]:
		if not want in text:
			return "\"%s\" is not in: %s" % [want, text]
	return ""


func the_laws_speak() -> String:
	var calls: Script = preload("res://ships/calls.gd")
	var said: String = calls.law(1, true, PackedFloat32Array([2, 5, 1]), 3, {5: "cargo bay"})
	return "" if said == "First Law: I may harm nobody. To open the hatch of the cargo bay would harm 3 people." else said


## The card of a room says which teams know of its trouble, and which have not heard of it.
func the_card_says_what_the_crew_does() -> String:
	var none: String = _plan.crew_work(1)
	_plan.teams = PackedFloat32Array([0, 0, 0, 0, 0, 2, 0, 1, 0, 9])
	var got := [none, _plan.crew_work(0), _plan.crew_work(1), _plan.work(1), _plan.work(2)]
	return "" if got == ["", "", "medics know of it. [color=#ffb347]damage control: not heard yet[/color]", 9, 0] else str(got)
