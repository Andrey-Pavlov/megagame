extends Node
## Simple sounds made from noise, so no sound files are needed. In slow motion
## they are lower and longer.

const RATE := 22050

var _players: Array[AudioStreamPlayer] = []
var _next := 0
var _shot: AudioStreamWAV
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
var _around: Array[AudioStreamPlayer3D] = []
var _next_around := 0
var _voices := {}
var _click: AudioStreamWAV
## Twenty rifles together are much louder than one: this much is turned down (dB).
const CROWDED := 9.0
var _breaths: Array[AudioStreamWAV] = []
var _breathed := 0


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
	for i in 10:
		var p := AudioStreamPlayer.new()
		p.bus = "World"
		add_child(p)
		_players.append(p)
	_shot = _noise(0.45, 11.0, 0.28, 95.0, 0.9)
	_thud = _noise(0.14, 35.0, 0.10, 130.0, 0.6)
	_clang = _noise(0.22, 22.0, 0.55, 1450.0, 0.55)
	_boom = _noise(1.6, 3.2, 0.10, 48.0, 1.0)
	_hum = AudioStreamPlayer.new()
	var wave := _noise(0.5, 0.0, 0.5, 220.0, 0.35)
	wave.loop_mode = AudioStreamWAV.LOOP_FORWARD
	wave.loop_end = int(0.5 * RATE)
	_hum.stream = wave
	_hum.volume_db = -16.0
	add_child(_hum)
	_fire = AudioStreamPlayer.new()
	_fire.stream = _roar()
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
func fire(loud: float, slower: float) -> void:
	if _fire.playing != (loud > 0.001):
		_fire.playing = loud > 0.001
	_fire.volume_db = linear_to_db(clampf(loud, 0.001, 0.7))
	_fire.pitch_scale = 0.4 if slower > 1.5 else 1.0


func _play(s: AudioStream, volume: float, slower: float) -> void:
	_next = (_next + 1) % _players.size()
	var p := _players[_next]
	p.stream = s
	p.volume_db = volume
	p.pitch_scale = (0.35 if slower > 1.5 else 1.0) * randf_range(0.94, 1.06)
	p.play()


func shot(slower: float) -> void:
	_play(_shot, -7.0, slower)


func blast(distance: float, slower: float) -> void:
	_play(_boom, 2.0 - 9.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


func beam(on: bool) -> void:
	if _hum.playing != on:
		_hum.playing = on


func hit(stuff: String, distance: float, slower: float) -> void:
	var metal := stuff.ends_with("steel") or stuff in ["cast iron", "aluminium"]
	_play(_clang if metal else _thud, -10.0 - 8.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0) * 2.0, slower)


func glass(distance: float, slower: float) -> void:
	_play(_glass, -8.0 - 16.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


## Something came down. Many small bits together do not need a sound each.
func landed(weight: float, distance: float, slower: float) -> void:
	var now := Time.get_ticks_msec()
	if now - _landed_at < 45:
		return
	_landed_at = now
	var loud := clampf(4.0 * log(weight + 0.2) / log(10.0), -8.0, 6.0)
	_play(_thud, -14.0 + loud - 16.0 * log(maxf(distance, 3.0) / 3.0) / log(10.0), slower)


# ---- a battle: sounds that come from a place, and voices ----

## Makes the extra sounds next to the drawing; it takes a moment.
func prepare_battle() -> void:
	for i in 18:
		var p := AudioStreamPlayer3D.new()
		p.bus = "World"
		p.unit_size = 6.0
		p.max_distance = 160.0
		p.attenuation_filter_cutoff_hz = 9000.0
		add_child(p)
		_around.append(p)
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
	WorkerThreadPool.add_task(_make_voices)


func _make_voices() -> void:
	# Vowels are three tones that the mouth lets through best.
	const AH := [820.0, 1250.0, 2700.0]
	const AW := [640.0, 980.0, 2500.0]
	const EH := [580.0, 1750.0, 2500.0]
	const OO := [360.0, 780.0, 2300.0]
	const MM := [260.0, 900.0, 2100.0]
	var made := {
		scream = [_voice(1.5, [330, 560, 610, 540, 380], [AH, AH, AW], 0.30, 0.0), _voice(1.1, [420, 640, 500, 300], [EH, AH, AW], 0.36, 0.0), _voice(1.9, [300, 470, 520, 560, 430, 260], [AW, AH, AH, AW], 0.28, 5.0)],
		moan = [_voice(1.2, [135, 150, 120, 95], [AW, OO], 0.12, 0.0), _voice(0.9, [160, 140, 110], [EH, AW], 0.16, 4.0)],
		grunt = [_voice(0.28, [170, 140, 105], [AW, OO], 0.22, 0.0), _voice(0.22, [150, 120], [EH, OO], 0.25, 0.0)],
		gurgle = [_voice(1.3, [95, 110, 85], [OO, MM], 0.55, 17.0), _voice(1.0, [80, 90, 70], [MM, OO], 0.6, 23.0)],
		muffled = [_voice(1.3, [280, 430, 460, 330], [MM, OO, MM], 0.25, 9.0), _voice(1.0, [240, 380, 260], [MM, MM], 0.3, 12.0)],
		shout = [_voice(0.55, [230, 290, 180, 270, 200], [EH, AH, OO, AW], 0.2, 0.0), _voice(0.45, [250, 310, 240], [AH, EH], 0.2, 0.0), _voice(0.7, [220, 280, 230, 300, 210], [OO, EH, AW, AH], 0.2, 0.0)],
	}
	(func() -> void: _voices = made).call_deferred()


## A throat and a mouth: pulses at the height of the voice through three filters.
## `rough`: share of hiss. `shiver`: how often per second the voice breaks.
func _voice(length: float, heights: Array, vowels: Array, rough: float, shiver: float) -> AudioStreamWAV:
	const SLOW := 16000
	var count := int(length * SLOW)
	var data := PackedByteArray()
	data.resize(count * 2)
	var phase := 0.0
	var a := [0.0, 0.0, 0.0]
	var b := [0.0, 0.0, 0.0]
	var luck := RandomNumberGenerator.new()
	luck.seed = int(length * 1000) + heights.size()
	var wobble := 0.0
	for i in count:
		var t := float(i) / count
		var h := t * (heights.size() - 1)
		var v := t * (vowels.size() - 1)
		wobble = lerpf(wobble, luck.randf_range(-1, 1), 0.004)
		phase = fposmod(phase + lerpf(heights[int(h)], heights[mini(int(h) + 1, heights.size() - 1)], fposmod(h, 1.0)) * (1.0 + wobble * 1.5) / SLOW, 1.0)
		var push := (1.0 - 2.0 * phase) * (1.0 - rough) + luck.randf_range(-1, 1) * rough
		if shiver > 0.0:
			push *= 0.55 + 0.45 * sin(TAU * shiver * i / SLOW + wobble * 20.0)
		var all := 0.0
		for k in 3:
			var f: float = lerpf(vowels[int(v)][k], vowels[mini(int(v) + 1, vowels.size() - 1)][k], fposmod(v, 1.0))
			var r := exp(-PI * (90.0 + 50.0 * k) / SLOW)
			var y: float = push * (1.0 - r) * 3.0 + 2.0 * r * cos(TAU * f / SLOW) * a[k] - r * r * b[k]
			b[k] = a[k]
			a[k] = y
			all += y * [1.0, 0.7, 0.4][k]
		var loud := minf(t * 18.0, 1.0) * minf((1.0 - t) * 5.0, 1.0)
		data.encode_s16(i * 2, int(clampf(tanh(all * 1.6) * loud, -1, 1) * 26000))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = SLOW
	w.data = data
	return w


func _play_at(s: AudioStream, at: Vector3, volume: float, pitch: float, slower: float) -> void:
	_next_around = (_next_around + 1) % _around.size()
	var p := _around[_next_around]
	p.stream = s
	p.position = at
	p.volume_db = volume
	p.pitch_scale = pitch * (0.35 if slower > 6.0 else (0.6 if slower > 1.7 else 1.0))
	p.play()


func shot_at(at: Vector3, slower: float) -> void:
	_play_at(_shot, at, 1.0, randf_range(0.92, 1.08), slower)


func clang_at(at: Vector3, slower: float) -> void:
	_play_at(_clang, at, 2.0, randf_range(0.8, 1.2), slower)


func click_at(at: Vector3, slower: float) -> void:
	_play_at(_click, at, -4.0, randf_range(0.8, 1.2), slower)


## kind: scream moan grunt gurgle shout.
func voice(kind: String, at: Vector3, clear: float, pitch: float, slower: float) -> void:
	if clear < 0.55 and kind in ["scream", "shout", "moan"]:
		kind = "muffled"
	if not _voices.has(kind):
		return
	_play_at(_voices[kind].pick_random(), at, {scream = 5.0, shout = 3.0, muffled = -1.0, moan = -4.0, gurgle = -3.0, grunt = -4.0}[kind], pitch * randf_range(0.95, 1.05), slower)


## hearing: 1 is good. ringing: seconds left.
func ears(hearing: float, ringing: float) -> void:
	_muffle.cutoff_hz = lerpf(260.0, 20000.0, hearing * hearing)
	AudioServer.set_bus_volume_db(AudioServer.get_bus_index("World"), linear_to_db(clampf(0.15 + hearing, 0.0, 1.0)) - CROWDED)
	var loud := clampf(ringing / 14.0, 0.0, 1.0)
	if _ring.playing != (loud > 0.01):
		_ring.playing = loud > 0.01
	_ring.volume_db = linear_to_db(maxf(loud, 0.001)) - 14.0
