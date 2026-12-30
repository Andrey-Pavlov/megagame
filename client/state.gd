extends Node
## What the simulation last reported. Both views draw from this.

signal changed

## One entry per block: distance, thickness, slice, height, bullet, slices,
## events, trail, and fresh: the slices that changed since the 3D view looked.
var blocks: Array[Dictionary] = []
## Block numbers in the order they were hit.
var hits: Array[int] = []
var time := 0.0
var awake := false
var slow := false
var problem := ""
## Goes up each time the range is cleared.
var round_number := 0


func receive(w: PackedStringArray) -> void:
	match w[0]:
		"clear":
			blocks = []
			round_number += 1
			hits = []
		"block":
			blocks.append({distance = float(w[2]), thickness = float(w[3]), slice = float(w[4]),
				height = float(w[5]), bullet = {}, slices = {}, events = [], trail = PackedVector2Array(), fresh = {}})
		"clock":
			time = float(w[1])
			awake = w[2] == "1"
			slow = w[3] == "1"
		"bullet":
			var b := blocks[int(w[1])]
			b.bullet = {x = float(w[2]), y = float(w[3]), angle = float(w[4]), tilt = float(w[5]),
				speed = float(w[6]), energy = float(w[7]), flight = w[8]}
			if b.bullet.x < 0.0:
				b.trail.append(Vector2(b.bullet.x, b.bullet.y))
		"slice":
			blocks[int(w[1])].slices[int(w[2])] = {centre = float(w[3]), radius = float(w[4]),
				cut = float(w[5]), widest = float(w[6]), energy = float(w[7])}
			blocks[int(w[1])].fresh[int(w[2])] = true
			var trail: PackedVector2Array = blocks[int(w[1])].trail
			if w[2] == "0" and not trail.is_empty() and trail[-1].x < 0.0:
				blocks[int(w[1])].trail.append(Vector2(0, float(w[3])))
		"event":
			var id := int(w[2])
			if id >= 0:
				blocks[id].events.append({kind = w[1], time = float(w[3]), depth = float(w[4]),
					speed = float(w[5]), energy = float(w[6])})
			if w[1] == "entered_block":
				hits.append(id)
		"problem":
			showproblem(w[1].replace("_", " "))
	changed.emit()


func showproblem(text: String) -> void:
	# A named content problem says more than "the program stopped" after it.
	if problem == "":
		problem = text
	changed.emit()


func find(b: Dictionary, kind: String) -> Dictionary:
	for e in b.events:
		if e.kind == kind:
			return e
	return {}


## Every bullet hit its block and came out of it.
func all_went_through() -> bool:
	return blocks.all(func(b): return not find(b, "left_block").is_empty())


func short_time(seconds: float) -> String:
	return "%.2f s" % seconds if seconds >= 0.1 else "%.0f ms" % (seconds * 1000)


func distance_name(b: Dictionary) -> String:
	if b.distance >= 1000:
		return "%.0f km" % (b.distance / 1000)
	return "%d m" % roundi(b.distance) if b.distance >= 1 else "%d cm" % roundi(b.distance * 100)
