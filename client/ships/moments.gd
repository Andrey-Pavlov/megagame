extends RefCounted
## Messages about what moves wait until all of that moment is there. On a busy PC half of it can come
## a picture later; rooms and the things in them would jump to and fro.

const MOVES := ["joints", "corners", "things", "pods", "rocks", "shots", "torn", "holes", "damage"]
var _waiting := []


## The messages that can be used now, in the order they came.
func take(w: PackedStringArray) -> Array:
	if w[0] in MOVES:
		_waiting.append(w)
		return []
	if w[0] == "begin":
		_waiting.clear()
	elif w[0] == "tempo":
		var out := _waiting
		_waiting = []
		out.append(w)
		return out
	return [w]
