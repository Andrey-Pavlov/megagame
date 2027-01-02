extends Node3D
## Two space ships that collide, and a drink can with a firecracker. Sends how
## it starts and what the crew does; the simulation decides everything else.

const Vessel := preload("res://ships/vessel.gd")
const Dust := preload("res://ships/dust.gd")
const Inside := preload("res://ships/inside.gd")
const Marks := preload("res://ships/marks.gd")
const Bridge := preload("res://ships/bridge.gd")
const Flying := preload("res://ships/flying.gd")
const Models := preload("res://models.gd")
const PAINTS := [Color("8d99a3"), Color("77806a")]
const STRIPES := [Color("c8452a"), Color("d9a53a")]
const AIMS := {"Fuel": -0.45, "Reactor": -0.2, "Middle": 0.1, "Bow": 0.6}
const PACES := [1, 3, 10]
## What can hit the ship, and three sizes of each. After the ship they stand in
## the order of the list of attacks in content/ships.txt.
const HITS := ["Another ship", "Meteor", "Barrage of shells", "Rail shots", "Explosive shells", "Cannon shells", "Giant rock ahead"]
const LEVELS := [["30 m/s", "45 m/s", "80 m/s"], ["4 m", "9 m", "20 m"], ["4x", "12x", "30x"], ["3x", "8x", "20x"], ["3x", "8x", "20x"], ["25x", "70x", "160x"], ["30 m", "50 m", "80 m"]]
const GIANT := 6
const RAMS := [30, 45, 80]
## Opening of the lens in degrees, for the real ship and for the plan.
const WIDE := 50.0
## Metres that the view may move aside, and pixels per second with the keys.
const FARTHEST := 90.0
const PAN_SPEED := 600.0
const PAN_KEYS := {KEY_LEFT: Vector2.LEFT, KEY_A: Vector2.LEFT, KEY_RIGHT: Vector2.RIGHT, KEY_D: Vector2.RIGHT,
	KEY_UP: Vector2.UP, KEY_W: Vector2.UP, KEY_DOWN: Vector2.DOWN, KEY_S: Vector2.DOWN}
const FLAT := 14.0
const VIEWS := {
	"Game": {turn = 66.0, tilt = 33.0, away = 152.0},
	"Both": {turn = -30.0, tilt = 32.0, away = 175.0},
	"Impact": {turn = -38.0, tilt = 30.0, away = 75.0},
	"Behind": {turn = -60.0, tilt = 14.0, away = 90.0},
	"Top": {turn = 0.0, tilt = 86.0, away = 170.0},
}
const NEWS := {"hit": "Collision at %d m/s", "no_air_left": "no air left", "fire": "on fire", "explosion": "explodes, %.1f× normal pressure",
	"crushed": "crushed", "breaks_apart": "BREAKS INTO %d PIECES", "fuel_pipe_cut": "fuel pipe cut, spraying", "engine_stops": "engine stops",
	"reactor_loses_cooling": "reactor loses its cooling water", "reactor_shuts_down": "reactor shuts down, no power",
	"tank_torn_open": "torn open", "machine_breaks_loose": "%d kg machine breaks loose", "drum_bursts": "drum bursts, no air around it", "pierced": "shot through, %.1f m hole", "shell_explodes": "SHELL EXPLODES, %d kg", "computer_stops": "A COMPUTER STOPS", "no_computer": "NO COMPUTER LEFT, nothing obeys",
	"alarm": "alarm: everybody to the pods", "pod_leaves": "pod leaves with %d people", "pod_lost": "escape pod destroyed, %d inside", "person_lost": "PERSON LOST", "doors_closed": "doors closed", "doors_opened": "doors open", "hole_covered": "somebody covers a hole", "oxygen_store_empty": "oxygen store is empty", "electric_shock": "electric shock",
	"duct_cut": "air duct cut", "water_main_cut": "water main cut", "radiators_gone": "radiators torn off, the reactor cannot cool", "fire_put_out": "crew puts out the fire", "watch_stops_fans": "the watch on the bridge stops the ventilation", "mended": "engineers mend a line", "reactor_runs_again": "the reactor runs again", "wound_dressed": "a wound is dressed", "in_bed": "a wounded person lies in the sick bay", "door_stuck": "somebody pulls at a door, the air holds it shut", "jet_stuck": "STEERING JET STUCK, it fires until its tank is empty",
	"engine_does_not_answer": "\"The engine does not answer!\"", "helm_cut_off": "the bridge is cut off from the engine", "captain_freezes": "the captain stands frozen",
	"captain_gone": "THE CAPTAIN IS GONE", "takes_over": "the next officer takes over", "more_comes": "MORE IS ON ITS WAY: %d", "missed": "the rest went past, %d m away"}
## News that is shown large for a moment.
const LOUD := ["hit", "breaks_apart", "fuel_pipe_cut", "reactor_shuts_down", "computer_stops", "no_computer", "pod_leaves", "pod_lost", "fire_put_out", "in_bed", "jet_stuck", "tank_torn_open", "oxygen_store_empty", "engine_does_not_answer", "helm_cut_off", "captain_freezes", "captain_gone", "takes_over", "more_comes", "missed"]
const PLUGS := ["", "metal plate", "foam", "balloon"]
const PANIC := ["", "somebody in panic opens the hatch", "somebody in panic leaves alone in a pod", "somebody in panic slams a door"]
## The can is drawn a thousand times larger than it is.
const CAN_SCALE := 400.0

@onready var link: Node = $Link

var _ships: Array[Node3D] = []
var _dust: MeshInstance3D = Dust.new()
var _world := Node3D.new()
var _camera := Camera3D.new()
var _planet := MeshInstance3D.new()
## How much of the straight plan one sees: 0 the real ship, 1 the plan.
var _plain := 0.0
var _reasons := PackedStringArray()
var _lamps: Array[OmniLight3D] = []
var _view := "Impact"
var _turn := 0.0
var _tilt := 0.0
var _away := 100.0
var _look := Vector3.ZERO
var _moments: RefCounted = preload("res://ships/moments.gd").new()
## How far the view was moved aside, along with the ship, and the way the ship lies now.
var _shift := Vector3.ZERO
var _lies := Basis.IDENTITY
var _can := false
## The game "save the ship": you are the computer of ship 2.
var _game := false
var _control := {waiting = 0, left = 0.0, with_air = 0, lost = 0, people = 0, valve = false, escaped = 0, aboard = 0, alarm = false, outside = 0, computers = PackedFloat32Array()}
var _inside: Array[Node3D] = []
var _marks: Control = Marks.new()
var _bridge: Control = Bridge.new()
## How far one sees through the walls: 0 from outside, 1 from inside.
var _open := 0.0
var _see_in := false
var _menu_up := false
var _over := Vector2(-1, -1)
var _dragged := 0.0
var _looked_at := Vector2.ZERO
var _first_hit := -1.0
## Games start with the ship along z.
var _first_yaw := PI * 0.5
## For the self-test: how steady the picture is.
var _still_at := []
var _shook := 0.0
var _slip := 0.0
var _sky_shook := 0.0
## Who commands: the same number is the same person.
var _captain := 0
var _shown_once := false
var _frames := 0
var _work := 0.0
var _tried_step := -1
var _lessons_done := 0
var _lesson_seen := -1
var _solve_wait := 0
var _wanted_room := -1
var _wanted_wall := -1
var _panel := PanelContainer.new()
var _hit_at := 0.1
## Which of HITS, and which of its three sizes.
var _hit := 0
var _level := 1
var _hit_lists: Array[OptionButton] = []
var _level_buttons := []
var _ram_only: Array[Control] = []
var _flying: Node3D = Flying.new()
var _flashes := []
var _compared := false
## Size and colour of every kind of object.
var _kinds := PackedFloat32Array()
var _news: Array[String] = []
var _last_news := {}
var _clock := {time = 0.0, pace = 1.0, limited = false, cost = 0.0, touching = 0}
var _shown_time := 0.0
var _old_time := 0.0
var _old_middle := Vector3.ZERO
var _new_middle := Vector3.ZERO
var _since := 0.0
var _between := 0.033
var _pace := 1
var _aim := "Fuel"
var _fine := 1
var _sliders := {}
var _orders := {doors = false, valves = false, engines = false}
var _pause: Button
var _buttons := {}
var _tempo := Label.new()
var _story := Label.new()
var _ship_only: Array[Control] = []
var _can_only: Array[Control] = []
var _options := OS.get_cmdline_user_args()
var _step := "--step" in _options
var _test := "--selftest" in _options
## Seconds per picture while recording.
var _tick := 0.0333333
var _asked := false
var _ready_to_draw := false
var _chance := RandomNumberGenerator.new()
var _frame_times: Array[float] = []


func _ready() -> void:
	OS.low_processor_usage_mode = false
	for option in _options:
		if option.begins_with("--system="):
			_bridge.show_net.call_deferred(option.trim_prefix("--system="))
		if option.begins_with("--mouse="):
			var at := option.trim_prefix("--mouse=").split(",")
			_over = Vector2(float(at[0]), float(at[1]))
		if option.begins_with("--view="):
			_view = option.trim_prefix("--view=")
		if option.begins_with("--pace="):
			_pace = int(option.trim_prefix("--pace="))
		if option.begins_with("--aim="):
			_aim = option.trim_prefix("--aim=")
		if option.begins_with("--hit="):
			_hit = int(option.trim_prefix("--hit="))
		if option.begins_with("--level="):
			_level = int(option.trim_prefix("--level="))
		if option == "--busy":
			# As on a slow PC: the message of one moment arrives in two parts.
			link.break_before = "things 0 "
		if option == "--met":
			_bridge._met = true
		if option.begins_with("--captain="):
			_captain = int(option.trim_prefix("--captain="))
		if option == "--fine":
			_fine = 2
	_build_space()
	_build_controls()
	for option in _options:
		if option.begins_with("--tick="):
			_tick = float(option.trim_prefix("--tick="))
		if option.begins_with("--near="):
			_away = float(option.trim_prefix("--near="))
		if option.begins_with("--cut="):
			_buttons[option.trim_prefix("--cut=")].button_pressed = true
	_choose_view(_view)
	link.connected.connect(func():
		if _lesson_wanted() >= 0:
			if _test:
				link.send("hurry 1")
			_train(_lesson_wanted())
		elif "--game" in _options:
			if _test:
				link.send("hurry 1")
			if "--laws" in _options:
				link.send("laws 1")
			if "--adviser" in _options:
				link.send("adviser 1")
				_bridge.adviser = true
			_bridge.advise(not "--wrong" in _options)
			_bridge.guided = "--guide" in _options or (_test and not "--adviser" in _options)
			_bridge.hit = _hit
			_bridge.level = _level
			_save_ship()
		elif "--menu" in _options or not ("--free" in _options or "--can" in _options or _step or _test):
			_show_menu()
		else:
			_start("--can" in _options)
			if "--abandon" in _options:
				link.send("abandon"))
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(300 if "--game" in _options or _lesson_wanted() >= 0 else 60).timeout.connect(func(): _finish_test("too slow", 1))


func _start(can: bool) -> void:
	_can = can
	link.send("pace %d" % _pace)
	if can:
		link.send("can %.3f" % _sliders.powder.value)
	elif _hit > 0:
		link.send("attack %d %d %.1f %.4f %.3f %.1f %d 0" % [_hit - 1, _level, _sliders.other.value, deg_to_rad(_sliders.angle.value), AIMS[_aim], 0.0, _fine])
	else:
		link.send("ships %.1f %.1f %.4f %.3f %.1f %d" % [_sliders.speed.value, _sliders.other.value, deg_to_rad(_sliders.angle.value),
			AIMS[_aim], 1.5, _fine])


## Starts the game. A new crash hits another place; trying again hits the same.
func _save_ship(again := false, other_captain := false) -> void:
	_menu_up = false
	if (not again or other_captain) and not (_step or _test):
		_captain = randi_range(0, 999)
	if not again:
		_hit_at = AIMS[_aim] if _step or _test or _bridge.guided else snappedf(randf_range(-0.6, 0.7), 0.01)
	link.send("pace 1")
	if _hit > 0:
		# The very first game has enough to explain without a captain.
		var steered: bool = not _bridge.guided or _hit == GIANT
		link.send("captain %d" % (_captain if steered else -1))
		link.send("attack %d %d %d %.4f %.3f %.1f 1 1" % [_hit - 1, _level, 15, PI * 0.5, _hit_at, 0.0])
		return
	link.send("save_ship %d %d %.4f %.3f %.1f %d" % [RAMS[_level], 15, PI * 0.5, _hit_at, 1.5, 1])


func _on_failed(reason: String) -> void:
	_tempo.text = reason
	if _test:
		_finish_test(reason, 1)


func _finish_test(text: String, code: int) -> void:
	# The plan of the ship must stay straight, however bent the real one is.
	if _game and _plain >= 1.0:
		var off: float = _inside[-1].skewed(_world.transform)
		text = "plan %.4f from straight, real ship in %d pieces | " % [off, _ships[-1].state.get("pieces", 1)] + text
		if off > 0.001:
			text = "SKEWED " + text
			code = 1
	print("work per picture %.1f ms" % (_work / maxi(_frames, 1)))
	print("SELFTEST ", "ok: " if code == 0 else "FAILED: ", text)
	get_tree().quit(code)


static func _raw(word: String) -> PackedByteArray:
	return PackedByteArray() if word == "-" else Marshalls.base64_to_raw(word)


static func _floats(word: String) -> PackedFloat32Array:
	return _raw(word).to_float32_array()


static func _vectors(list: PackedFloat32Array) -> PackedVector3Array:
	var out := PackedVector3Array()
	out.resize(list.size() / 3)
	for i in out.size():
		out[i] = Vector3(list[i * 3], list[i * 3 + 1], list[i * 3 + 2])
	return out


func _on_line(w: PackedStringArray) -> void:
	for m in _moments.take(w):
		_take(m)


func _take(w: PackedStringArray) -> void:
	match w[0]:
		"words":
			_marks.words[w[1] + " " + w[2].replace("_", " ")] = w[3].replace("_", " ")
			_bridge.explain()
		"begin":
			_begin(w[1] == "can", int(w[2]), w[1] in ["game", "lesson"])
			if w[1] == "lesson":
				_bridge.training.begin()
				_look_in(true)
				_open = 1.0
				_cut()
			elif not _menu_up:
				_bridge.training.stop()
		"lesson":
			_bridge.training.know(w)
		"drill":
			var fresh: bool = _bridge.training.now != int(w[1])
			_bridge.training.hear(w)
			if fresh:
				_bridge.show_lesson()
		"room":
			var s := _ships[int(w[1])]
			var r := int(w[2])
			s.names[r] = w[3].replace("_", " ")
			s.kinds[r] = w[4]
			s.tanks[r] = w[5] == "1"
			s.boxes[r] = [Vector3(float(w[6]), float(w[7]), float(w[8])), Vector3(float(w[9]), float(w[10]), float(w[11]))]
		"hull":
			_ships[int(w[1])].shape(_raw(w[2]).to_int32_array(), _raw(w[3]).to_int32_array(), _vectors(_floats(w[4])))
			if not _can:
				_inside[int(w[1])].setup(_ships[int(w[1])])
		"item":
			_kinds.append_array([float(w[3]), float(w[4]), float(w[5]), 0.0, float(w[6]), float(w[7]), float(w[8]), 0.0])
			_marks.items.append(w[2].replace("_", " "))
			_marks.sizes.append(Vector3(float(w[3]), float(w[4]), float(w[5])))
		"stowed":
			var homes := _raw(w[2])
			if not homes.is_empty():
				_ships[int(w[1])].things.setup(_kinds, homes)
				if not _can:
					_inside[int(w[1])].stow(homes)
		"things":
			_ships[int(w[1])].things.move(_raw(w[2]))
		"corners":
			_ships[int(w[1])].split(_raw(w[2]).to_int32_array())
		"torn":
			_ships[int(w[1])].tear(_floats(w[2]))
		"joints":
			var raw := _raw(w[3])
			_ships[int(w[1])].move(int(w[2]), raw)
			if not _can:
				_inside[int(w[1])].move(raw)
				_ships[int(w[1])].middle = _inside[int(w[1])].heart
				return
			# A few corners are enough to know where the ship is.
			# The middle one in every direction: in the largest piece, not between two halves.
			var some := [PackedFloat32Array(), PackedFloat32Array(), PackedFloat32Array()]
			for i in range(0, int(w[2]), maxi(1, int(w[2]) / 61)):
				for a in 3:
					some[a].append(raw.decode_float(i * 12 + a * 4))
			for a in 3:
				some[a].sort()
			var n: int = some[0].size() / 2
			_ships[int(w[1])].middle = Vector3(some[0][n], some[1][n], some[2][n])
		"rooms":
			_ships[int(w[1])].set_rooms(_raw(w[2]))
		"streams":
			_ships[int(w[1])].streams = _floats(w[2])
		"sparks":
			_spark(_floats(w[1]))
		"rocks":
			_flying.rocks(_floats(w[1]))
		"shots":
			_flying.shots(_floats(w[1]))
		"holes":
			_ships[int(w[1])].pierce(_floats(w[2]))
		"system":
			if not _inside.is_empty():
				_marks.net(int(w[2]), _floats(w[3]))
		"damage":
			if not _inside.is_empty():
				_inside[-1].damage(_floats(w[2]))
		"openings":
			if not _inside.is_empty():
				_marks.openings(_floats(w[2]))
		"pods":
			_flying.pods(_floats(w[1]))
		"bursts":
			_explode(_floats(w[1]))
		"tell":
			_tell(int(w[1]), w[2], int(w[3]), float(w[4]), float(w[5]))
		"ship":
			_ships[int(w[1])].state = {air = float(w[2]), fuel = float(w[3]), water = float(w[4]), reactor = float(w[5]),
				reactor_on = w[6] == "1", engine_on = w[7] == "1", pieces = int(w[8]), speed = float(w[9]), out = int(w[10])}
		"controls":
			if _first_hit < 0.0 and float(w[3]) > 0.0 and float(w[3]) < _control.left and _control.left > 0.0 and _ready_to_draw:
				_first_hit = _shown_time
			_control = {waiting = int(w[2]), left = float(w[3]), with_air = int(w[4]), lost = int(w[5]), people = int(w[6]), valve = w[7] == "1", fans = w[16] == "1",
				escaped = int(w[8]), aboard = int(w[9]), alarm = w[10] == "1", outside = int(w[11]), computers = _floats(w[13])}
			_marks.lockers = _floats(w[12])
			_marks.computers = _control.computers
			_bridge.rooms = _floats(w[14])
			_bridge.bulkheads = _floats(w[15])
			_marks.bulkheads = _bridge.bulkheads
			_inside[-1].rooms = _bridge.rooms
			_inside[-1].count_people()
			_bridge.state(_control, _clock.time - _first_hit if _first_hit >= 0.0 else -1.0)
			_bridge.write_card()
		"advice":
			# For programs that only want the first one; "tips" has them all.
			pass
		"reasons":
			_reasons = w[1].split(",")
		"tips":
			_bridge.set_tips(_floats(w[1]), _reasons)
			var advice: Array = _bridge.advice
			_inside[-1].advised = PackedInt32Array([advice[1]] if advice[0] in [-2, 1, 2, 6, 7, 8, 10, 11, 12, 13] else [])
			if _bridge.training.now >= 0 and _bridge.training.here >= 0:
				_inside[-1].advised.append(_bridge.training.here)
			_marks.advised_wall = advice[1] if advice[0] == 0 else -1
		"cameras":
			_inside[-1].cameras = _floats(w[1])
		"wounded":
			_inside[-1].wounded = _floats(w[1])
		"teams":
			_inside[-1].teams = _floats(w[1])
		"reactor":
			_bridge.reactor = [w[1] == "1", float(w[2]), w[3] == "1"]
		"sensed":
			_inside[-1].sensed = _floats(w[1])
			_bridge.calls.sensed = _inside[-1].sensed
			_bridge.sensed = _inside[-1].sensed
		"call":
			_bridge.calls.heard(w, _ships[-1].names, _shown_time)
			_marks.calls = _bridge.calls.places()
		"law":
			_bridge.law(int(w[1]), w[2] == "1", PackedFloat32Array([float(w[3]), float(w[4]), float(w[5])]), int(w[6]))
		"helm":
			_bridge.helm.steers(w)
			_marks.captain = int(w[1])
		"danger":
			_bridge.helm.coming(_floats(w[1]))
		"helm_choice":
			_bridge.report.captain(w)
		"crew_story":
			_bridge.report.crew(w)
		"moment":
			_bridge.report.moment(w, _ships[-1].names)
		"tried":
			_bridge.report.tried(w, _floats(w[2]))
			if _test and _compared and int(w[6]) >= 3:
				_finish_test(_bridge.report.text().replace("\n", " | "), 0)
		"ending":
			_show_ending(w)
		"tempo":
			_asked = false
			_old_time = _clock.time if _ready_to_draw else float(w[1])
			_clock = {time = float(w[1]), pace = float(w[2]), limited = w[3] == "1", cost = float(w[4]), touching = int(w[5])}
			_old_middle = _new_middle
			_new_middle = _middle()
			if not _ready_to_draw:
				_old_middle = _new_middle
			_ready_to_draw = true
			_between = lerpf(_between, clampf(_since, 0.015, 0.2), 0.2)
			_since = 0.0
			_stream()
			_bridge.pace(1.0 / maxf(_clock.pace, 1e-3), _clock.limited)
		"problem":
			_on_failed(w[1].replace("_", " "))


func _begin(can: bool, count: int, game := false) -> void:
	_game = game
	_panel.visible = not game
	_bridge.show_game(game)
	_bridge.forget()
	_marks.forget()
	_marks.visible = false
	_compared = false
	for s in _ships + _inside:
		s.queue_free()
	_ships.clear()
	_inside.clear()
	_news.clear()
	_kinds.clear()
	_marks.items.clear()
	_marks.sizes.clear()
	_marks.found = {}
	_last_news.clear()
	_dust.clear()
	_flying.clear()
	_flashes.clear()
	_ready_to_draw = false
	_first_hit = -1.0
	_control.left = 0.0
	_shown_once = false
	_can = can
	_world.transform = Transform3D.IDENTITY.scaled(Vector3.ONE * (CAN_SCALE if can else 1.0))
	for i in count:
		var s: Node3D = Vessel.new()
		_world.add_child(s)
		s.setup(Color("2f8f4e") if can else PAINTS[i], Color("f2efe6") if can else STRIPES[i], can)
		_ships.append(s)
		if not can:
			var rooms: Node3D = Inside.new()
			_world.add_child(rooms)
			_inside.append(rooms)
	_marks.inside = _inside[-1] if not can else null
	_bridge.inside = _marks.inside
	_bridge.ship = _ships[-1]
	_bridge.marks = _marks
	for c in _ship_only:
		c.visible = not can
	for c in _can_only:
		c.visible = can
	_show_hit()
	_pause.set_pressed_no_signal(false)
	for name_of in ["doors", "valves", "engines"]:
		_orders[name_of] = false
		_buttons[name_of].set_pressed_no_signal(false)
	_choose_view("Game" if game else _view)
	# The simulation's own slow motion starts at the hit; until then one looks from outside.
	_look_in((_menu_up or "--inside" in _options or _hit == GIANT) if game else _buttons.inside.button_pressed)
	_open = 1.0 if _see_in else 0.0
	_cut()
	for option in _options:
		if option.begins_with("--room="):
			_bridge.chosen = int(option.trim_prefix("--room="))
	if _menu_up:
		_bridge.show_start(true)
		if "--lessons" in _options:
			_bridge.training.show_list(true)


func _show_menu() -> void:
	_menu_up = true
	_hit = _bridge.hit
	link.send("adviser 0")
	link.send("captain -1")
	link.send("attack 1 0 15 %.4f 0 0 1 1" % (PI * 0.5))


## The lesson to begin with, from the option "--train=3" (the first one is 1).
func _lesson_wanted() -> int:
	for option in _options:
		if option.begins_with("--train="):
			return int(option.trim_prefix("--train=")) - 1
	return -1


## Plays a lesson like a person who knows the answer: presses the real buttons.
func _play_lesson() -> void:
	var t: Control = _bridge.training
	if t.now < 0 or not _ready_to_draw:
		return
	if t.state() == 1:
		if _test and t.now != _lesson_seen:
			_lesson_seen = t.now
			_lessons_done += 1
			if _lessons_done == int(_option("--lessons=", "1")) or t.now == t.lessons.size() - 1:
				_finish_test("%d lessons solved, the last one was \"%s\"" % [_lessons_done, t.task().title], 0)
			else:
				_press(t.go_button())
		return
	if t.state() == 2:
		if _test:
			_finish_test("lesson \"%s\" failed" % t.task().title, 1)
		return
	if t.reading():
		if _test or "--go" in _options:
			_press(t.go_button())
		return
	if not (_test or "--solve" in _options) or _control.waiting > 0:
		return
	_solve_wait -= 1
	if _solve_wait > 0:
		return
	_solve_wait = 20
	var which: int = t.next[1]
	var button: String = {0: "", 1: "doors", 2: "hatch", 6: "pods", 7: "air", 8: "water", 3: "valve", 4: "abandon", 9: "fans", 10: "medics", 11: "repairs", 12: "pump", 13: "power", 14: "reactor"}.get(t.next[0], "")
	match int(t.next[0]):
		0: _mouse(_marks.handle(which))
		-2: _bridge.choose(which)
		5: _bridge.calls.press_order(5, which)
		-1: pass
		_:
			if t.next[0] in [1, 2, 6, 7, 8, 10, 11, 12, 13] and _bridge.chosen != which:
				_bridge.choose(which)
			else:
				_press(_bridge.room_button(button))


func _option(name_of: String, usual: String) -> String:
	for option in _options:
		if option.begins_with(name_of):
			return option.trim_prefix(name_of)
	return usual


func _train(lesson: int) -> void:
	_menu_up = false
	_hit = 2
	link.send("adviser 0")
	link.send("pace 1")
	link.send("train %d" % lesson)


func _look_in(on: bool) -> void:
	_see_in = on and not _can
	_bridge.set_outside(not _see_in)


func _show_ending(w: PackedStringArray) -> void:
	if w[1] == "0":
		_bridge.missed = _first_hit < 0.0
		_bridge.report.real(int(w[3]) + int(w[8]))
	_bridge.ended(int(w[1]), int(w[2]), int(w[3]), int(w[4]), int(w[7]), int(w[8]), int(w[9]), int(w[10]))
	if w[1] == "2":
		_compared = true
		if _test and _bridge.report.finished():
			_finish_test(_bridge.report.text().replace("\n", " | "), 0)


## Where the camera looks: between the ships, or at the can.
func _middle() -> Vector3:
	if _ships.is_empty():
		return Vector3.ZERO
	if _can:
		return Vector3.ZERO
	var between: Vector3 = _ships[0].middle.lerp(_ships[-1].middle, 0.5)
	if _game:
		return _ships[-1].middle
	if _ships.size() == 1:
		return _ships[0].middle
	return _ships[0].bow if _view == "Impact" else between


func _tell(ship: int, what: String, room: int, time: float, value: float) -> void:
	if what == "panic" and not _can:
		_news.append("%.2f s  %s: %s" % [time, _ships[ship].names.get(room, "ship"), PANIC[clampi(int(value), 0, 3)]])
		return
	if what in ["spotted", "helm_order"] and _game:
		var says: String = "%d seconds and it is here!" % roundi(value) if what == "spotted" else _bridge.helm.shout(int(value))
		_bridge.toast("Captain %s: \"%s\"" % [_bridge.helm.name_of, says])
		return
	if what in ["hole_covered", "plug_gone", "door_by_hand"] and (not _game or ship == _ships.size() - 1):
		var stuff: String = PLUGS[clampi(int(value), 0, 3)]
		var text: String = {"hole_covered": "crew closes a hole with a " + stuff if stuff != "foam" else "crew fills a hole with foam",
			"plug_gone": "the " + stuff + " in a hole gives way", "door_by_hand": "somebody turns a door %s by hand" % ("open" if value > 0.5 else "shut")}[what]
		_news.append("%.2f s  %s: %s" % [time, _ships[ship].names.get(room, "ship"), text])
		return
	if _can or not NEWS.has(what) or (_game and ship != _ships.size() - 1 and what != "hit"):
		return
	var place: String = _ships[ship].names.get(room, "") if room >= 0 else ""
	# The same news from many rooms of one kind is one line.
	var key := "%d %s %s" % [ship, what, place]
	if _last_news.has(key) and what != "pod_leaves":
		return
	_last_news[key] = true
	var line: String = NEWS[what]
	if line.contains("%"):
		line = line % value
	var who := "" if what == "hit" else ("%s: " % (place if place != "" else "ship")) if _game else ("Ship %d%s: " % [ship + 1, "" if place == "" else ", " + place] if _ships.size() > 1 else "%s: " % (place if place != "" else "ship"))
	_news.append("%.2f s  %s%s" % [time, who, line])
	if _game and what in LOUD:
		_bridge.toast(who + line)


# --- flying specks ---

func _any(size: float) -> Vector3:
	return Vector3(_chance.randf_range(-1, 1), _chance.randf_range(-1, 1), _chance.randf_range(-1, 1)) * size


func _stream() -> void:
	var passed: float = _clock.time - _old_time
	if passed <= 0.0:
		return
	for s in _ships:
		var list: PackedFloat32Array = s.streams
		for i in range(0, list.size(), 8):
			var at := Vector3(list[i], list[i + 1], list[i + 2])
			var way := Vector3(list[i + 3], list[i + 4], list[i + 5])
			var what := int(list[i + 7])
			if _can:
				if i < 80:
					_dust.add(at, way * 60.0 + _any(25), _clock.time, 0.0004, what, 0.006, 0.7)
				continue
			var strong := clampf(sqrt(list[i + 6]) / 18.0, 0.15, 1.6)
			var fast: float = [70.0, 26.0, 22.0, 55.0][what]
			for n in (2 if i < 96 else 1):
				var from := at + _any(0.8)
				_dust.add(from, way * fast * _chance.randf_range(0.5, 1.1) + _any(fast * 0.22), _clock.time,
					[0.7, 1.8, 1.8, 0.8][what] * _chance.randf_range(0.6, 1.2), what, [1.3, 0.35, 0.35, 1.7][what] * strong, minf(strong, 1.0))


func _spark(list: PackedFloat32Array) -> void:
	for i in range(0, list.size(), 7):
		var at := Vector3(list[i], list[i + 1], list[i + 2])
		var speed := Vector3(list[i + 3], list[i + 4], list[i + 5])
		for n in 3:
			_dust.add(at + _any(0.3), speed + _any(24), _clock.time, _chance.randf_range(0.2, 0.9), 4, _chance.randf_range(0.05, 0.13), 1.0)


## A flash, a ball of burning gas and hot scraps.
func _explode(list: PackedFloat32Array) -> void:
	for i in range(0, list.size(), 4):
		var at := Vector3(list[i], list[i + 1], list[i + 2])
		var size := pow(maxf(list[i + 3], 0.1), 1.0 / 3.0)
		_flashes.append([_clock.time, at, size])
		for n in 40:
			_dust.add(at + _any(1.0), _any(26.0 * size), _clock.time, _chance.randf_range(0.15, 0.5), 3, _chance.randf_range(0.8, 1.6) * size, 1.0)
		for n in 40:
			_dust.add(at, _any(90.0 * size), _clock.time, _chance.randf_range(0.2, 0.9), 4, _chance.randf_range(0.06, 0.16), 1.0)


# --- every frame ---

func _process(delta: float) -> void:
	_work += Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0
	if _step and (_bridge.ending() or _bridge.training.state() > 0):
		# Nothing moves any more, but the report still comes in.
		OS.delay_msec(150)
	elif _step and _ready_to_draw:
		_asked = true
		link.send("tick %f" % _tick)
		while _asked and link.is_processing():
			OS.delay_msec(1)
			link._process(0.0)
	if not _ready_to_draw:
		return
	_since += delta
	var slide := 1.0 if _step else clampf(_since / _between, 0.0, 1.0)
	_shown_time = lerpf(_old_time, _clock.time, slide)
	for s in _ships:
		s.draw_at(_shown_time, slide)
	_look = _old_middle.lerp(_new_middle, slide)
	_open_up(delta)
	_dust.draw_at(_shown_time)
	_flying.draw_at(_shown_time, _clock.time - _shown_time, maxf(_clock.time - _old_time, 0.0005))
	_pan_keys(delta)
	_place_camera()
	_place_lamps()
	_watch_shaking()
	_write()
	if _game:
		var c := _control
		_bridge.run(delta, _shown_time - _first_hit if _first_hit >= 0.0 else -1.0, float(c.with_air + c.escaped) / maxf(c.people, 1.0))
		_point()
	if _lesson_wanted() >= 0:
		_play_lesson()
	elif _test and "--steady" in _options:
		# The captain steers for a while, nobody touches the view.
		if _still_at.size() > 0 and _clock.time > 2.5:
			var all := "over %d pictures with the ship under way the plan shook %.2f pixels and %.2f m against the real ship, the sky %.2f degrees" % [_frame_times.size(), _shook, _slip, _sky_shook]
			_finish_test(all, 0 if _shook < 0.1 and _slip < 0.5 and _sky_shook < 1.0 else 1)
	elif _test and _game and not _bridge.adviser:
		_try_clicking()
	if _test:
		_frame_times.append(delta)
		if not _game and _clock.time > (0.002 if _can else 3.0):
			var torn := 0
			var pierced := false
			for s in _ships:
				torn += s.torn_count()
				pierced = pierced or s.pierced()
			_finish_test("%d frames, longest %d ms, %.1f times slower, %d plates torn off, %d lines of news" % [_frame_times.size(),
				roundi(_frame_times.slice(5).max() * 1000), 1.0 / _clock.pace, torn, _news.size()], 0 if torn > 0 or pierced else 1)


## How many pixels the plan and the stars behind it moved between two pictures while nobody touched the view.
func _watch_shaking() -> void:
	if not (_test and _game and _plain >= 1.0):
		_still_at = []
		return
	var back := _camera.global_basis
	var now := [_lies, _turn, _shift, _away, _open]
	var now_slip: Vector3 = _inside[-1].slip()
	var at := []
	for r in _inside[-1].ship.boxes:
		if not _inside[-1].broken.has(r):
			at.append(_camera.unproject_position(_world.transform * _inside[-1].place(r, Vector3(0.5, 0.0, 0.5))))
	if not _still_at.is_empty() and _still_at[0].slice(1) == now.slice(1) and _still_at[1].size() == at.size():
		for i in at.size():
			_shook = maxf(_shook, at[i].distance_to(_still_at[1][i]))
		_slip = maxf(_slip, now_slip.distance_to(_still_at[3]))
		_sky_shook = maxf(_sky_shook, rad_to_deg(back.z.angle_to(_still_at[2].z)))
	_still_at = [now, at, back, now_slip]


## Slides the walls to glass and the decks apart, or back.
func _open_up(delta: float) -> void:
	if _can:
		return
	if _game and not _see_in and not _shown_once and _first_hit >= 0.0 and _shown_time - _first_hit > 0.12:
		_shown_once = true
		_look_in(true)
	_open = move_toward(_open, 1.0 if _see_in else 0.0, (0.0333 if _step else delta) * 1.6)
	var far := smoothstep(0.0, 1.0, _open)
	var glass := _open > 0.02
	_flying.see_through(glass)
	for i in _ships.size():
		_ships[i].see_through(glass)
		_ships[i].things.look("least", 1.3 if glass else 0.0)
		_ships[i].things.look("calm", 0.5 if glass else 1.0)
		if glass:
			_inside[i].visible = true
		else:
			_inside[i].hide_all()
	# In the game the inside is a straight plan; a bent ship pulled apart looked skewed.
	_plain = far if _game else 0.0
	var tidy := _plain >= 1.0
	_flying.rooms = _inside[-1] if _plain > 0.0 else null
	_dust.visible = not tidy
	_ships[-1].bare(tidy)
	_marks.visible = _open > 0.9 and not _bridge.starting()
	var stretch: float = 1.0 + (_bridge.pulled * far if _game else 0.0)
	var middle := _look
	var slide := 1.0 if _step else clampf(_since / _between, 0.0, 1.0)
	for n in _inside:
		n.lie(slide, _look)
	_inside[-1].straight = _plain
	_inside[-1].quiet = _game and _marks.NETS.has(_marks.shown)
	var up: Vector3 = _inside[-1].frame.y
	var k := stretch - 1.0
	var b := Basis(Vector3(1, 0, 0) + up * up.x * k, Vector3(0, 1, 0) + up * up.y * k, Vector3(0, 0, 1) + up * up.z * k)
	_world.transform = Transform3D(b, middle - b * middle)
	# The other ship stays as it is: no plan, and not stretched with this one.
	if _game and _ships.size() > 1:
		var other: Vector3 = _ships[0].middle
		_ships[0].transform = Transform3D(b.inverse(), other - b.inverse() * other)
		_inside[0].visible = false
	if glass:
		var eye: Vector3 = _world.transform.affine_inverse() * _camera.position
		for n in _inside:
			n.draw_at(eye, Time.get_ticks_msec() / 1000.0 if not _step else _frames / 30.0, stretch)
	_frames += 1


## What the mouse points at.
func _point() -> void:
	var on := _marks.visible and _over.x >= 0.0 and get_viewport().gui_get_hovered_control() == null
	if not on:
		_marks.found = {}
	elif _over != _looked_at or _frames % 10 == 0:
		_looked_at = _over
		_marks.found = _marks.find(_over, _room_at(_over))
	_marks.over_wall = _marks.found.get("wall", -1)
	_inside[-1].over = _marks.found.get("room", _bridge.pointed)
	_bridge.tip(_marks.found, _over)
	_inside[-1].chosen = _bridge.chosen


func _room_at(at: Vector2) -> int:
	var back := _world.transform.affine_inverse()
	return _inside[-1].pick(back * _camera.project_ray_origin(at), back.basis * _camera.project_ray_normal(at))


func _click(at: Vector2) -> void:
	if not _game or not _marks.visible:
		return
	var what: Dictionary = _marks.find(at, _room_at(at))
	if what.has("wall"):
		link.send("order 0 %d" % what.wall)
	else:
		_bridge.choose(what.get("room", -1))
		_bridge.calls.bring(what.get("room", -1))


func _press(button: Control) -> void:
	_mouse(button.get_global_rect().get_center())


func _mouse(at: Vector2) -> void:
	for down in [true, false]:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = down
		click.position = at
		click.global_position = at
		get_viewport().push_input(click, true)


## Self-test of the game without the built-in computer: plays like somebody new.
## Turns the ship, clicks the worst problem, gives its room an order, shuts a
## bulkhead by its handle, and sees whether the simulation obeyed.
func _try_clicking() -> void:
	var step: int = _bridge.guide_step()
	if _tried_step == -1 and _bridge.bulkheads.size() > 0 and _marks.visible and step >= 0 and step < 6:
		_tried_step = 0
	if _tried_step == 0 and step == 0:
		_bridge.next()
	elif _tried_step == 0 and step == 1:
		_bridge.turned(100.0)
	elif _tried_step == 0 and step == 2:
		_press(_bridge.first_problem())
	elif _tried_step == 0 and step == 3:
		_wanted_room = _bridge.chosen
		_press(_bridge.do_button())
	elif _tried_step == 0 and step == 4:
		_bridge.next()
	elif _tried_step == 0 and step == 5:
		_tried_step = 1
		_bridge.next()
		for n in _marks.bulkheads.size() / 3:
			if _marks.bulkheads[n * 3 + 1] < 0.1 and _marks.bulkheads[n * 3 + 2] > 0.5 and _bridge.free_at(_marks.handle(n)):
				_wanted_wall = n
		if _wanted_wall < 0:
			_finish_test("no handle can be clicked", 1)
			return
		_mouse(_marks.handle(_wanted_wall))
	elif _tried_step == 1:
		_bridge.next()
		# The doors of that bulkhead are seen to shut, too.
		if _marks.bulkheads[_wanted_wall * 3 + 1] > 0.2 and _marks.shutting():
			if _check_pan() != "":
				_finish_test(_check_pan(), 1)
				return
			if _marks.check_openings(_ships[-1]) != "":
				_finish_test(_marks.check_openings(_ships[-1]), 1)
				return
			if _bridge.check_hints() != "":
				_finish_test(_bridge.check_hints(), 1)
				return
			_finish_test("a new player was guided to %s, gave it an order and shut bulkhead %d; the plan shook %.2f pixels and %.2f m against the real ship, the sky %.2f degrees" % [_ships[-1].names.get(_wanted_room, "the whole ship"), _wanted_wall + 1, _shook, _slip, _sky_shook], 0)
	if _step_count_over():
		_finish_test("stuck in step %d of the guide" % step, 1)


func _step_count_over() -> bool:
	return _first_hit >= 0.0 and _clock.time > _first_hit + 8.0 or _frame_times.size() > 6000


## Light from the strongest fires falls on the metal around them.
func _place_lamps() -> void:
	var best := []
	for s in _ships:
		for i in range(0, s.streams.size(), 8):
			if int(s.streams[i + 7]) == 3:
				best.append([s.streams[i + 6], Vector3(s.streams[i], s.streams[i + 1], s.streams[i + 2]) + Vector3(s.streams[i + 3], s.streams[i + 4], s.streams[i + 5]) * 4.0])
	for f in _flashes:
		var ago: float = _shown_time - f[0]
		if ago >= 0.0 and ago < 0.12:
			best.append([f[2] * 4000.0 * (1.0 - ago / 0.12), f[1]])
	best.sort_custom(func(a, b): return a[0] > b[0])
	for i in _lamps.size():
		var lamp := _lamps[i]
		lamp.visible = i < best.size() and not _can
		if lamp.visible:
			lamp.position = best[i][1]
			lamp.light_energy = clampf(sqrt(best[i][0]) / 6.0, 0.3, 5.0) * (0.8 + 0.2 * sin(_shown_time * 60.0 + i))


func _write() -> void:
	var t := ""
	if _can:
		t = "%.2f thousandths of a second     %d× slow motion" % [_shown_time * 1000.0, roundi(2500.0 * 1.0 / maxf(_clock.pace, 1e-6))]
		if not _ships[0].values.is_empty():
			t += "\n%.1f× normal pressure inside" % _ships[0].values[0]
	else:
		var slower: float = 1.0 / maxf(_clock.pace, 1e-3)
		t = "%.2f s     %s" % [_shown_time, "real time" if slower < 1.1 else "%.1f× slow motion%s" % [slower, ", set by this PC" if _clock.limited else ""]]
	_tempo.text = t if _step else "%s\n%d pictures per second" % [t, Engine.get_frames_per_second()]
	_story.text = "\n".join(_news.slice(-9))
	_story.visible = not _game
	_tempo.visible = not _game


# --- camera ---

func _choose_view(view: String) -> void:
	_view = view
	var v: Dictionary = VIEWS[view]
	_turn = v.turn
	_tilt = v.tilt
	_away = 105.0 if _can else v.away
	_shift = Vector3.ZERO
	_new_middle = _middle()


func _place_camera() -> void:
	# In the game the camera turns along with the ship, so that it always lies the same way.
	var yaw := 0.0
	if _game and _bridge.helm.visible:
		var ahead: Vector3 = _inside[-1].ahead
		if ahead.length() > 0.5:
			yaw = -atan2(ahead.z, ahead.x) + _first_yaw
	# The plan always lies the same way on the screen, whatever way the ship tumbles.
	var turned := Basis(Vector3.UP, yaw)
	if _plain > 0.0:
		turned = turned.slerp(_inside[-1].frame * Basis(Vector3.UP, _first_yaw), _plain)
	# From far away with a long lens: nearly the same size in front and behind.
	_camera.fov = lerpf(WIDE, FLAT, _plain)
	var longer := tan(deg_to_rad(WIDE * 0.5)) / tan(deg_to_rad(_camera.fov * 0.5))
	_planet.scale = Vector3.ONE / longer
	# Room for the card below the ship.
	_camera.v_offset = -11.0 * _plain * _away / 140.0 if not _bridge.starting() else 0.0
	var back := turned * Vector3(0, 0, _away * longer).rotated(Vector3.RIGHT, -deg_to_rad(_tilt)).rotated(Vector3.UP, deg_to_rad(_turn))
	_lies = turned
	var look := _look + turned * _shift
	_camera.look_at_from_position(look + back, look, turned.y)


## Moves the picture by so many pixels: what was under the mouse stays under it.
func _pan(by: Vector2) -> void:
	var side := _camera.global_basis
	var metres := 2.0 * _away * tan(deg_to_rad(WIDE * 0.5)) / get_viewport().get_visible_rect().size.y
	_shift = (_shift + _lies.inverse() * (-side.x * by.x + side.y * by.y) * metres).limit_length(FARTHEST)


## Arrow keys, or W A S D: the view goes that way as long as one holds them.
func _pan_keys(delta: float) -> void:
	if _menu_up or (_game and _bridge.reading()):
		return
	var way := Vector2.ZERO
	for k in PAN_KEYS:
		if Input.is_physical_key_pressed(k):
			way += PAN_KEYS[k]
	if way != Vector2.ZERO:
		_pan(-way.limit_length(1.0) * PAN_SPEED * minf(delta, 0.1))


## The ship in the middle again, as large as at the start.
func _centre() -> void:
	_shift = Vector3.ZERO
	_away = 105.0 if _can else VIEWS[_view].away


## Tries every way to move the view. Empty when they all work.
func _check_pan() -> String:
	var before := [_shift, _away, _turn, _bridge.moves]
	_centre()
	_place_camera()
	var spot := _look
	var start := _camera.unproject_position(spot)
	for how in ["right", "middle", "shift", "button"]:
		_centre()
		_place_camera()
		var drag := InputEventMouseMotion.new()
		drag.relative = Vector2(90, 40)
		drag.button_mask = {"right": MOUSE_BUTTON_MASK_RIGHT, "middle": MOUSE_BUTTON_MASK_MIDDLE}.get(how, MOUSE_BUTTON_MASK_LEFT)
		drag.shift_pressed = how == "shift"
		_bridge.set_moves(how == "button")
		_dragged = 0.0
		_unhandled_input(drag)
		_place_camera()
		var went := _camera.unproject_position(spot) - start
		if went.distance_to(drag.relative) > 6.0 or _turn != before[2]:
			return "moving the view with %s went %s" % [how, went]
	# Holding the right arrow shows more of what is on the right, so the ship goes left.
	for down in [true, false]:
		var key := InputEventKey.new()
		key.physical_keycode = KEY_RIGHT
		key.keycode = KEY_RIGHT
		key.pressed = down
		Input.parse_input_event(key)
		Input.flush_buffered_events()
		if down:
			_centre()
			_pan_keys(0.1)
			_place_camera()
			if _camera.unproject_position(spot).x > start.x - 40.0:
				return "the arrow keys do not move the view"
	_centre()
	_place_camera()
	if _camera.unproject_position(spot).distance_to(start) > 1.0:
		return "the view does not come back to the middle"
	_shift = before[0]
	_away = before[1]
	_bridge.set_moves(before[3])
	_place_camera()
	return ""


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_over = event.position
		var left: bool = event.button_mask & MOUSE_BUTTON_MASK_LEFT
		if event.button_mask & (MOUSE_BUTTON_MASK_RIGHT | MOUSE_BUTTON_MASK_MIDDLE) or (left and (event.shift_pressed or (_game and _bridge.moves))):
			_dragged += event.relative.length()
			if not left or _dragged > 6.0:
				_pan(event.relative)
				_bridge.turned(event.relative.length())
		elif left:
			_dragged += event.relative.length()
			if _dragged > 6.0:
				_turn -= event.relative.x * 0.3
				_tilt = clampf(_tilt + event.relative.y * 0.3, -88, 88)
				_bridge.turned(event.relative.length())
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_dragged = 0.0
		elif _dragged <= 6.0:
			_click(event.position)
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			_away = maxf(_away * 0.9, 8.0)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			_away = minf(_away * 1.1, 500.0)
	elif event is InputEventKey and event.pressed and not event.echo:
		_key(event.keycode)


func _key(key: int) -> void:
	if key == KEY_ESCAPE:
		if _bridge.reading():
			_bridge.show_pages(false)
		elif _menu_up or _can:
			get_tree().change_scene_to_file("res://menu.tscn")
		else:
			_show_menu()
		return
	if not _game:
		if key == KEY_SPACE:
			_start(_can)
		elif key == KEY_P:
			_pause.button_pressed = not _pause.button_pressed
		return
	if _menu_up:
		return
	match key:
		KEY_M: _bridge.set_moves(not _bridge.moves)
		KEY_C: _centre()
		KEY_SPACE: _bridge.set_paused(not _bridge.paused)
		KEY_F: _bridge.set_hurry(not _bridge.is_fast())
		KEY_TAB: _look_in(not _see_in)
		KEY_N: _bridge.next_tip()
		KEY_H: _bridge.hint()
		KEY_ENTER, KEY_KP_ENTER: _bridge.take_advice()
		KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8, KEY_9: _bridge.do(["doors", "section", "water", "air", "hatch", "pods", "medics", "repairs", "pump"][key - KEY_1])


func _cut() -> void:
	for s in _ships:
		s.look("cut_top", 1.4 if _buttons.top.button_pressed and not _can else 1000.0)
		s.look("show_air", _buttons.air.button_pressed and not _can)


# --- things that never move ---

func _build_space() -> void:
	RenderingServer.set_default_clear_color(Color("05070c"))
	add_child(_world)
	_world.add_child(_dust)
	_world.add_child(_flying)
	_camera.fov = WIDE
	_camera.near = 0.5
	_camera.far = 9000
	add_child(_camera)
	var dark := Environment.new()
	dark.background_mode = Environment.BG_COLOR
	dark.background_color = Color("05070c")
	dark.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	dark.ambient_light_color = Color("7f96b8")
	dark.ambient_light_energy = 0.32
	var world := WorldEnvironment.new()
	world.environment = dark
	add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-38, 24, 0)
	sun.light_color = Color("fff1dc")
	sun.light_energy = 1.7
	add_child(sun)
	for i in 3:
		var lamp := OmniLight3D.new()
		lamp.omni_range = 45
		lamp.light_color = Color("ff9040")
		lamp.visible = false
		_world.add_child(lamp)
		_lamps.append(lamp)
	var stars := MultiMesh.new()
	stars.transform_format = MultiMesh.TRANSFORM_3D
	stars.use_colors = true
	var dot := QuadMesh.new()
	dot.size = Vector2(9, 9)
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.vertex_color_use_as_albedo = true
	glow.cull_mode = BaseMaterial3D.CULL_DISABLED
	dot.material = glow
	stars.mesh = dot
	stars.instance_count = 900
	for i in 900:
		var way := _any(1.0).normalized()
		if absf(way.y) > 0.98 or way == Vector3.ZERO:
			way = Vector3.RIGHT
		stars.set_instance_transform(i, Transform3D(Basis.looking_at(way), way * 6000.0))
		stars.set_instance_color(i, Color.from_hsv(_chance.randf_range(0.05, 0.65), 0.25, pow(_chance.randf(), 2.5)))
	var sky := MultiMeshInstance3D.new()
	sky.multimesh = stars
	add_child(sky)
	var ball := SphereMesh.new()
	ball.radius = 1500
	ball.height = 3000
	ball.material = Models.paint(Color("35597a"), 1.0)
	var planet := _planet
	planet.mesh = ball
	planet.position = Vector3(-1900, -2300, -4600)
	add_child(planet)


# --- buttons ---

func _build_controls() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	for item in [[_tempo, Vector2(18, 12), 20], [_story, Vector2(18, 84), 14]]:
		var label: Label = item[0]
		label.position = item[1]
		label.add_theme_font_size_override("font_size", item[2])
		label.add_theme_color_override("font_color", Color("e8eef2"))
		label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
		label.add_theme_constant_override("outline_size", 5)
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		layer.add_child(label)
	layer.add_child(_marks)
	_marks.camera = _camera
	_marks.world = _world
	var panel := _panel
	var style := StyleBoxFlat.new()
	style.bg_color = Color(0.08, 0.11, 0.14, 0.92)
	style.set_content_margin_all(8)
	panel.add_theme_stylebox_override("panel", style)
	layer.add_child(panel)
	panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 6)
	panel.add_child(rows)
	var row := _row(rows)
	_button(row, "Crash", 80).pressed.connect(func(): _start(false))
	_button(row, "Save the ship", 110).pressed.connect(_show_menu)
	_button(row, "Burst can", 90).pressed.connect(func(): _start(true))
	_pause = _switch(row, "Pause", 70, func(on: bool): link.send("pause %d" % int(on)))
	_sliders.speed = _slider(row, "Speed", 10, 150, 5, 80, "%d m/s", _ram_only)
	_sliders.other = _slider(row, "Other ship", 0, 60, 5, 15, "%d m/s", _ship_only)
	_sliders.angle = _slider(row, "Angle", 30, 180, 5, 90, "%d°", _ship_only)
	_sliders.powder = _slider(row, "Firecracker", 0.02, 1.0, 0.02, 0.14, "%.2f gram", _can_only)
	_choice(row, "Aim at", AIMS.keys(), AIMS.keys().find(_aim), func(i: int): _aim = AIMS.keys()[i], _ship_only)
	_list(row, "Metal detail", ["Normal", "Fine"], _fine - 1, func(i: int): _fine = i + 1, _ship_only)
	row = _row(rows)
	var hits := HBoxContainer.new()
	_column(row, "What hits", _ship_only).add_child(hits)
	_hit_choice(hits)
	_list(row, "Slow motion", ["Automatic", "At least 3×", "At least 10×"], PACES.find(_pace), func(i: int):
		_pace = PACES[i]
		link.send("pace %d" % _pace))
	_list(row, "Camera", VIEWS.keys(), VIEWS.keys().find(_view), func(i: int): _choose_view(VIEWS.keys()[i]))
	_buttons.inside = _switch(row, "See through", 90, func(on: bool): _look_in(on))
	_buttons.inside.button_pressed = "--inside" in _options
	_ship_only.append(_buttons.inside)
	for item in [["top", "Cut open"], ["air", "Show air"]]:
		_buttons[item[0]] = _switch(row, item[1], 84, func(_on: bool): _cut())
		_ship_only.append(_buttons[item[0]])
	for item in [["doors", "Close doors"], ["valves", "Shut fuel valves"], ["engines", "Stop engines"]]:
		_buttons[item[0]] = _switch(row, item[1], 92, func(on: bool):
			_orders[item[0]] = on
			link.send("orders %d %d %d" % [int(_orders.doors), int(_orders.valves), int(not _orders.engines)]))
		_ship_only.append(_buttons[item[0]])
	var out := _button(row, "Abandon ship", 92)
	out.pressed.connect(func(): link.send("abandon"))
	_ship_only.append(out)
	_build_game(layer)


func _build_game(layer: CanvasLayer) -> void:
	layer.add_child(_bridge)
	_bridge.marks = _marks
	_bridge.order.connect(func(what: int, which: int): link.send("order %d %d" % [what, which]))
	_bridge.answer.connect(func(call: int, which: int): link.send("answer %d %d" % [call, which]))
	_bridge.picked.connect(func(r: int): _bridge.choose(r))
	_bridge.hold.connect(func(on: bool): if not _step: link.send("pause %d" % int(on)))
	_bridge.bound.connect(func(on: bool): link.send("laws %d" % int(on)))
	_bridge.hurry.connect(func(on: bool): link.send("hurry %d" % int(on)))
	_bridge.outside.connect(func(on: bool): _look_in(not on))
	_bridge.again.connect(func(other: bool): _save_ship(true, other))
	_bridge.menu.connect(_show_menu)
	_bridge.play.connect(func(hit: int, level: int, watch: bool):
		_hit = hit
		_level = level
		if _bridge.guided:
			_aim = "Fuel"
		link.send("adviser %d" % int(watch))
		_save_ship())
	_bridge.centre.connect(_centre)
	_bridge.looked.connect(func(r: int):
		if _bridge.training.now >= 0:
			link.send("look %d" % r))
	_bridge.train.connect(_train)
	_bridge.free_play.connect(func():
		_menu_up = false
		link.send("adviser 0")
		link.send("pause 0")
		_hit = 0
		_start(false))


## The list of what hits the ship, and buttons for its three sizes.
func _hit_choice(into: Control) -> void:
	var go := func():
		if not _game and not _can:
			_start(false)
	var list := OptionButton.new()
	list.focus_mode = Control.FOCUS_NONE
	list.add_theme_font_size_override("font_size", 14)
	list.custom_minimum_size.y = 28
	for text in HITS:
		list.add_item(text)
	list.fit_to_longest_item = false
	list.custom_minimum_size.x = 132
	into.add_child(list)
	_hit_lists.append(list)
	list.item_selected.connect(func(i: int):
		_hit = i
		_show_hit()
		go.call())
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 3)
	into.add_child(row)
	var together := ButtonGroup.new()
	for i in 3:
		var b := _button(row, "", 42)
		b.custom_minimum_size.y = 28
		b.add_theme_font_size_override("font_size", 13)
		b.toggle_mode = true
		b.button_group = together
		b.pressed.connect(func():
			_level = i
			if _hit == 0:
				_sliders.speed.value = RAMS[i]
			_show_hit()
			go.call())
		_level_buttons.append([b, i])
	_show_hit()


func _show_hit() -> void:
	for l in _hit_lists:
		l.select(_hit)
	for b in _level_buttons:
		b[0].text = LEVELS[_hit][b[1]]
		b[0].set_pressed_no_signal(b[1] == _level)
	for c in _ram_only:
		c.visible = _hit == 0 and not _can


func _row(rows: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 9)
	rows.add_child(row)
	return row


func _button(row: Control, text: String, width: int) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size = Vector2(width, 34)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_size_override("font_size", 14)
	row.add_child(b)
	return b


func _switch(row: Control, text: String, width: int, act: Callable) -> Button:
	var b := _button(row, text, width)
	b.toggle_mode = true
	b.toggled.connect(act)
	return b


func _column(row: Control, title: String, group: Array[Control]) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 0)
	var label := Label.new()
	label.name = "Title"
	label.text = title
	label.add_theme_font_size_override("font_size", 12)
	box.add_child(label)
	row.add_child(box)
	group.append(box)
	return box


func _choice(row: Control, title: String, names: Array, start: int, act: Callable, group: Array[Control] = []) -> void:
	var box := HBoxContainer.new()
	box.add_theme_constant_override("separation", 3)
	_column(row, title, group).add_child(box)
	var together := ButtonGroup.new()
	for i in names.size():
		var b := _button(box, names[i], 10)
		b.custom_minimum_size.y = 26
		b.add_theme_font_size_override("font_size", 13)
		b.toggle_mode = true
		b.button_group = together
		b.button_pressed = i == start
		b.pressed.connect(act.bind(i))


## Like _choice, but folded into one button.
func _list(row: Control, title: String, names: Array, start: int, act: Callable, group: Array[Control] = []) -> void:
	var list := OptionButton.new()
	list.focus_mode = Control.FOCUS_NONE
	list.add_theme_font_size_override("font_size", 13)
	list.custom_minimum_size.y = 28
	for text in names:
		list.add_item(text)
	list.select(start)
	list.item_selected.connect(act)
	_column(row, title, group).add_child(list)


func _slider(row: Control, title: String, low: float, high: float, step: float, start: float, form: String, group: Array[Control]) -> HSlider:
	var box := _column(row, title, group)
	box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var label: Label = box.get_node("Title")
	var s := HSlider.new()
	s.min_value = low
	s.max_value = high
	s.step = step
	s.custom_minimum_size = Vector2(80, 24)
	s.focus_mode = Control.FOCUS_NONE
	var show_value := func(v: float): label.text = title + ": " + form % v
	s.value_changed.connect(show_value)
	s.value = start
	show_value.call(start)
	box.add_child(s)
	return s
