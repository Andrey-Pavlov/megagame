extends Node
## Starts the simulation program and passes lines of text to and from it.

signal connected
signal line_received(words: PackedStringArray)
signal failed(reason: String)

const TRY_FOR := 10.0

## Which scene the simulation should run. Empty is the gel test.
@export var scene := ""

var _socket := StreamPeerTCP.new()
var _port := 0
## Most milliseconds per picture for reading. The rest waits for the next one, in
## order, so that no picture has to wait long. Zero: no limit.
@export var most_time := 0.0

var _left: PackedStringArray = []
var _next_line := 0
var _held := PackedByteArray()
var _online := false
## Milliseconds spent on the last batch of lines.
var spent := 0.0
var _waited := 0.0
var _next_try := 0.0


func _ready() -> void:
	_port = randi_range(20000, 60000)
	var folder := _folder()
	var program := folder.path_join("ship-sim.exe" if OS.has_feature("windows") else "ship-sim")
	if not FileAccess.file_exists(program):
		_stop.call_deferred("The simulation program is missing: " + program + "\nKeep all files of the zip in one folder.")
		return
	if OS.create_process(program, [str(_port), folder.path_join("content"), scene]) < 0:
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
	if status != StreamPeerTCP.STATUS_CONNECTED:
		_stop("The simulation program stopped.")


func _read() -> void:
	var size := _socket.get_available_bytes()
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
	var begun := Time.get_ticks_usec()
	# A long queue gets more time, so that it never keeps growing.
	var most := most_time * 1000.0 * (1.0 + (_left.size() - _next_line) / 1500.0)
	while _next_line < _left.size():
		line_received.emit(_left[_next_line].split(" "))
		_next_line += 1
		if most_time > 0.0 and Time.get_ticks_usec() - begun > most:
			return


func _stop(reason: String) -> void:
	set_process(false)
	failed.emit(reason)
