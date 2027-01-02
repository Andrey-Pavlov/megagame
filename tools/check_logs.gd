extends SceneTree
## Checks the logs of the game without a player:
##   godot --headless --path client -s ../tools/check_logs.gd

const Journal := preload("res://journal.gd")
const PLACE := "user://check_logs"

var _bad := 0


func _initialize() -> void:
	_wipe()
	var now := Time.get_unix_time_from_datetime_string("2027-01-20 12:00:00")
	# Twelve runs of today, one of three weeks ago, and things that are not ours.
	for i in 12:
		_run("2027-01-20 10.%02d.00" % i)
	_run("2026-12-30 10.00.00")
	_run("my own folder")
	for f in ["godot.log", "godot2027-01-02T00.10.28.log", "my notes.txt"]:
		FileAccess.open(PLACE.path_join(f), FileAccess.WRITE).store_line("x")
	Journal.clean(PLACE, now, 9)
	var left := DirAccess.get_directories_at(PLACE)
	_check("the nine newest runs stay", left.size() == 10 and "2027-01-20 10.11.00" in left and "2027-01-20 10.03.00" in left and "2027-01-20 10.02.00" not in left)
	_check("a folder that is not ours stays", FileAccess.file_exists(PLACE.path_join("my own folder/game.txt")))
	_check("only Godot's old logs go", DirAccess.get_files_at(PLACE) == PackedStringArray(["my notes.txt"]))
	Journal.clean(PLACE, now + 15 * 86400.0, 9)
	_check("runs older than two weeks go", DirAccess.get_directories_at(PLACE) == PackedStringArray(["my own folder"]))

	var j: Node = Journal.new()
	_run("trial")
	OS.remove_logger(j._ears)
	j.begin(PLACE.path_join("trial"))
	for i in 1000:
		push_error("broken on purpose")
	push_warning("odd on purpose")
	j._exit_tree()
	var text := FileAccess.get_file_as_string(PLACE.path_join("trial/game.txt"))
	_check("an error is written down, but not a thousand times", text.count("ERROR: broken on purpose\n") == 5 and "1000 times in all" in text)
	_check("the log says where the error came from", "check_logs.gd" in text)
	_check("a warning is written down", "WARNING: odd on purpose" in text)
	for i in 2000:
		j.note("x".repeat(3000))
	var size := FileAccess.get_file_as_bytes(PLACE.path_join("trial/game.txt")).size()
	_check("a log never grows beyond a megabyte (%d bytes)" % size, size < 1_010_000)
	j.free()
	_wipe()
	print("All good." if _bad == 0 else "%d checks failed." % _bad)
	quit(_bad)


func _check(what: String, good: bool) -> void:
	_bad += int(not good)
	print(("ok      " if good else "FAILED  ") + what)


func _run(name: String) -> void:
	DirAccess.make_dir_recursive_absolute(PLACE.path_join(name))
	FileAccess.open(PLACE.path_join(name).path_join("game.txt"), FileAccess.WRITE).store_line("x")


func _wipe() -> void:
	for d in DirAccess.get_directories_at(PLACE):
		for f in DirAccess.get_files_at(PLACE.path_join(d)):
			DirAccess.remove_absolute(PLACE.path_join(d).path_join(f))
		DirAccess.remove_absolute(PLACE.path_join(d))
	for f in DirAccess.get_files_at(PLACE):
		DirAccess.remove_absolute(PLACE.path_join(f))
	DirAccess.remove_absolute(PLACE)
