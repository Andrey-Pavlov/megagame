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


func _ready() -> void:
	for i in 10:
		var p := AudioStreamPlayer.new()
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
