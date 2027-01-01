extends Control
## The training: a list of lessons, a page before each one, the task while it
## runs, and how it went. What happens in a lesson, when it is solved and what a
## good next step would be comes from the simulation program.

signal start(number: int)
signal changed
signal leave

const SAVED := "user://training.cfg"
## Columns of the list.
const ACROSS := 2

var ui: Control
## Number, net, title, learn, task, hint, done and wrong of every lesson.
var lessons := []
## The lesson that runs, or -1.
var now := -1
var held := 0.0
var left := 0.0
var here := -1
## What to do next on one way to the solution: what, which, on.
var next := [-1, 0, 1]
var hinted := false
var passed := {}

var _page := PanelContainer.new()
var _count: Label
var _title: Label
var _learn: Label
var _task_head: Label
var _task: Label
var _go: Button
var _other: Button
var _list := PanelContainer.new()
var _grid := GridContainer.new()
var _list_about: Label
var _rows := []
var _state := -1


func build(bridge: Control) -> void:
	ui = bridge
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_page.add_theme_stylebox_override("panel", ui.box(Color(0.05, 0.1, 0.14, 0.97), ui.BLUE, 18))
	add_child(_page)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	_page.add_child(rows)
	_count = ui._label(rows, "", 14, ui.SOFT)
	_title = ui._label(rows, "", 28)
	_learn = ui._label(rows, "", 17, ui.SOFT, 620)
	_task_head = ui._label(rows, "YOUR TASK", 14, ui.BLUE)
	_task = ui._label(rows, "", 19, ui.TEXT, 620)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	rows.add_child(row)
	_go = ui._plain(row, "Start", 220, _press_go)
	_go.custom_minimum_size.y = 46
	_go.add_theme_stylebox_override("normal", ui.box(Color("1f7a45"), ui.GOOD, 8))
	_go.add_theme_stylebox_override("hover", ui.box(Color("28a05a"), ui.GOOD, 8))
	_other = ui._plain(row, "", 190, _press_other)
	ui._plain(row, "All lessons", 150, func(): leave.emit())
	_page.visible = false
	_list.add_theme_stylebox_override("panel", ui.box(Color(ui.BACK, 0.97), ui.LINE, 18))
	add_child(_list)
	rows = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_list.add_child(rows)
	ui._label(rows, "Training", 32)
	_list_about = ui._label(rows, "", 17, ui.SOFT, 760)
	_grid.columns = ACROSS
	_grid.add_theme_constant_override("h_separation", 8)
	_grid.add_theme_constant_override("v_separation", 6)
	rows.add_child(_grid)
	ui._plain(rows, "Back", 150, func(): show_list(false))
	_list.visible = false
	var file := ConfigFile.new()
	if file.load(SAVED) == OK:
		for title in file.get_section_keys("passed") if file.has_section("passed") else []:
			passed[title] = true


## A lesson as the simulation program tells it.
func know(w: PackedStringArray) -> void:
	var n := int(w[1])
	if n == 0:
		lessons.clear()
	var texts := []
	for i in range(3, 9):
		texts.append(w[i].replace("_", " "))
	lessons.append({net = int(w[2]), title = texts[0], learn = texts[1], task = texts[2], hint = texts[3], done = texts[4], wrong = texts[5]})


func show_list(on: bool) -> void:
	_list.visible = on
	if on:
		for c in _grid.get_children():
			_grid.remove_child(c)
			c.queue_free()
		_rows.clear()
		# Downwards first, as one reads a list.
		var deep := ceili(lessons.size() / float(ACROSS))
		for i in deep * ACROSS:
			var n := (i % ACROSS) * deep + i / ACROSS
			if n >= lessons.size():
				_grid.add_child(Control.new())
				continue
			var done: bool = passed.has(lessons[n].title)
			var b: Button = ui._plain(_grid, "%s  %d. %s" % ["✓" if done else "    ", n + 1, lessons[n].title], 376, func(): start.emit(n))
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			if done:
				b.add_theme_color_override("font_color", ui.GOOD)
			_rows.append(b)
		_list_about.text = "%d short lessons. Each starts with one real problem in a whole ship, and you solve it yourself. Any way that works counts. %d of %d done." % [lessons.size(), _passed(), lessons.size()]
		_place(_list)
	changed.emit()


func _passed() -> int:
	return lessons.filter(func(l): return passed.has(l.title)).size()


## The first lesson that has not been done yet.
func first() -> int:
	for n in lessons.size():
		if not passed.has(lessons[n].title):
			return n
	return 0


func begin() -> void:
	now = -1
	_state = -1
	hinted = false
	next = [-1, 0, 1]
	_list.visible = false


func stop() -> void:
	now = -1
	_state = -1
	_page.visible = false


## Time stands still while one reads.
func reading() -> bool:
	return _page.visible or _list.visible


func running() -> bool:
	return now >= 0 and _state == 0


func task() -> Dictionary:
	return lessons[now] if now >= 0 else {}


## How the lesson goes, several times per second.
func hear(w: PackedStringArray) -> void:
	now = int(w[1])
	held = float(w[3])
	left = float(w[4])
	here = int(w[5])
	next = [int(w[6]), int(w[7]), int(w[8])]
	var state := int(w[2])
	if state == _state:
		return
	_state = state
	var l: Dictionary = lessons[now]
	_count.text = "Lesson %d of %d" % [now + 1, lessons.size()]
	_task_head.visible = state == 0
	_task.visible = state == 0
	var last := now == lessons.size() - 1
	match state:
		0:
			_tell(l.title, l.learn, ui.TEXT)
			_task.text = l.task
			_go.text = "Start"
			_other.text = "Skip this lesson"
			_other.visible = not last
		1:
			passed[l.title] = true
			var file := ConfigFile.new()
			for t in passed:
				file.set_value("passed", t, true)
			file.save(SAVED)
			_tell("Solved!", l.done, ui.GOOD)
			_go.text = "Play a real attack" if last else "Next lesson"
			_other.text = "Do it again"
			_other.visible = true
		2:
			_tell("Not yet", l.wrong + "\n\nHint: " + l.hint, ui.WARN)
			_go.text = "Try again"
			_other.text = "Next lesson"
			_other.visible = not last
	_page.visible = true
	_place(_page)
	changed.emit()


func _tell(title: String, text: String, paint: Color) -> void:
	_title.text = title
	_title.add_theme_color_override("font_color", paint)
	_learn.text = text


func _place(p: Control) -> void:
	p.reset_size()
	p.set_anchors_and_offsets_preset.call_deferred(Control.PRESET_CENTER)


func _press_go() -> void:
	match _state:
		0:
			_page.visible = false
			changed.emit()
		1:
			if now == lessons.size() - 1:
				stop()
				ui.menu.emit()
			else:
				start.emit(now + 1)
		2: start.emit(now)


func _press_other() -> void:
	start.emit(now if _state == 1 else now + 1)


# For the self-test.

func state() -> int:
	return _state


func go_button() -> Control:
	return _go
