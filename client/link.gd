extends Node
## Starts the simulation program and passes lines of text to and from it.

signal connected
signal line_received(words: PackedStringArray)
signal failed(reason: String)

const TRY_FOR := 10.0
## Silence of the simulation that is worth a line in the log (seconds).
const SILENT := 3.0

## Which scene the simulation should run. Empty is the gel test.
@export var scene := ""

var _socket := StreamPeerTCP.new()
var _port := 0
## Most milliseconds per picture for reading. The rest waits for the next one, in
## order, so that no picture has to wait long. Zero: no limit.
@export var most_time := 0.0
## For tests: takes a break before every message of this kind, as happens on a busy PC.
var break_before := ""
var _broke := false

## Asks for one fresh state per picture, but not more often than this (seconds).
@export var beat := 0.0
var _beat_time := 0.0

## Long lines that are unpacked next to the drawing: name -> function that takes
## the words and gives the result. It must not touch anything else.
var unpack := {}
const LONG := 6000
## The result for the line that is handed out now, or null.
var unpacked: Variant = null
var _tasks := {}          # line -> {task, result}

var _left: PackedStringArray = []
var _next_line := 0
var _held := PackedByteArray()
var _online := false
## Milliseconds spent on the last batch of lines.
var spent := 0.0
var _waited := 0.0
var _program := -1
var _heard := 0           # when something last came in (milliseconds)
var _next_try := 0.0


func _ready() -> void:
	_port = randi_range(20000, 60000)
	var folder := _folder()
	var program := folder.path_join("ship-sim.exe" if OS.has_feature("windows") else "ship-sim")
	if not FileAccess.file_exists(program):
		_stop.call_deferred("The simulation program is missing: " + program + "\nKeep all files of the zip in one folder.")
		return
	# Films and trials may bring content of their own.
	var content := OS.get_environment("CONTENT") if OS.has_feature("editor") else ""
	_program = OS.create_process(program, [str(_port), content if content else folder.path_join("content"), scene, Journal.folder])
	if _program < 0:
		_stop.call_deferred("Windows did not allow the simulation program to start: " + program)


## Next to the game when exported, in the built folder during development.
func _folder() -> String:
	if OS.has_feature("editor"):
		return ProjectSettings.globalize_path("res://").path_join("../target/dev").simplify_path()
	return OS.get_executable_path().get_base_dir()


func send(line: String) -> void:
	if _online:
		_socket.put_data((line + "\n").to_utf8_buffer())


func _process(delta: float) -> void:
	_socket.poll()
	var status := _socket.get_status()
	if not _online:
		_waited += delta
		if status == StreamPeerTCP.STATUS_CONNECTED:
			_online = true
			_heard = Time.get_ticks_msec()
			_socket.set_no_delay(true)
			connected.emit()
		elif _waited > TRY_FOR:
			_stop("The simulation program did not answer.")
		elif status != StreamPeerTCP.STATUS_CONNECTING and _waited >= _next_try:
			_next_try = _waited + 0.1
			_socket.disconnect_from_host()
			_socket.connect_to_host("127.0.0.1", _port)
		return
	var begun := Time.get_ticks_usec()
	_read()
	spent = (Time.get_ticks_usec() - begun) / 1000.0
	if beat > 0.0:
		# Still busy with what came before: then the scene goes slower, so that the
		# picture does not have to.
		_beat_time = minf(_beat_time + delta, 0.05)
		if _beat_time > beat and _next_line >= _left.size():
			send("beat %.6f" % _beat_time)
			_beat_time = 0.0
	if status != StreamPeerTCP.STATUS_CONNECTED:
		_stop("The simulation program stopped.")


func _read() -> void:
	var size := _socket.get_available_bytes()
	var now := Time.get_ticks_msec()
	if size > 0 or beat <= 0.0:
		if now - _heard > SILENT * 1000.0 and beat > 0.0:
			Journal.note("The simulation was silent for %.1f s." % ((now - _heard) / 1000.0))
		_heard = now
	if size > 0:
		_held.append_array(_socket.get_data(size)[1])
		var end := _held.rfind(10)
		if end >= 0:
			var fresh := _held.slice(0, end).get_string_from_utf8().split("\n", false)
			_held = _held.slice(end + 1)
			if _next_line >= _left.size():
				_left = fresh
			else:
				_left = _left.slice(_next_line)
				_left.append_array(fresh)
			_next_line = 0
			for line in fresh:
				if line.begins_with("problem "):
					Journal.note("ERROR: the simulation reports " + line)
				if line.length() > LONG and unpack.has(line.get_slice(" ", 0)) and not _tasks.has(line):
					_start(line)
	var begun := Time.get_ticks_usec()
	# With beats the simulation waits when this falls behind. Without them a long
	# queue gets more time, so that it never keeps growing.
	var most := most_time * 1000.0 * (1.0 if beat > 0.0 else 1.0 + (_left.size() - _next_line) / 1500.0)
	while _next_line < _left.size():
		var line := _left[_next_line]
		if break_before != "" and line.begins_with(break_before):
			_broke = not _broke
			if _broke:
				return
		unpacked = null
		if line.length() > LONG and _tasks.has(line):
			var t: Dictionary = _tasks[line]
			# Not ready yet: everything after it has to wait too, the picture not.
			if not WorkerThreadPool.is_task_completed(t.task) and most_time > 0.0:
				return
			WorkerThreadPool.wait_for_task_completion(t.task)
			_tasks.erase(line)
			unpacked = t.result
			line_received.emit(t.words)
		else:
			line_received.emit(line.split(" "))
		_next_line += 1
		if most_time > 0.0 and Time.get_ticks_usec() - begun > most:
			return


func _start(line: String) -> void:
	var t := {words = PackedStringArray(), result = null}
	var how: Callable = unpack[line.get_slice(" ", 0)]
	t.task = WorkerThreadPool.add_task(func() -> void:
		t.words = line.split(" ")
		t.result = how.call(t.words), true)
	_tasks[line] = t


func _exit_tree() -> void:
	for t in _tasks.values():
		WorkerThreadPool.wait_for_task_completion(t.task)


func _stop(reason: String) -> void:
	set_process(false)
	OS.delay_msec(100)  # until its exit code is known
	Journal.note("ERROR: %s Exit code %d, silent for %.1f s before." % [reason, OS.get_process_exit_code(_program) if _program >= 0 else -1,
		(Time.get_ticks_msec() - _heard) / 1000.0 if _online else _waited])
	failed.emit(reason)
