extends CanvasLayer
## Shows one of everything that can ever be drawn, at every picture level, behind
## a cover. The graphics card then has all its programs ready, so that the first
## shot, blast or fire does not make the picture stand still. It also finds out
## which picture level this PC can keep up with.

const EACH := 3
const CLOCKED := 14
const FAST_ENOUGH := 1.0 / 52.0

var s: Node


## Gives the best picture level that was fast enough.
func run() -> int:
	layer = 50
	var cover := ColorRect.new()
	cover.color = Color("1b2126")
	cover.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(cover)
	var text := Label.new()
	text.text = "Getting ready…"
	text.add_theme_font_size_override("font_size", 26)
	text.set_anchors_preset(Control.PRESET_CENTER)
	add_child(text)
	var show := Node3D.new()
	show.position = Vector3(0, 1.4, 5.0)
	s.add_child(show)
	_samples(show)
	while s._me.is_empty():
		await get_tree().process_frame
	if s.battle:
		s.crowd.sample(show)
		s.senses.sample(true)
	s._holds.beam = true
	s._script = {eye = Vector3(1.5, 1.7, 9.5), at = Vector3(0, 1.3, 0)}
	s.smoke.sample(Vector3(-3, 0, -2), Vector3(3, 3, 7))
	var lines_on: bool = s.lines.on
	s.lines.sample(show.position)
	s.fire.sample(show.position)
	for level in s.LEVELS.size():
		s.quality(level)
		for i in EACH:
			s.effects.sample(show.position)
			await get_tree().process_frame
	var best: int = s.LEVELS.size() - 1
	if DisplayServer.get_name() != "headless":
		# From simple to beautiful, until it is too much.
		for level in range(s.LEVELS.size() - 1, -1, -1):
			s.quality(level)
			await _frames(3)
			var begun := Time.get_ticks_usec()
			var most := CLOCKED
			for i in CLOCKED:
				await get_tree().process_frame
				most = i + 1
				if Time.get_ticks_usec() - begun > 600_000:
					break
			if (Time.get_ticks_usec() - begun) * 1e-6 / most > FAST_ENOUGH:
				break
			best = level
	show.queue_free()
	if s.battle:
		s.senses.sample(false)
	s._script = {}
	s.smoke.visible = false
	s.fire.clear()
	s.lines.clear()
	s.lines.show_lines(lines_on)
	s.effects.end_sample()
	s._holds.beam = false
	return best


func _frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame


func _samples(show: Node3D) -> void:
	var points := PackedVector3Array([Vector3(0, 0, 0), Vector3(0, 0.3, 0), Vector3(0.3, 0, 0)])
	var normals := PackedVector3Array([Vector3.BACK, Vector3.BACK, Vector3.BACK])
	var colours := PackedColorArray([Color.WHITE, Color.WHITE, Color.WHITE])
	var at := -1.0
	for kind in s.solids._paint:
		var mesh: ArrayMesh = s.solids._mesh(points, normals, colours, kind)
		# Alone, in a group, and both with and without a shadow.
		for way in 4:
			var n: GeometryInstance3D
			if way % 2:
				var many := MultiMesh.new()
				many.transform_format = MultiMesh.TRANSFORM_3D
				many.use_colors = true
				many.mesh = mesh
				many.instance_count = 2
				for i in 2:
					many.set_instance_transform(i, Transform3D(Basis(), Vector3(0, 0.3 * i, 0)))
					many.set_instance_color(i, Color.WHITE)
				n = MultiMeshInstance3D.new()
				n.multimesh = many
			else:
				n = MeshInstance3D.new()
				n.mesh = mesh
			if way >= 2:
				n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_DOUBLE_SIDED
			n.position = Vector3(at, 0, 0)
			show.add_child(n)
			at += 0.12
	for shape in s._shapes.values():
		var n := MeshInstance3D.new()
		n.mesh = s.Models.dented(shape, 0.3, 0.1)
		n.position = Vector3(at, 0, 0)
		show.add_child(n)
		at += 0.05
