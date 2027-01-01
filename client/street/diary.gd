extends Node
## Keeps a diary of pictures that came late, and why, in "speed.txt" next to the
## game. So a slow laptop can tell what it is slow at. Costs next to nothing.

const LATE := 25.0
const SAVE_EVERY := 15.0
const MOST_LATE := 60

var s: Node3D
## Milliseconds the simulation worked on the last state.
var work := 0.0

var _gaps := PackedFloat32Array()
var _works := PackedFloat32Array()
var _cards := PackedFloat32Array()
var _rows: PackedStringArray = []
var _late: PackedStringArray = []
var _last := 0
var _since := 0.0
var _view: RID
var _task := -1


func _ready() -> void:
	_view = get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(_view, true)


func _process(delta: float) -> void:
	var now := Time.get_ticks_usec()
	var gap := (now - _last) / 1000.0
	_last = now
	if not s._loaded or gap > 2000.0 or not DisplayServer.window_is_focused():
		return
	var card := RenderingServer.viewport_get_measured_render_time_gpu(_view)
	_gaps.append(gap)
	_works.append(work)
	_cards.append(card)
	if gap > LATE and _late.size() < MOST_LATE:
		var mine := ""
		for k in s.spent:
			mine += " %s %.1f" % [k, s.spent[k]]
		_late.append("%7.2f s: %.0f ms; simulation %.1f, graphics card %.1f, sending the picture %.1f, reading %.1f,%s; level %d" % [
			s._now.time, gap, work, card, RenderingServer.viewport_get_measured_render_time_cpu(_view), s.link.spent, mine, s._quality])
	_since += delta
	if _since > SAVE_EVERY:
		_since = 0.0
		_sum_up()
		save()


func _middle(list: PackedFloat32Array, share: float) -> float:
	list.sort()
	return list[int((list.size() - 1) * share)]


func _sum_up() -> void:
	if _gaps.is_empty():
		return
	var late := 0
	for g in _gaps:
		late += int(g > LATE)
	_rows.append("%6.0f s: picture %.1f ms, 1 in 100 %.1f, longest %.1f, late %d of %d; simulation %.1f, 1 in 100 %.1f; graphics card %.1f, 1 in 100 %.1f; level %s; %d things, %d triangles" % [
		s._now.time, _middle(_gaps, 0.5), _middle(_gaps, 0.99), _middle(_gaps, 1.0), late, _gaps.size(), _middle(_works, 0.5), _middle(_works, 0.99),
		_middle(_cards, 0.5), _middle(_cards, 0.99), s.LEVEL_NAMES[s._quality],
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME)])
	_gaps.clear()
	_works.clear()
	_cards.clear()


func text() -> String:
	var head := "How smoothly the game runs on this PC. Nothing personal is in here.\nProcessor: %s, %d threads\nGraphics card: %s\nWindow: %s, screen %.0f pictures per second\n" % [
		OS.get_processor_name(), OS.get_processor_count(), RenderingServer.get_video_adapter_name(), DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate()]
	return head + "\nEvery 15 seconds:\n" + "\n".join(_rows) + "\n\nLate pictures:\n" + "\n".join(_late) + "\n"


## Writing can take long on a slow disk, so the picture does not wait for it.
func save() -> void:
	if _task >= 0:
		WorkerThreadPool.wait_for_task_completion(_task)
	var all := text()
	var place := OS.get_executable_path().get_base_dir().path_join("speed.txt") if not OS.has_feature("editor") else "user://speed.txt"
	_task = WorkerThreadPool.add_task(func() -> void:
		var f := FileAccess.open(place, FileAccess.WRITE)
		if f:
			f.store_string(all))


func _exit_tree() -> void:
	_sum_up()
	save()
	WorkerThreadPool.wait_for_task_completion(_task)
