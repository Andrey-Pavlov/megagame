extends Node
## All sounds are worked out here at the start, so there are no sound files.

const RATE := 22050
var clips := {}
var voices: Array[AudioStreamPlayer] = []
var last := {}


func _ready() -> void:
	# name: [notes in Hz, seconds per note, how fast it fades, noise, loudness]
	_make("heal", [660.0, 990.0], 0.07, 9.0, 0.0, 0.16)
	_make("atone", [880.0], 0.09, 22.0, 0.0, 0.05)
	_make("shield", [330.0, 495.0, 660.0], 0.05, 7.0, 0.05, 0.22)
	_make("holy", [520.0, 780.0], 0.06, 12.0, 0.25, 0.2)
	_make("purify", [780.0, 1040.0, 1560.0], 0.05, 8.0, 0.0, 0.2)
	_make("power", [220.0, 330.0, 440.0, 660.0], 0.08, 4.0, 0.05, 0.28)
	_make("hit", [110.0], 0.1, 24.0, 0.6, 0.12)
	_make("heavy", [62.0, 48.0], 0.18, 7.0, 0.5, 0.5)
	_make("warn", [392.0, 392.0], 0.11, 9.0, 0.0, 0.25)
	_make("toll", [98.0, 98.0], 0.8, 2.2, 0.03, 0.55)
	_make("death", [290.0, 230.0, 170.0], 0.16, 5.0, 0.1, 0.35)
	_make("curse", [1046.0, 740.0, 1046.0], 0.07, 9.0, 0.0, 0.24)
	_make("no", [150.0], 0.08, 14.0, 0.0, 0.14)
	_make("won", [392.0, 494.0, 587.0, 784.0], 0.14, 3.0, 0.0, 0.3)
	_make("lost", [196.0, 185.0, 147.0], 0.3, 3.0, 0.05, 0.35)
	_make("tick", [1200.0], 0.03, 60.0, 0.1, 0.07)
	_make("warm", [392.0], 0.1, 5.0, 0.0, 0.2)
	_make("ward", [523.0], 0.1, 5.0, 0.0, 0.2)
	_make("sharp", [659.0], 0.1, 6.0, 0.06, 0.18)
	_make("chorus", [392.0, 523.0, 659.0], 0.02, 3.0, 0.0, 0.14)
	_make("clock", [740.0, 590.0, 470.0], 0.06, 10.0, 0.0, 0.18)
	_make("loot", [440.0, 554.0], 0.07, 7.0, 0.05, 0.2)
	_make("loot_rare", [523.0, 659.0, 784.0], 0.08, 5.0, 0.0, 0.24)
	_make("loot_epic", [440.0, 554.0, 659.0, 880.0, 1109.0], 0.08, 3.5, 0.0, 0.24)
	_make("legend", [262.0, 392.0, 523.0, 659.0, 784.0, 1046.0, 1318.0], 0.1, 1.8, 0.0, 0.24)
	_make("level", [587.0, 740.0, 880.0, 1175.0], 0.09, 3.0, 0.0, 0.22)
	for i in 14:
		var p := AudioStreamPlayer.new()
		add_child(p)
		voices.append(p)


func _make(key: String, notes: Array, each: float, fade: float, noise: float, loud: float) -> void:
	var total := each * notes.size() + 3.0 / fade
	var data := PackedByteArray()
	data.resize(int(total * RATE) * 2)
	for i in data.size() / 2:
		var t := float(i) / RATE
		var v := 0.0
		for n in notes.size():
			var at: float = t - n * each
			if at < 0:
				continue
			var f: float = notes[n]
			var env: float = minf(at * 200, 1.0) * exp(-at * fade)
			v += env * (sin(TAU * f * at) + 0.35 * sin(TAU * f * 2.0 * at) + 0.18 * sin(TAU * f * 2.76 * at)) * (1 - noise)
			v += env * randf_range(-1, 1) * noise
		data.encode_s16(i * 2, int(clampf(v * loud, -1, 1) * 32000))
	var clip := AudioStreamWAV.new()
	clip.format = AudioStreamWAV.FORMAT_16_BITS
	clip.mix_rate = RATE
	clip.data = data
	clips[key] = clip


func play(key: String, pitch := 1.0) -> void:
	var now := Time.get_ticks_msec()
	if now - last.get(key, -1000) < 60:
		return
	last[key] = now
	for p in voices:
		if not p.playing:
			p.stream = clips[key]
			p.pitch_scale = pitch
			p.play()
			return
