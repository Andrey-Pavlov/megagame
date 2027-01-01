extends Node3D
## Two space ships that collide, and a drink can with a firecracker. Sends how
## it starts and what the crew does; the simulation decides everything else.

const Vessel := preload("res://ships/vessel.gd")
const Dust := preload("res://ships/dust.gd")
const RoomMap := preload("res://ships/room_map.gd")
const Rescue := preload("res://ships/rescue.gd")
const Flying := preload("res://ships/flying.gd")
const Calls := preload("res://ships/calls.gd")
const Report := preload("res://ships/report.gd")
const Models := preload("res://models.gd")
const PAINTS := [Color("8d99a3"), Color("77806a")]
const STRIPES := [Color("c8452a"), Color("d9a53a")]
const AIMS := {"Fuel": -0.45, "Reactor": -0.2, "Middle": 0.1, "Bow": 0.6}
const PACES := [1, 3, 10]
## What can hit the ship, and three sizes of each. After the ship they stand in
## the order of the list of attacks in content/ships.txt.
const HITS := ["Another ship", "Meteor", "Barrage of shells", "Rail shots", "Explosive shells", "Cannon shells"]
const LEVELS := [["30 m/s", "45 m/s", "80 m/s"], ["4 m", "9 m", "20 m"], ["4x", "12x", "30x"], ["3x", "8x", "20x"], ["3x", "8x", "20x"], ["25x", "70x", "160x"]]
const RAMS := [30, 45, 80]
const HOW_TO_PLAY := """You are the computer of this ship, and it is about to be hit.
Save people: keep them in rooms with air, or get them into escape pods.

1.  The model below: drag to turn it. Click a knob on top: shuts all doors through that bulkhead.
2.  Click a room: shuts its doors. The buttons above the model choose what a click does
     (doors, hatches, oxygen, sprinklers) and show those pipes and cables, red where cut.
3.  Right click a burning room: opens its hatch. No air, no fire. People there lose their air too.
4.  Abandon ship: people walk to the pods (P), which takes 20 to 60 seconds.
     Who is near a locker (S) may take a spacesuit and fly out through a hole.

5.  Sprinklers put out a fire, but water carries current. The ventilation feeds all rooms,
     but one hole empties them all through it: stop it. Shut doors shut its flap too.
6.  The crew acts by itself: foam, balloons and plates for holes, extinguishers, doors turned
     by hand. Training and courage differ, and what they do can also make it worse.
7.  People call you by radio (top left, and ! on the map). You can answer every call:
     time slows down for it. Whatever you answer may help, do nothing or make it worse.
     People only know their own room and ask in hope. Damaged sensors lie too:
     compare them with what you see. Afterwards you see what would have been best.

You think in hundredths of a second, so time slows down. Doors need 0.8 s to shut.
You live in the computer rooms (C). Blue lines are your cables. A striped room has
no cable to you or no electricity, and does not listen. Lose both rooms and you are gone.

Yellow dot: person with air.     Red dot: person without.     Thick outline: armour.
Space: pause to think.     F: faster.     Drag: turn.     Wheel: closer."""
const VIEWS := {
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
	"duct_cut": "air duct cut", "water_main_cut": "water main cut", "radiators_gone": "radiators torn off, the reactor cannot cool", "fire_put_out": "crew puts out the fire", "door_stuck": "somebody pulls at a door, the air holds it shut", "jet_stuck": "STEERING JET STUCK, it fires until its tank is empty"}
const PLUGS := ["", "metal plate", "foam", "balloon"]
const PANIC := ["", "somebody in panic opens the hatch", "somebody in panic leaves alone in a pod", "somebody in panic slams a door"]
## The can is drawn a thousand times larger than it is.
const CAN_SCALE := 400.0

@onready var link: Node = $Link

var _ships: Array[Node3D] = []
var _dust: MeshInstance3D = Dust.new()
var _world := Node3D.new()
var _camera := Camera3D.new()
var _lamps: Array[OmniLight3D] = []
var _view := "Impact"
var _turn := 0.0
var _tilt := 0.0
var _away := 100.0
var _look := Vector3.ZERO
var _shift := Vector3.ZERO
var _can := false
## The game "save the ship": you are the computer of ship 2.
var _game := false
var _control := {waiting = 0, left = 0.0, with_air = 0, lost = 0, people = 0, valve = false, escaped = 0, aboard = 0, alarm = false, outside = 0, computers = PackedFloat32Array()}
var _map: Control = Rescue.new()
var _panel := PanelContainer.new()
var _game_panel := PanelContainer.new()
var _facts := Label.new()
var _valve: Button
var _tabs := {}
var _fans: Button
var _abandon: Button
var _faster: Button
var _hit_at := 0.1
## Which of HITS, and which of its three sizes.
var _hit := 0
var _level := 1
var _hit_lists: Array[OptionButton] = []
var _level_buttons := []
var _ram_only: Array[Control] = []
var _flying: Node3D = Flying.new()
var _flashes := []
var _help := PanelContainer.new()
var _helped := false
var _game_pause: Button
var _adviser: Button
var _ending := PanelContainer.new()
var _calls := Calls.new()
var _report := Report.new()
var _verdict := Label.new()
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
var _aim := "Middle"
var _fine := 1
var _sliders := {}
var _orders := {doors = false, valves = false, engines = false}
var _pause: Button
var _buttons := {}
var _tempo := Label.new()
var _story := Label.new()
var _maps: Array[Control] = []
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
			_map.choose(option.trim_prefix("--system="))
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
		if option == "--fine":
			_fine = 2
	_build_space()
	_build_controls()
	for option in _options:
		if option.begins_with("--tick="):
			_tick = float(option.trim_prefix("--tick="))
		if option.begins_with("--cut="):
			_buttons[option.trim_prefix("--cut=")].button_pressed = true
	_choose_view(_view)
	link.connected.connect(func():
		if "--game" in _options:
			if _test:
				link.send("hurry 1")
			if "--adviser" in _options:
				link.send("adviser 1")
				_adviser.set_pressed_no_signal(true)
			_save_ship()
		else:
			_start("--can" in _options)
			if "--abandon" in _options:
				link.send("abandon"))
	link.line_received.connect(_on_line)
	link.failed.connect(_on_failed)
	if _test:
		get_tree().create_timer(300 if "--game" in _options else 60).timeout.connect(func(): _finish_test("too slow", 1))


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
func _save_ship(again := false) -> void:
	if not again:
		_hit_at = AIMS[_aim] if _step or _test else snappedf(randf_range(-0.6, 0.7), 0.01)
	link.send("pace 1")
	if _hit > 0:
		link.send("attack %d %d %d %.4f %.3f %.1f 1 1" % [_hit - 1, _level, 15, PI * 0.5, _hit_at, 0.0])
		return
	link.send("save_ship %d %d %.4f %.3f %.1f %d" % [RAMS[_level], 15, PI * 0.5, _hit_at, 1.5, 1])


func _on_failed(reason: String) -> void:
	_tempo.text = reason
	if _test:
		_finish_test(reason, 1)


func _finish_test(text: String, code: int) -> void:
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
	match w[0]:
		"begin":
			_begin(w[1] == "can", int(w[2]), w[1] == "game")
		"room":
			var s := _ships[int(w[1])]
			var r := int(w[2])
			s.names[r] = w[3].replace("_", " ")
			s.kinds[r] = w[4]
			s.tanks[r] = w[5] == "1"
			s.boxes[r] = [Vector3(float(w[6]), float(w[7]), float(w[8])), Vector3(float(w[9]), float(w[10]), float(w[11]))]
		"hull":
			_ships[int(w[1])].shape(_raw(w[2]).to_int32_array(), _raw(w[3]).to_int32_array(), _vectors(_floats(w[4])))
		"item":
			_kinds.append_array([float(w[3]), float(w[4]), float(w[5]), 0.0, float(w[6]), float(w[7]), float(w[8]), 0.0])
		"stowed":
			var homes := _raw(w[2])
			if not homes.is_empty():
				_ships[int(w[1])].things.setup(_kinds, homes)
		"things":
			_ships[int(w[1])].things.move(_raw(w[2]))
		"corners":
			_ships[int(w[1])].split(_raw(w[2]).to_int32_array())
		"torn":
			_ships[int(w[1])].tear(_floats(w[2]))
		"joints":
			var raw := _raw(w[3])
			_ships[int(w[1])].move(int(w[2]), raw)
			# A few corners are enough to know where the ship is.
			var sum := Vector3.ZERO
			var part := maxi(1, int(w[2]) / 40)
			var n := 0
			for i in range(0, int(w[2]), part):
				sum += Vector3(raw.decode_float(i * 12), raw.decode_float(i * 12 + 4), raw.decode_float(i * 12 + 8))
				n += 1
			_ships[int(w[1])].middle = sum / n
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
			_map.nets[int(w[2])] = _floats(w[3])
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
			_control = {waiting = int(w[2]), left = float(w[3]), with_air = int(w[4]), lost = int(w[5]), people = int(w[6]), valve = w[7] == "1", fans = w[16] == "1",
				escaped = int(w[8]), aboard = int(w[9]), alarm = w[10] == "1", outside = int(w[11]), computers = _floats(w[13])}
			_map.lockers = _floats(w[12])
			_map.computers = _control.computers
			_abandon.disabled = _control.alarm
			_map.rooms = _floats(w[14])
			_map.bulkheads = _floats(w[15])
			_valve.set_pressed_no_signal(_control.valve)
			_fans.set_pressed_no_signal(_control.fans)
		"sensed":
			_map.sensed = _floats(w[1])
			_calls.sensed = _map.sensed
		"call":
			_calls.heard(w, _ships[-1].names, _shown_time)
			_map.calls = _calls.places()
		"crew_story":
			_report.crew(w)
		"moment":
			_report.moment(w, _ships[-1].names)
		"tried":
			_report.tried(w, _floats(w[2]))
			if _test and _compared and int(w[6]) >= 3:
				_finish_test((_verdict.text + _report.text()).replace("\n", " | "), 0)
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
			for m in _maps:
				m.queue_redraw()
			_map.queue_redraw()
		"problem":
			_on_failed(w[1].replace("_", " "))


func _begin(can: bool, count: int, game := false) -> void:
	_game = game
	_panel.visible = not game
	_game_panel.visible = game
	_ending.visible = false
	_verdict.text = ""
	_calls.forget()
	_compared = false
	_report.forget()
	_map.calls = PackedInt32Array()
	for s in _ships:
		s.queue_free()
	_ships.clear()
	_news.clear()
	_kinds.clear()
	_last_news.clear()
	_dust.clear()
	_flying.clear()
	_flashes.clear()
	_ready_to_draw = false
	_can = can
	_world.scale = Vector3.ONE * (CAN_SCALE if can else 1.0)
	for i in count:
		var s: Node3D = Vessel.new()
		_world.add_child(s)
		s.setup(Color("2f8f4e") if can else PAINTS[i], Color("f2efe6") if can else STRIPES[i], can)
		_ships.append(s)
	for i in _maps.size():
		var there := not can and i < count
		_maps[i].ship = _ships[i] if there else null
		_maps[i].visible = there and not game
	for c in _ship_only:
		c.visible = not can
	for c in _can_only:
		c.visible = can
	_show_hit()
	_pause.set_pressed_no_signal(false)
	_game_pause.set_pressed_no_signal(false)
	for name_of in ["doors", "valves", "engines"]:
		_orders[name_of] = false
		_buttons[name_of].set_pressed_no_signal(false)
	if game:
		_map.ship = _ships[-1]
		_map.forget()
	_choose_view(_view)
	if game:
		_turn = -24.0
		_tilt = 40.0
		_away = 135.0
		if _hit > 0:
			_turn = -58.0
	# The panel hides the lower part, so the picture moves up.
	_camera.v_offset = -20.0 if game else 0.0
	_cut()
	_help.visible = false
	if game and not _helped and (not _step or "--help-page" in _options) and not _test:
		_show_help(true)


func _show_help(on: bool) -> void:
	_helped = true
	_help.visible = on
	if not _step:
		link.send("pause %d" % int(on or _game_pause.button_pressed))


func _show_ending(w: PackedStringArray) -> void:
	var who: String = ["You", "Nobody", "Built-in AI"][int(w[1])]
	var line := "%s:  %s points     %s with air and %s in pods, of %s people. %s lost     ship %d%% breathable     engine %s" % [
		who, w[7], w[3], w[8], w[2], w[4], roundi(float(w[5]) * 100), "runs" if w[6] == "1" else "dead"]
	if w[1] == "0":
		_report.real(int(w[3]) + int(w[8]))
		_calls.visible = false
		_verdict.text = line + "\nWorking out what nobody and the built-in AI would have reached..."
	else:
		var lines := _verdict.text.split("\n")
		if w[1] == "1":
			lines[1] = line
		else:
			lines.append(line)
		_verdict.text = "\n".join(lines)
		_compared = w[1] == "2"
		if _test and _compared and _report.finished():
			_finish_test((_verdict.text + _report.text()).replace("\n", " | "), 0)
	_ending.visible = true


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
	if _step and _ending.visible:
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
	_dust.draw_at(_shown_time)
	_flying.draw_at(_shown_time, _clock.time - _shown_time, maxf(_clock.time - _old_time, 0.0005))
	_look = _old_middle.lerp(_new_middle, slide)
	_place_camera()
	_place_lamps()
	_write()
	if _test and _game and not _adviser.button_pressed:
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


## Self-test of the game without the adviser: click a bulkhead line like a
## player, and see whether the simulation has shut it.
func _try_clicking() -> void:
	if _map.bulkheads.is_empty():
		return
	if _map.bulkheads[10] > 0.2:
		_finish_test("a click shut the bulkhead", 0)
	elif _frame_times.size() == 30:
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = true
		click.position = _map.global_position + _map.knob(3)
		click.global_position = click.position
		get_viewport().push_input(click, true)
		var up := click.duplicate()
		up.pressed = false
		get_viewport().push_input(up, true)
	elif _clock.time > 1.5:
		_finish_test("a click did nothing", 1)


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
	# In the game the left side belongs to the radio.
	_story.position.x = get_viewport().get_visible_rect().size.x - 400 if _game else 18.0
	_story.visible = not _ending.visible
	if _game:
		var c: PackedFloat32Array = _control.computers
		var you := ""
		for n in c.size() / 3:
			var text := "gone" if c[n * 3 + 1] < 0.5 else ("works" if c[n * 3 + 2] > 19.9 else "battery %d s" % ceili(c[n * 3 + 2]))
			you += "%s: %s\n" % ["Main computer" if n == 0 else "Backup", text]
		_facts.text = "%s\n%d of %d people have air\n%d in pods, %d away\n%d outside in suits\n%d lost\n\n%.1f s to go%s" % [you,
			_control.with_air, _control.people, _control.aboard, _control.escaped, _control.outside, _control.lost, _control.left,
			"\nThe hit comes soon" if _clock.time < 1.5 else ("\n%d orders under way" % _control.waiting if _control.waiting > 0 else "")]
	for i in mini(_ships.size(), _maps.size()):
		var s: Dictionary = _ships[i].state
		if not _can and not s.is_empty():
			_maps[i].title = "Ship %d   air %d%%   fuel %d%%   %d out%s%s" % [i + 1, roundi(s.air * 100), roundi(s.fuel * 100), s.out,
				"   reactor off" if not s.reactor_on else ("   reactor hot" if s.reactor > 640 else ""), "" if s.engine_on else "   engine off"]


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
	var back := Vector3(0, 0, _away).rotated(Vector3.RIGHT, -deg_to_rad(_tilt)).rotated(Vector3.UP, deg_to_rad(_turn))
	var look := _look + _shift
	_camera.look_at_from_position(look + back, look)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		if event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			_turn -= event.relative.x * 0.3
			_tilt = clampf(_tilt + event.relative.y * 0.3, -88, 88)
		elif event.button_mask & MOUSE_BUTTON_MASK_RIGHT:
			var side := _camera.global_basis
			_shift += (-side.x * event.relative.x + side.y * event.relative.y) * _away * 0.0015
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			_away = maxf(_away * 0.9, 8.0)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			_away = minf(_away * 1.1, 500.0)
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_SPACE:
				if _help.visible:
					_show_help(false)
				elif _game:
					_game_pause.button_pressed = not _game_pause.button_pressed
				else:
					_start(_can)
			KEY_P:
				_pause.button_pressed = not _pause.button_pressed
			KEY_F:
				if _game:
					_faster.button_pressed = not _faster.button_pressed
			KEY_ESCAPE:
				get_tree().change_scene_to_file("res://menu.tscn")


func _cut() -> void:
	for s in _ships:
		s.look("cut_top", 1.4 if _buttons.top.button_pressed and not _can else 1000.0)
		s.look("cut_side", 1.4 if _buttons.side.button_pressed and not _can else 1000.0)
		s.look("show_air", _buttons.air.button_pressed and not _can)


# --- things that never move ---

func _build_space() -> void:
	RenderingServer.set_default_clear_color(Color("05070c"))
	add_child(_world)
	_world.add_child(_dust)
	_world.add_child(_flying)
	_camera.fov = 50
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
	var planet := MeshInstance3D.new()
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
	for i in 2:
		var map: Control = RoomMap.new()
		map.mouse_filter = Control.MOUSE_FILTER_IGNORE
		layer.add_child(map)
		map.set_anchors_preset(Control.PRESET_TOP_RIGHT)
		map.offset_left = -330
		map.offset_top = 10 + i * 140
		_maps.append(map)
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
	_button(row, "Save the ship", 120).pressed.connect(func(): _save_ship())
	_button(row, "Burst can", 90).pressed.connect(func(): _start(true))
	_button(row, "How to play", 100).pressed.connect(func(): _show_help(not _help.visible))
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
	_hit_choice(hits, false)
	_list(row, "Slow motion", ["Automatic", "At least 3×", "At least 10×"], PACES.find(_pace), func(i: int):
		_pace = PACES[i]
		link.send("pace %d" % _pace))
	_list(row, "Camera", VIEWS.keys(), VIEWS.keys().find(_view), func(i: int): _choose_view(VIEWS.keys()[i]))
	for item in [["top", "Cut open top"], ["side", "Cut open side"], ["air", "Show air"]]:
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
	_build_game(layer, style)


func _build_game(layer: CanvasLayer, style: StyleBoxFlat) -> void:
	for p in [_game_panel, _ending, _help]:
		p.add_theme_stylebox_override("panel", style)
		p.visible = false
		layer.add_child(p)
	_game_panel.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	_game_panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	_game_panel.add_child(row)
	var picture := VBoxContainer.new()
	picture.add_theme_constant_override("separation", 0)
	row.add_child(picture)
	var tabs := HBoxContainer.new()
	tabs.add_theme_constant_override("separation", 4)
	picture.add_child(tabs)
	var group := ButtonGroup.new()
	for what in Rescue.SYSTEMS:
		var tab := _switch(tabs, what, 104, func(on: bool): if on: _map.choose(what))
		tab.button_group = group
		tab.set_pressed_no_signal(what == _map.shown)
		_tabs[what] = tab
	picture.add_child(_map)
	_map.order.connect(func(what: int, which: int): link.send("order %d %d" % [what, which]))
	_facts.custom_minimum_size.x = 176
	_facts.add_theme_font_size_override("font_size", 14)
	row.add_child(_facts)
	var act := VBoxContainer.new()
	var other := VBoxContainer.new()
	for column in [act, other]:
		column.add_theme_constant_override("separation", 4)
		row.add_child(column)
	_fans = _switch(act, "Stop ventilation", 132, func(_on: bool): link.send("order 9 0"))
	_valve = _switch(act, "Shut fuel valve", 132, func(_on: bool): link.send("order 3 0"))
	_abandon = _button(act, "Abandon ship", 132)
	_abandon.add_theme_color_override("font_color", Color("ff9a6a"))
	_abandon.pressed.connect(func(): link.send("order 4 0"))
	_game_pause = _switch(other, "Pause to think", 132, func(on: bool): link.send("pause %d" % int(on)))
	_faster = _switch(other, "Faster", 132, func(on: bool): link.send("hurry %d" % int(on)))
	_button(other, "How to play", 132).pressed.connect(func(): _show_help(not _help.visible))
	_adviser = _switch(other, "Computer plays", 132, func(on: bool): link.send("adviser %d" % int(on)))
	_hit_choice(other, true)
	_button(other, "Free play", 132).pressed.connect(func(): _start(false))
	_help.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_help.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_help.offset_top = 8
	var page := VBoxContainer.new()
	page.add_theme_constant_override("separation", 12)
	_help.add_child(page)
	var words := Label.new()
	words.text = HOW_TO_PLAY
	words.add_theme_font_size_override("font_size", 17)
	page.add_child(words)
	_button(page, "Start", 160).pressed.connect(func(): _show_help(false))
	_ending.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_ending.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_ending.offset_top = 8
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 14)
	_ending.add_child(rows)
	_verdict.add_theme_font_size_override("font_size", 18)
	rows.add_child(_verdict)
	rows.add_child(_report)
	layer.add_child(_calls)
	_calls.set_anchors_and_offsets_preset(Control.PRESET_TOP_LEFT)
	_calls.position = Vector2(12, 92)
	_calls.answer.connect(func(call: int, which: int): link.send("answer %d %d" % [call, which]))
	var after := _row(rows)
	_button(after, "Try again", 160).pressed.connect(func(): _save_ship(true))
	_button(after, "New crash", 160).pressed.connect(func(): _save_ship())


## The list of what hits the ship, and buttons for its three sizes.
func _hit_choice(into: Control, game: bool) -> void:
	var go := func():
		if _game == game:
			if game:
				_save_ship()
			elif not _can:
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
