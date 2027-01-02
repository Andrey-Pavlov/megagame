extends Node
## Writes down what happens while somebody plays: one folder for every run, with
##   game.txt        what the screen did, and every error and warning
##   simulation.txt  what the simulation did, and why it broke if it did
##   speed-1.txt     how smoothly it ran (street and battle, see diary.gd)
## On Windows they are in %APPDATA%\Godot\app_userdata\Engine tests\logs.
## Old runs are deleted by themselves at every start.

const PLACE := "user://logs"
## Runs to keep, this one included, and for how many days at most.
const KEEP := 10
const DAYS := 14
## No file grows beyond this, whatever goes wrong.
const MOST_BYTES := 1_000_000
## The same error again and again is written down this often, then only counted.
const REPEATS := 5

## The folder of this run as the system calls it. Empty when it could not be made.
var folder := ""

var _file: FileAccess
var _lock := Mutex.new()
var _seen := {}
var _full := false
var _ears: Ears
var _speeds := 0


## Hears every error, warning and printed line, also those of Godot itself.
class Ears extends Logger:
	var journal: Node

	func _log_message(message: String, _error: bool) -> void:
		journal.note(message.strip_edges())

	func _log_error(function: String, file: String, line: int, code: String, why: String, _notify: bool, kind: int, traces: Array[ScriptBacktrace]) -> void:
		var what := "%s: %s" % ["WARNING" if kind == ERROR_TYPE_WARNING else "ERROR", why if why else code]
		var from := "\n    in %s (%s:%d)" % [function, file, line]
		for t in traces:
			if not t.is_empty():
				from += "\n" + t.format(4)
		journal.trouble("%s (%s:%d)" % [what.left(80), file, line], what + from)


func _init() -> void:
	clean(PLACE, Time.get_unix_time_from_datetime_string(Time.get_datetime_string_from_system()), KEEP - 1)
	var run := PLACE.path_join(Time.get_datetime_string_from_system(false, true).replace(":", "."))
	if DirAccess.dir_exists_absolute(run):
		run += " b"
	if DirAccess.make_dir_recursive_absolute(run) != OK:
		return
	begin(run)


func begin(run: String) -> void:
	_file = FileAccess.open(run.path_join("game.txt"), FileAccess.WRITE)
	if not _file:
		return
	folder = ProjectSettings.globalize_path(run)
	_ears = Ears.new()
	_ears.journal = self
	OS.add_logger(_ears)


func _ready() -> void:
	note("Started %s. Godot %s, %s, %s with %d threads, %s (%s)" % [OS.get_executable_path().get_file(), Engine.get_version_info().string,
		OS.get_name(), OS.get_processor_name(), OS.get_processor_count(), RenderingServer.get_video_adapter_name(), RenderingServer.get_video_adapter_api_version()])
	get_tree().scene_changed.connect(func() -> void:
		if get_tree().current_scene:
			note("Scene: " + get_tree().current_scene.scene_file_path))


## Writes one line, with the seconds since the start. Any thread may call it.
func note(text: String) -> void:
	if text.is_empty():
		return
	_lock.lock()
	if _file and not _full:
		_file.store_line("%9.2f  %s" % [Time.get_ticks_msec() / 1000.0, text.left(8000)])
		if _file.get_length() > MOST_BYTES:
			_full = true
			_file.store_line("This file is full. Nothing more is written down.")
		# At once, so that it is there even if the game breaks right after.
		_file.flush()
	_lock.unlock()


## An error. One that comes back all the time may not fill the file.
func trouble(place: String, text: String) -> void:
	_lock.lock()
	var times: int = _seen.get(place, 0) + 1
	_seen[place] = times
	_lock.unlock()
	if times <= REPEATS:
		note(text + ("\n    It keeps coming back; from here on it is only counted." if times == REPEATS else ""))


## A new file for the diary of late pictures.
func speed_file() -> String:
	_speeds += 1
	return folder.path_join("speed-%d.txt" % _speeds) if folder else ""


## Deletes all but the newest runs, those that are too old, and the logs that
## Godot used to write here. Touches nothing that it does not know.
static func clean(place: String, now: float, keep: int) -> void:
	var dir := DirAccess.open(place)
	if not dir:
		return
	for f in dir.get_files():
		if f.begins_with("godot") and f.ends_with(".log"):
			dir.remove(f)
	var runs: Array[String] = []
	for d in dir.get_directories():
		if _when(d) > 0.0:
			runs.append(d)
	runs.sort()
	runs.reverse()
	for i in runs.size():
		if i >= keep or now - _when(runs[i]) > DAYS * 86400.0:
			for f in dir.get_files_at(place.path_join(runs[i])):
				if f.ends_with(".txt"):
					dir.remove(runs[i].path_join(f))
			dir.remove(runs[i])


## When a run started, from the name of its folder. Zero: not one of ours.
static func _when(run: String) -> float:
	var shape := RegEx.create_from_string("^(\\d{4}-\\d\\d-\\d\\d) (\\d\\d)\\.(\\d\\d)\\.(\\d\\d)( b)?$").search(run)
	if not shape:
		return 0.0
	return Time.get_unix_time_from_datetime_string("%s %s:%s:%s" % [shape.get_string(1), shape.get_string(2), shape.get_string(3), shape.get_string(4)])


func _exit_tree() -> void:
	for place in _seen:
		if _seen[place] > REPEATS:
			note("%s went wrong %d times in all." % [place, _seen[place]])
	note("Ended normally.")


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and _ears:
		OS.remove_logger(_ears)
