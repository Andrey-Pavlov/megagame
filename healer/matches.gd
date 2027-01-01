extends RefCounted
## Which fights suit which class. Shown in the menu and before a fight. Nothing is ever locked.
## Measured with ./balance.sh fight1.2 fight1.3 and so on: how hard a fight may hit before a healer with a
## plan loses half of the tries, on Normal and without gear. 1.0 is how hard Normal hits. Measure again after
## changing a class or a fight. The first fight of all is easy for everyone and is not in here.
const FIGHTS := ["1.2", "1.3", "2.1", "2.2", "2.3", "3.1", "3.2", "3.3", "4.1", "4.2", "4.3"]
const LEVELS := {
	disc = [1.35, 1.31, 1.09, 1.31, 1.13, 1.35, 1.35, 1.22, 1.22, 1.27, 1.00],
	holy = [1.27, 1.27, 1.35, 1.31, 1.27, 1.35, 1.35, 1.18, 1.40, 1.18, 1.22],
	paladin = [1.44, 1.18, 1.27, 1.31, 1.13, 1.57, 1.35, 1.27, 1.48, 1.35, 1.00],
	druid = [1.44, 1.35, 1.27, 1.18, 1.18, 1.40, 1.31, 1.48, 1.31, 1.22, 1.22],
	shaman = [1.27, 1.40, 1.31, 1.44, 1.22, 1.35, 1.31, 1.22, 1.53, 1.31, 1.35],
	hourkeeper = [1.88, 1.13, 1.79, 1.09, 1.18, 1.88, 1.62, 1.44, 1.66, 1.05, 1.05],
	monk = [1.22, 1.35, 1.31, 1.70, 1.31, 1.48, 1.31, 1.27, 1.66, 1.27, 1.35],
	evoker = [1.13, 1.27, 1.31, 1.53, 1.31, 1.18, 1.31, 1.31, 1.48, 1.00, 1.27],
	bloodbinder = [1.66, 1.35, 1.18, 1.35, 1.27, 1.70, 1.53, 1.09, 1.48, 1.05, 1.13],
	bard = [1.18, 1.35, 1.18, 1.40, 1.35, 1.22, 1.53, 1.53, 1.53, 1.75, 1.53],
	alchemist = [1.18, 1.40, 1.22, 1.40, 1.22, 1.13, 1.31, 1.48, 1.66, 1.40, 1.40],
	threadweaver = [1.44, 1.13, 1.40, 1.48, 1.27, 1.31, 1.66, 1.13, 1.70, 1.44, 1.18],
	shepherd = [1.79, 1.44, 1.31, 1.27, 1.18, 1.70, 1.62, 1.40, 1.62, 1.40, 1.05],
	tarot = [1.18, 1.40, 1.35, 1.57, 1.27, 1.31, 1.48, 1.70, 1.57, 1.35, 1.35],
	tinker = [1.35, 1.18, 1.35, 1.27, 1.22, 1.40, 1.40, 1.35, 1.35, 1.35, 1.22],
}
const WORDS := {1: "suits you", 0: "even", -1: "a challenge"}


## How well each fight suits a class, next to what the other classes do there and what the class does elsewhere.
static func scores(who: String) -> Array:
	var all := 0.0
	var mine := 0.0
	var each := []
	for i in FIGHTS.size():
		var sum := 0.0
		for id in LEVELS:
			sum += LEVELS[id][i]
		each.append(sum / LEVELS.size())
		all += sum / LEVELS.size()
		mine += LEVELS[who][i]
	return range(FIGHTS.size()).map(func(i): return LEVELS[who][i] / each[i] / sqrt(mine / all))


## 1 suits the class, -1 is a challenge, 0 is neither. Everyone has at least one of both.
static func of(who: String, dungeon: int, fight: int) -> int:
	if not LEVELS.has(who):
		return 0
	var at := FIGHTS.find("%d.%d" % [dungeon + 1, fight + 1])
	if at < 0:
		return 0
	var list := scores(who)
	if list[at] >= 1.055 or list[at] == list.max():
		return 1
	return -1 if list[at] <= 0.94 or list[at] == list.min() else 0
