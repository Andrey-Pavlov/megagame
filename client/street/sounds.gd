extends Node
## Simple sounds made from noise, so no sound files are needed. In slow motion
## they are lower and longer.

const Acoustics := preload("res://street/acoustics.gd")
const RATE := 22050

## Everything that can sound at once, in three groups, so that twenty rifles never cut
## off a voice: what is heard in the head, what comes from a place, and voices. Each:
## {p = player, loud = how loud it is for the ear (dB), pitch = without slow motion}.
var _groups := {near = [], around = [], voices = [], words = []}
## How many a group has. Full: the quietest one makes room, if it is quieter.
const MOST := {near = 16, around = 26, voices = 7, words = 5}
## The same past real walls, where each one costs more.
const MOST_REAL := {around = 14, voices = 5, words = 4}
## As loud as it gets up to this distance (metres).
const CLOSE := {around = 9.0, voices = 6.0, words = 6.0}
## The sound of the television begins in front of its screen, on the side of the sofa.
const LOUDSPEAKER := Vector3(-0.15, 0.0, 0.0)
## Quieter than this nobody hears in a battle (dB).
const FAINT := -34.0
var _slower := 1.0
var _hit_at := 0
var _said_at := {}
var _shot: AudioStreamWAV
## The same from far away: the sharp part is gone, the rumble stays.
var _far_shot: AudioStreamWAV
var _thud: AudioStreamWAV
var _clang: AudioStreamWAV
var _glass: AudioStreamWAV
var _landed_at := 0
var _boom: AudioStreamWAV
var _hum: AudioStreamPlayer
var _fire: AudioStreamPlayer


## The world goes through a filter of its own, so that ears can go bad.
var _muffle := AudioEffectLowPassFilter.new()
var _ring: AudioStreamPlayer
var _voices := {}
var _spoken := {}
var _waiting: Array[Dictionary] = []
var _last_voice := {}
## Every kind of voice, and how loud it is (decibels). The recordings are as loud as they
## can be from start to end, and a shot only is for a moment, so they are far below it.
const LOUD := {scream = -7.0, shriek = -6.0, yelp = -9.0, shout = -11.0, muffled = -15.0, moan = -16.0, gurgle = -15.0, grunt = -14.0,
	cough = -15.0, strain = -14.0, wheeze = -18.0, sob = -15.0, gasp = -16.0, whimper = -18.0, rattle = -20.0}
var _click: AudioStreamWAV
## Twenty rifles together are much louder than one: this much is turned down (dB).
const CROWDED := 3.0
var _breaths: Array[AudioStreamWAV] = []
var _breathed := 0
## Walls that muffle and places that echo, if somebody wants them.
var acoustics: Node
## Shots without the echo that is made up: the real walls send one back.
var _dry_shot: AudioStreamWAV
var _dry_far: AudioStreamWAV
## What plays in the house until somebody shoots it.
var television: AudioStreamPlayer3D
var _screen := -1
## Where the programme is (seconds).
var _programme := 0.0


func _ready() -> void:
	if AudioServer.get_bus_index("World") < 0:
		AudioServer.add_bus()
		AudioServer.set_bus_name(AudioServer.bus_count - 1, "World")
	var bus := AudioServer.get_bus_index("World")
	while AudioServer.get_bus_effect_count(bus):
		AudioServer.remove_bus_effect(bus, 0)
	_muffle.cutoff_hz = 20000.0
	AudioServer.add_bus_effect(bus, _muffle)
	AudioServer.set_bus_volume_db(bus, 0.0)
	# However much happens at once, the speakers never crackle.
	if AudioServer.get_bus_effect_count(0) == 0:
		var limit := AudioEffectHardLimiter.new()
		limit.ceiling_db = -1.0
		AudioServer.add_bus_effect(0, limit)
	for i in MOST.near:
		var p := AudioStreamPlayer.new()
		p.bus = "World"
		add_child(p)
		_groups.near.append({p = p, loud = 0.0, pitch = 1.0})
	_shot = _rifle(0.35)
	_far_shot = _rifle(0.06)
	_dry_shot = _rifle(0.35, false)
	_dry_far = _rifle(0.06, false)
	_thud = _noise(0.14, 35.0, 0.10, 130.0, 0.6)
	_clang = _noise(0.22, 22.0, 0.55, 1450.0, 0.55)
	_boom = _noise(1.6, 3.2, 0.10, 48.0, 1.0)
	_hum = AudioStreamPlayer.new()
	var wave := _noise(0.5, 0.0, 0.5, 220.0, 0.35)
	wave.loop_mode = AudioStreamWAV.LOOP_FORWARD
	wave.loop_end = int(0.5 * RATE)
	_hum.stream = wave
	_hum.volume_db = -16.0
	_hum.bus = "World"
	add_child(_hum)
	_fire = AudioStreamPlayer.new()
	_fire.stream = _roar()
	_fire.bus = "World"
	add_child(_fire)
	_glass = _noise(0.5, 8.0, 0.95, 3900.0, 0.35)
	_breaths = [_sigh(0.42, 0.30), _sigh(0.50, 0.14)]


## Fading noise plus a tone. `bright`: 0 dull, 1 hissing.
func _noise(length: float, fade: float, bright: float, tone: float, loud: float) -> AudioStreamWAV:
	var data := PackedByteArray()
	var count := int(length * RATE)
	data.resize(count * 2)
	var held := 0.0
	for i in count:
		var t := float(i) / RATE
		held = lerpf(held, randf_range(-1, 1), bright)
		var v := (held * 0.8 + sin(TAU * tone * t * (1.0 - 0.6 * t / length)) * 0.45) * exp(-fade * t) * loud
		data.encode_s16(i * 2, int(clampf(v, -1, 1) * 32000))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = RATE
	w.data = data
	return w


## A shot: a crack, a thump, and what the houses send back.
func _rifle(bright: float, echoes := true) -> AudioStreamWAV:
	var count := int(0.75 * RATE)
	var out := PackedFloat32Array()
	out.resize(count)
	var held := 0.0
	var dull := 0.0
	for i in count:
		var t := float(i) / RATE
		var n := randf_range(-1, 1)
		held = lerpf(held, n, bright)
		dull = lerpf(dull, n, 0.07)
		var crack := n * exp(-t * 420.0) * bright * 2.0
		var body := held * exp(-t * 42.0) * 1.5
		var thump := sin(TAU * (62.0 * t + 1.9 * (1.0 - exp(-t * 32.0)))) * exp(-t * 19.0) * 0.75
		var tail := dull * exp(-t * 6.5) * 0.9 if echoes else 0.0
		out[i] = crack + body + thump + tail
	# Back from the walls, twice.
	for echo in [[0.083, 0.20], [0.171, 0.11]] if echoes else []:
		var late := int(echo[0] * RATE)
		for i in range(count - 1, late, -1):
			out[i] += out[i - late] * echo[1]
	var data := PackedByteArray()
	data.resize(count * 2)
	for i in count:
		# Loud parts get rounder instead of being cut off, and the end is silent.
		var v := tanh(out[i] * 1.1) * 0.92 * minf(1.0, float(count - i) / 1500.0)
		data.encode_s16(i * 2, int(v * 32000))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = RATE
	w.data = data
	return w


## Air that rushes through a mouth: it swells and fades. In is brighter than out.
func _sigh(length: float, bright: float) -> AudioStreamWAV:
	var w := _noise(length, 0.0, bright, 0.0, 0.8)
	var data := w.data
	var count := data.size() / 2
	for i in count:
		data.encode_s16(i * 2, int(data.decode_s16(i * 2) * pow(sin(PI * i / count), 1.5)))
	w.data = data
	return w


func breath(tired: float, slower: float) -> void:
	_breathed = 1 - _breathed
	_play(_breaths[_breathed], lerpf(-26.0, -10.0, clampf(tired, 0.0, 1.0)), slower)


## A low roar with crackles in it, that goes on without a seam.
func _roar() -> AudioStreamWAV:
	var w := _noise(2.0, 0.0, 0.05, 0.0, 1.0)
	var data := w.data
	for n in 26:
		var at := randi_range(0, 2 * RATE - 700)
		var loud := randf_range(0.1, 0.5)
		for i in 600:
			var v := data.decode_s16((at + i) * 2) / 32000.0 + randf_range(-1, 1) * loud * exp(-i / 70.0)
			data.encode_s16((at + i) * 2, int(clampf(v, -1, 1) * 32000))
	w.data = data
	w.loop_mode = AudioStreamWAV.LOOP_FORWARD
	w.loop_end = 2 * RATE
	return w


## loud: 0 is no fire at all.
func fire(loud: float, _slow: float) -> void:
	if _fire.playing != (loud > 0.001):
		_fire.playing = loud > 0.001
	_fire.volume_db = linear_to_db(clampf(loud, 0.001, 0.7)) - 6.0
	_fire.pitch_scale = _low(false)


## One that is free, or the quietest one if that is quieter than the new sound. None:
## nobody would hear it among all the others.
func _free(group: String, loud: float) -> Dictionary:
	var best := {}
	for one in _groups[group]:
		if not one.p.playing:
			best = one
			break
		if best.is_empty() or one.loud < best.loud:
			best = one
	if best.is_empty() or best.p.playing and best.loud > loud - 2.0:
		return {}
	best.loud = loud
	return best


## How much lower everything sounds in slow motion. Voices change less: far too low they
## are only a drone.
func _low(voice: bool) -> float:
	if voice:
		return clampf(1.0 - 0.16 * log(_slower) / log(2.0), 0.62, 1.0)
	return clampf(1.0 - 0.30 * log(_slower) / log(2.0), 0.35, 1.0)


## Every picture: what already sounds follows the slow motion.
func follow(slower: float, delta: float) -> void:
	_slower = lerpf(_slower, clampf(slower, 1.0, 20.0), 1.0 - exp(-9.0 * delta))
	for group in _groups:
		for one in _groups[group]:
			if one.p.playing:
				one.p.pitch_scale = one.pitch * _low(group in ["voices", "words"])
	# The recordings hold many lines in a row: stop after this one.
	for one in _groups.words:
		one.left -= delta * one.p.pitch_scale
		if one.p.playing and one.left <= 0.0:
			# Once: the library lets the echo ring out, and begins that anew every time.
			one.left = INF
			one.p.stop()
	for w in _waiting.duplicate():
		w.left -= delta / sqrt(_slower)
		if w.left <= 0.0:
			_waiting.erase(w)
			_say(w)


func _play(s: AudioStream, volume: float, _slow: float, pitch := 1.0) -> void:
	var one := _free("near", volume)
	if one.is_empty():
		return
	one.pitch = randf_range(0.94, 1.06) * pitch
	one.p.stream = s
	one.p.volume_db = volume
	one.p.pitch_scale = one.pitch * _low(false)
	one.p.play()


## Do walls and rooms count now?
func real() -> bool:
	return acoustics != null and acoustics.mode != Acoustics.OFF


## mode: see acoustics.gd. Nothing happens without the library.
func travel(mode: int, ear: Camera3D, solids: Node3D) -> void:
	if not Acoustics.there():
		return
	if acoustics == null:
		acoustics = Acoustics.new()
		acoustics.solids = solids
		add_child(acoustics)
		acoustics.start(ear)
	var was: int = acoustics.mode
	acoustics.use(mode)
	if was == Acoustics.OFF and mode != Acoustics.OFF:
		acoustics.build()
	solids.watcher = acoustics.touch if mode != Acoustics.OFF else Callable()
	prepare_places()
	if television:
		_television_set()


## It stands in the house and plays. screen: the solid that must stay whole.
func switch_on(screen: int, at: Vector3) -> void:
	_screen = screen
	if television == null:
		_television_set()
	television.position = at + LOUDSPEAKER


func _television_set() -> void:
	var at := Vector3.ZERO
	if television:
		at = television.position
		television.queue_free()
	television = _place(4.0)
	television.volume_db = -3.0
	var s: AudioStreamOggVorbis = load("res://street/voices/television.ogg").duplicate()
	s.loop = true
	television.stream = s
	television.position = at


## Whatever stands may fall, and the sound comes along.
func carry(solids: Node3D, delta: float) -> void:
	if television and _screen != -1:
		television.pitch_scale = _low(false)
		_programme = fmod(_programme + delta * television.pitch_scale, 33.0)
		# The library stops it while it is being switched on or off.
		if not television.playing and (not real() or acoustics.awake()):
			television.play(_programme)
		var body: Dictionary = solids.body_of(_screen)
		if not body.is_empty():
			television.position = body.to * (solids.middle_of(_screen) + LOUDSPEAKER - body.middle)


func broken(id: int) -> void:
	if id == _screen:
		switch_off()


func switch_off() -> void:
	_screen = -1
	if television:
		television.stop()


## Plays from a place.
func _place(close: float) -> AudioStreamPlayer3D:
	var p: AudioStreamPlayer3D = acoustics.player(close) if real() else AudioStreamPlayer3D.new()
	p.bus = "World"
	p.unit_size = close
	p.max_distance = 200.0
	p.max_db = 0.0
	p.attenuation_filter_cutoff_hz = 9000.0
	add_child(p)
	return p


## powder: how much of it burnt, in kilograms. More of it sounds louder and deeper.
func shot(slower: float, powder := 0.0016, at := Vector3.INF) -> void:
	if real() and at.is_finite():
		_play_at(_dry_shot, at, 4.0 + _louder(powder), randf_range(0.94, 1.06) * _deeper(powder))
		return
	_play(_shot, -1.0 + _louder(powder), slower, _deeper(powder))


func _louder(powder: float) -> float:
	return clampf(4.0 * log(maxf(powder, 1e-4) / 0.0016) / log(10.0), -4.0, 5.0)


func _deeper(powder: float) -> float:
	return clampf(pow(0.0016 / maxf(powder, 1e-4), 0.22), 0.55, 1.25)


func blast(distance: float, slower: float, at := Vector3.INF) -> void:
	if real() and at.is_finite():
		_play_at(_boom, at, 2.0, 1.0)
		return
	_play(_boom, 2.0 - 9.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


func beam(on: bool) -> void:
	if _hum.playing != on:
		_hum.playing = on


func hit(stuff: String, distance: float, slower: float, at := Vector3.INF) -> void:
	# Chips fly from everywhere at once; one sound in a moment is enough.
	var now := Time.get_ticks_msec()
	if now - _hit_at < 40 or distance > 45.0:
		return
	_hit_at = now
	var metal := stuff.ends_with("steel") or stuff in ["cast iron", "aluminium"]
	if real() and at.is_finite():
		_play_at(_clang if metal else _thud, at, -14.0, randf_range(0.94, 1.06))
		return
	_play(_clang if metal else _thud, -10.0 - 8.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0) * 2.0, slower)


func glass(distance: float, slower: float, at := Vector3.INF) -> void:
	if real() and at.is_finite():
		_play_at(_glass, at, -12.0, randf_range(0.94, 1.06))
		return
	_play(_glass, -8.0 - 16.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


## Something came down. Many small bits together do not need a sound each.
func landed(weight: float, distance: float, slower: float, at := Vector3.INF) -> void:
	var now := Time.get_ticks_msec()
	if now - _landed_at < 45:
		return
	_landed_at = now
	var loud := clampf(4.0 * log(weight + 0.2) / log(10.0), -8.0, 6.0)
	if real() and at.is_finite():
		_play_at(_thud, at, -18.0 + loud, randf_range(0.94, 1.06))
		return
	_play(_thud, -14.0 + loud - 16.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


# ---- sounds that come from a place, and voices ----

func prepare_places() -> void:
	for group in CLOSE:
		for one in _groups[group]:
			one.p.queue_free()
		_groups[group].clear()
		for i in (MOST_REAL if real() else MOST)[group]:
			_groups[group].append({p = _place(CLOSE[group]), loud = 0.0, pitch = 1.0, left = 0.0, what = null})


## Makes the extra sounds next to the drawing; it takes a moment.
func prepare_battle() -> void:
	_click = _noise(0.05, 90.0, 0.8, 2400.0, 0.5)
	_ring = AudioStreamPlayer.new()
	var wave := _noise(1.0, 0.0, 0.5, 0.0, 0.0)
	var data := wave.data
	for i in RATE:
		data.encode_s16(i * 2, int((sin(TAU * 4200.0 * i / RATE) * 0.7 + sin(TAU * 4207.0 * i / RATE) * 0.3) * 9000))
	wave.data = data
	wave.loop_mode = AudioStreamWAV.LOOP_FORWARD
	wave.loop_end = RATE
	_ring.stream = wave
	add_child(_ring)
	_load_voices()


## Made beforehand by tools/voices.py: kind_number.wav.
func _load_voices() -> void:
	for kind in LOUD:
		var all: Array[AudioStream] = []
		while ResourceLoader.exists("res://street/voices/%s_%d.wav" % [kind, all.size()]):
			all.append(load("res://street/voices/%s_%d.wav" % [kind, all.size()]))
		_voices[kind] = all
	# Made by tools/speak.py: all lines of one voice in a row.
	for name in ["en_0", "en_1", "ru_0", "ru_1"]:
		_spoken[name] = load("res://street/voices/spoken_%s.ogg" % name)


func _play_at(s: AudioStream, at: Vector3, volume: float, pitch: float, group := "around", from := 0.0) -> Dictionary:
	var ear := get_viewport().get_camera_3d()
	var size: float = CLOSE[group]
	var far := ear.global_position.distance_to(at) if ear else size
	var loud := volume - 20.0 * log(maxf(far / size, 1.0)) / log(10.0)
	if loud < FAINT:
		return {}
	var one := _free(group, loud)
	if one.is_empty():
		return {}
	one.pitch = pitch
	one.what = s
	one.p.stream = s
	one.p.position = at
	one.p.volume_db = volume
	one.p.pitch_scale = pitch * _low(group in ["voices", "words"])
	one.p.play(from)
	return one


func shot_at(at: Vector3, _slow: float, powder := 0.0016) -> void:
	var ear := get_viewport().get_camera_3d()
	var far := ear != null and ear.global_position.distance_to(at) > 28.0
	_play_at((_dry_far if far else _dry_shot) if real() else (_far_shot if far else _shot), at, _louder(powder), randf_range(0.92, 1.08) * _deeper(powder))


func clang_at(at: Vector3, _slow: float) -> void:
	_play_at(_clang, at, -6.0, randf_range(0.8, 1.2))


func click_at(at: Vector3, _slow: float) -> void:
	_play_at(_click, at, -10.0, randf_range(0.8, 1.2))


## kind: one of LOUD.
func voice(kind: String, at: Vector3, clear: float, pitch: float, _slow: float) -> void:
	if clear < 0.55 and kind in ["scream", "shriek", "shout", "yelp", "moan", "strain", "sob"]:
		kind = "muffled"
	if not _voices.has(kind) or _voices[kind].is_empty():
		return
	# Twenty people who call at once are noise: the same kind waits a moment, unless it is
	# right here.
	var now := Time.get_ticks_msec()
	var ear := get_viewport().get_camera_3d()
	if now - _said_at.get(kind, -9999) < 900 and ear and ear.global_position.distance_to(at) > 7.0:
		return
	_said_at[kind] = now
	# Never the same one twice in a row.
	var n: int = randi_range(0, _voices[kind].size() - 1)
	if n == _last_voice.get(kind, -1):
		n = (n + 1) % _voices[kind].size()
	_last_voice[kind] = n
	_play_at(_voices[kind][n], at, LOUD[kind], pitch * randf_range(0.93, 1.07), "voices")


## Real words. line: language, voice, where they begin in the recording, how long they take.
## after: seconds until they come, when there is a cry first.
func say(line: Array, at: Vector3, loud: float, pitch: float, after: float) -> void:
	if _waiting.size() < 6:
		_waiting.append({line = line, at = at, loud = loud, pitch = pitch, left = after})


func _say(w: Dictionary) -> void:
	var name := "%s_%d" % [w.line[0], w.line[1]]
	if not _spoken.has(name):
		return
	var one := _play_at(_spoken[name], w.at, w.loud, w.pitch * randf_range(0.97, 1.03), "words", w.line[2])
	if not one.is_empty():
		one.left = w.line[3] + 0.04


## hearing: 1 is good. ringing: seconds left.
func ears(hearing: float, ringing: float) -> void:
	_muffle.cutoff_hz = lerpf(260.0, 20000.0, hearing * hearing)
	AudioServer.set_bus_volume_db(AudioServer.get_bus_index("World"), linear_to_db(clampf(0.15 + hearing, 0.0, 1.0)) - CROWDED)
	var loud := clampf(ringing / 14.0, 0.0, 1.0)
	if _ring.playing != (loud > 0.01):
		_ring.playing = loud > 0.01
	_ring.volume_db = linear_to_db(maxf(loud, 0.001)) - 24.0
