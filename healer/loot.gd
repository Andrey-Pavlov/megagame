extends RefCounted
## Everything you keep between fights: gear, relics, dust, class levels, and the ladder of difficulties.
## No graphics here. main.gd shows it, sim.gd uses what `kit` returns.

const SLOTS := ["staff", "robe", "ring"]
const RARITY := ["Common", "Rare", "Epic"]
const RARITY_COLORS := [Color("b8bcc8"), Color("4f9dff"), Color("c06cff")]
const RELIC_COLOR := Color("ff9a2e")
const RARITY_POWER := [1.0, 1.2, 1.4]
const KNOWS := 54        ## Experience after one whole dungeon. From then on a class has all its spells in every fight.
const BAG := 18
const NAMES := {
	staff = ["Crook", "Scepter", "Staff", "Wand"], robe = ["Robe", "Mantle", "Vestment", "Cloak"], ring = ["Ring", "Band", "Signet", "Loop"],
}
const FROM := [["Crypt", "Bell", "Bone", "Grave"], ["Tide", "Coral", "Siren", "Brine"], ["Ember", "Anvil", "Ash", "Drake"], ["Moon", "Moth", "Hollow", "Night"], ["Gambler's", "Lucky", "Golden", "Daring"]]

## Special effects of epic items.
const FX := {
	overflow = {slot = "staff", name = "Overflowing", text = "30% of healing beyond full health becomes a shield."},
	kindle = {slot = "staff", name = "Kindling", text = "Heals on friends below 35% health are 30% stronger."},
	ripple = {slot = "staff", name = "Rippling", text = "Critical heals splash 35% onto the friend who needs it most."},
	zeal = {slot = "staff", name = "Zealous", text = "You deal 50% more damage."},
	thick = {slot = "robe", name = "Ironbound", text = "Your tank takes 8% less damage."},
	ward = {slot = "robe", name = "Warding", text = "The first heavy hit on each friend in a fight is halved."},
	last = {slot = "robe", name = "Defiant", text = "While two friends are below 45% health, you heal 25% more."},
	nimble = {slot = "robe", name = "Nimble", text = "You walk 30% faster."},
	quick = {slot = "ring", name = "Quick", text = "The pause between your spells is 8% shorter."},
	pure = {slot = "ring", name = "Pure", text = "Purple effects hurt your friends half as much."},
	opener = {slot = "ring", name = "Eager", text = "In the first 20 s of a fight, you heal 25% more."},
	lucky = {slot = "ring", name = "Lucky", text = "Critical heals bring all your waits 0.5 s closer."},
}

## Relics change how you play. One for every class, and some for everyone. `icon` is a spell.
const RELICS := {
	twin_flame = {who = "disc", name = "Twin Flame", icon = "smite", text = "Smite also gives 10 s of Atonement to the weakest friend who has none."},
	echoing_word = {who = "holy", name = "Echoing Word", icon = "serenity", text = "Serenity also heals the two other friends who need it most, for 40%."},
	everbloom = {who = "druid", name = "Everbloom", icon = "lifebloom", text = "When Lifebloom blooms, the two weakest friends get Rejuvenation."},
	sun_hammer = {who = "paladin", name = "Sunforged Hammer", icon = "hammer", text = "Hammer Strike also heals the weakest friend."},
	stormcaller = {who = "shaman", name = "Stormcaller's Drum", icon = "chain", text = "Chain Heal makes every totem and your rain heal at once."},
	jade_serpent = {who = "monk", name = "Jade Serpent", icon = "kick", text = "Rising Sun Kick makes all your mist heal three times at once."},
	endless_echo = {who = "evoker", name = "Endless Echo", icon = "echo", text = "Every Echo works twice before it fades."},
	broken_glass = {who = "hourkeeper", name = "Broken Hourglass", icon = "hrewind", text = "Rewind also takes back 60% for whoever else was hit hardest."},
	chalice = {who = "bloodbinder", name = "Crimson Chalice", icon = "drain", text = "Drain also heals the weakest friend."},
	golden_lute = {who = "bard", name = "Golden Lute", icon = "chorus", text = "A Chorus of three equal notes is played twice."},
	spider_heart = {who = "threadweaver", name = "Spider's Heart", icon = "knot", text = "You can tie all four friends at once."},
	bottomless = {who = "alchemist", name = "Bottomless Flask", icon = "throw", text = "Every third bottle you throw goes back on your belt."},
	old_collar = {who = "shepherd", name = "Old Collar", icon = "hare", text = "An animal that you move keeps half of its size, and all of them grow faster."},
	fool = {who = "tarot", name = "The Fool", icon = "wheel", text = "Every fifth card works on everyone."},
	valve = {who = "tinker", name = "Golden Valve", icon = "vent", text = "When your tools blow up, the steam heals everyone instead of hurting them."},
	phoenix = {who = "", name = "Phoenix Feather", icon = "flame", text = "Once per fight, a friend who would die returns with 40% health."},
	mirror = {who = "", name = "Mirror Shard", icon = "purify", text = "Cleansing a friend also heals the whole party a little."},
	grimoire = {who = "", name = "Hungry Grimoire", icon = "evangelism", text = "Every eighth spell you cast works twice."},
	glass = {who = "", name = "Glass Heart", icon = "serenity", text = "You heal 30% more, but have 30% less health yourself."},
	moonstone = {who = "", epic = true, name = "Moonstone", icon = "shield", text = "When a hit leaves a friend below 30% health, they get a shield of 300. Once per friend and fight."},
	lantern = {who = "", epic = true, name = "Moth Lantern", icon = "radiance", text = "Half of all healing beyond full health flies on to your weakest friend."},
	crown = {who = "", epic = true, name = "Hollow Crown", icon = "apotheosis", text = "Your big rescue (F) comes back one and a half times as fast."},
	boots = {who = "", name = "Wanderer's Boots", icon = "roll", text = "You can cast while you walk."},
}

## What makes the depths different. Every depth has its own.
const TWISTS := {
	hurried = {name = "Hurried", text = "enemy spells come 20% sooner"},
	jagged = {name = "Jagged", text = "heavy hits leave a bleeding wound"},
	frail = {name = "Frail", text = "your friends have 12% less health"},
	restless = {name = "Restless", text = "circles open under your party all the time"},
	echoing = {name = "Echoing", text = "what hits everyone hits again, at 40%"},
}

const LADDER := ["Relaxed", "Normal", "Brutal"]
const PER_RUNG := 38   ## Gear score that every step up the ladder asks for.

const Dungeons := preload("res://dungeons.gd")
const Sets := preload("res://sets.gd")

const OPEN := 40       ## Seals to open an epic dungeon. It stays open until you beat it.
const STAKE := 15      ## Seals for one try at The Wager.
const RELIC := 60      ## Seals for a relic of your choice.

var dust := 0
var seals := 0         ## Points from every fight. They open dungeons and buy relics.
var open := {}         ## Epic dungeons you opened: number as text -> true
var bag := []          ## Items: {slot, level, rarity, fx, name}
var worn := {}         ## slot -> item
var relics := []       ## Ids you found.
var active := {}       ## class -> relic id
var pieces := {}       ## class -> slots of its set that you found.
var dry := {}          ## class -> dungeons it cleared since the last piece.
var taught := []       ## Lessons of a class that were shown, as "hourkeeper:rewind".
var known := []        ## Dangers you met, see journal.gd.
var luck := 0          ## Bosses since the last relic.
var xp := {}           ## class -> experience
var cleared := {}      ## dungeon number as text -> {rung as text: class name}
var bounty := {}       ## {who, dungeon}: clear this dungeon as this class for an extra reward.
var rng := RandomNumberGenerator.new()


func _init() -> void:
	rng.randomize()


## A new one, for another class than before.
func next_bounty(classes: Array) -> void:
	var list := classes.filter(func(c): return c != bounty.get("who", ""))
	# Classes you hardly played come first.
	list.sort_custom(func(a, b): return xp.get(a, 0) < xp.get(b, 0))
	bounty = {who = list[rng.randi() % mini(6, list.size())], dungeon = (int(bounty.get("dungeon", rng.randi() % 3)) + 1 + rng.randi() % 2) % 3}


# --- The ladder ---

static func rung_name(rung: int) -> String:
	return LADDER[rung] if rung < 3 else "Depth %d" % (rung - 2)


static func rung_of(name: String) -> int:
	return LADDER.find(name) if name in LADDER else name.trim_prefix("Depth ").to_int() + 2


static func damage(rung: int) -> float:
	return [0.56, 1.0, 1.2][rung] if rung < 3 else 1.2 * pow(1.04, rung - 2)


static func toughness(rung: int) -> float:
	return 1.0 if rung < 3 else pow(1.015, rung - 2)


static func asks(rung: int) -> int:
	return rung * PER_RUNG


static func twists(rung: int, dungeon: int) -> Array:
	var all := TWISTS.keys()
	var depth := rung - 2
	var many := 0 if depth < 2 else 1 if depth < 5 else 2 if depth < 9 else 3
	var list := []
	for i in many:
		list.append(all[(depth + dungeon * 2 + i * 2) % all.size()])
	return list


## The highest step you may enter: everything up to Brutal, then one below the last you cleared.
func highest() -> int:
	var best := 2
	for d in cleared.values():
		for r in d:
			best = maxi(best, int(r) + 1)
	return best


## The step that fits your gear.
func fitting() -> int:
	return clampi(score() / PER_RUNG, 0, highest())


# --- Gear ---

static func item_score(item: Dictionary) -> int:
	return roundi(10 * item.level * RARITY_POWER[item.rarity])


func score() -> int:
	var sum := 0
	for i in worn.values():
		sum += item_score(i)
	return sum


static func item_text(item: Dictionary) -> String:
	var n: float = part(item) * 100
	return {staff = "+%.1f%% healing", robe = "+%.1f%% health for everyone", ring = "+%.1f%% chance of critical heals"}[item.slot] % n


static func part(item: Dictionary) -> float:
	return {staff = 0.03, robe = 0.022, ring = 0.013}[item.slot] * item.level * RARITY_POWER[item.rarity]


static func item_color(item: Dictionary) -> Color:
	return RARITY_COLORS[item.rarity]


func level_of(who: String) -> int:
	return mini(20, int((sqrt(1.0 + xp.get(who, 0) / 12.5) - 1) / 2) + 1)


## Experience where a class level starts: 0, 100, 300, 600, 1000 ...
static func xp_at(n: int) -> int:
	return 50 * n * (n - 1)


## What sim.gd needs to know.
func kit(who: String) -> Dictionary:
	var k := {heal = 0.005 * (level_of(who) - 1), hp = 0.0, crit = 0.0, fx = [], relic = relic_of(who), all = xp.get(who, 0) >= KNOWS}
	for s in worn:
		var i: Dictionary = worn[s]
		k[{staff = "heal", robe = "hp", ring = "crit"}[s]] += part(i)
		if i.fx:
			k.fx.append(i.fx)
	k.pieces = found(who).size()
	k.heal += Sets.EACH * k.pieces
	return k


func found(who: String) -> Array:
	return pieces.get(who, [])


## Slots of the set of this class that are still missing, and lie in this dungeon. The epic dungeon has them all.
func missing(who: String, dungeon: int) -> Array:
	if not Sets.SETS.has(who):
		return []
	var epic: bool = Dungeons.DUNGEONS[dungeon].get("epic", false)
	return range(3).filter(func(i): return (epic or Sets.SETS[who].from[i] == dungeon) and SLOTS[i] not in found(who)).map(func(i): return SLOTS[i])


## Chance that the last boss of a dungeon leaves a piece of the set. Every clear without one helps the next.
func piece_chance(who: String, rung: int, dungeon: int) -> float:
	if missing(who, dungeon).is_empty():
		return 0.0
	if Dungeons.DUNGEONS[dungeon].get("epic", false):
		return 1.0
	return minf(1.0, (0.35 + 0.2 * dry.get(who, 0) + 0.02 * rung) * (0.5 if rung == 0 else 1.0))


func relic_of(who: String) -> String:
	var id: String = active.get(who, "")
	return id if id in relics else ""


func fits(id: String, who: String) -> bool:
	return id in relics and RELICS[id].who in ["", who]


func use_relic(id: String, who: String) -> void:
	if fits(id, who):
		active[who] = "" if active.get(who, "") == id else id


func wear(item: Dictionary) -> void:
	var at := _find(item)
	if at < 0:
		return
	bag.remove_at(at)
	if worn.has(item.slot):
		bag.append(worn[item.slot])
	worn[item.slot] = item


func _find(item: Dictionary) -> int:
	for i in bag.size():
		if is_same(bag[i], item):
			return i
	return -1


static func worth(item: Dictionary) -> int:
	return roundi(item.level * [2, 4, 8][item.rarity])


func scrap(item: Dictionary) -> void:
	var at := _find(item)
	if at >= 0:
		bag.remove_at(at)
		dust += worth(item)


static func price(item: Dictionary) -> int:
	return 10 * item.level + 10


## As high as what the hardest step you cleared drops.
func limit() -> int:
	var best := 0
	for d in cleared.values():
		for r in d:
			best = maxi(best, int(r))
	return best + 1


func upgrade(item: Dictionary) -> bool:
	if item.level >= limit() or dust < price(item):
		return false
	dust -= price(item)
	item.level += 1
	return true


# --- Loot ---

## Chance of a relic from the next boss.
func relic_chance(rung: int) -> float:
	return minf(1.0, 0.08 + 0.05 * luck + 0.01 * rung)


func roll_item(rung: int, dungeon: int, boss: bool, clean: bool) -> Dictionary:
	var r := rng.randf()
	var epic := (0.28 if boss else 0.08) * (1.5 if clean else 1.0)
	var rarity := 2 if r < epic else 1 if boss or r < epic + 0.35 else 0
	var slot: String = SLOTS[rng.randi() % 3]
	var fx := ""
	var title: String = FROM[dungeon][rng.randi() % 4] + " " + NAMES[slot][rng.randi() % 4]
	if rarity == 2:
		var list := FX.keys().filter(func(k): return FX[k].slot == slot)
		fx = list[rng.randi() % list.size()]
		title = FX[fx].name + " " + title
	return {slot = slot, level = rung + 1, rarity = rarity, fx = fx, name = title}


## Your own class first, then relics for everyone, then those of other classes.
func roll_relic(who: String) -> String:
	var groups := [[], [], []]
	for id in RELICS:
		if id not in relics and not RELICS[id].get("epic", false):
			groups[0 if RELICS[id].who == who else 1 if RELICS[id].who == "" else 2].append(id)
	var order := [0, 1, 2] if rng.randf() < 0.7 else [1, 2, 0]
	for g in order:
		if groups[g]:
			return groups[g][rng.randi() % groups[g].size()]
	return ""


## A won fight. Returns what you got: {drops: [{item} or {relic}], dust, xp, scrapped}
func reward(who: String, rung: int, dungeon: int, boss: bool, clean: bool, last := false, extra := 0.0, hard := false) -> Dictionary:
	var epic: bool = Dungeons.DUNGEONS[dungeon].get("epic", false)
	var got := {drops = [], dust = 0, xp = 0, scrapped = 0, bounty = false, level = level_of(who), chance = relic_chance(rung) if boss else 0.0}
	var many := 1 if boss or rng.randf() < 0.5 else 0
	if boss and rng.randf() < 0.4:
		many += 1
	for i in many:
		# Epic dungeons drop one level higher.
		var item := roll_item(rung + int(epic), dungeon, boss, clean)
		if epic and i == 0:
			while item.rarity < 2:
				item = roll_item(rung + 1, dungeon, boss, clean)
		if i == 0 and last and bounty and bounty.who == who and bounty.dungeon == dungeon:
			got.bounty = true
			while item.rarity < 2:
				item = roll_item(rung, dungeon, boss, clean)
		got.drops.append({item = item})
		if worn.has(item.slot):
			bag.append(item)
		else:
			worn[item.slot] = item
	if epic and last:
		for id in RELICS:
			if RELICS[id].get("epic", false) and id not in relics:
				_find_relic(id, who, got)
				break
	if boss:
		luck += 1
		if rng.randf() < got.chance:
			var id := roll_relic(who)
			if id:
				luck = 0
				_find_relic(id, who, got)
	if last:
		_roll_piece(who, rung, dungeon, got)
	got.dust = roundi((3 + rung * 2) * (2 if boss else 1) * (4 if got.bounty else 1) * (1.0 + extra))
	got.xp = roundi((30 if boss else 12) * (1.0 + 0.4 * rung) * (1.25 if clean else 1.0) * (1.0 + extra))
	got.seals = earns(rung, boss, extra, hard)
	seals += got.seals
	dust += got.dust
	xp[who] = xp.get(who, 0) + got.xp
	got.scrapped = _tidy()
	return got


func _roll_piece(who: String, rung: int, dungeon: int, got: Dictionary) -> void:
	var left := missing(who, dungeon)
	if left.is_empty():
		return
	if rng.randf() >= piece_chance(who, rung, dungeon):
		dry[who] = dry.get(who, 0) + 1
		return
	dry[who] = 0
	var slot: String = left[rng.randi() % left.size()]
	pieces[who] = found(who) + [slot]
	got.drops.append({piece = slot, who = who})


## A full bag turns its weakest items into dust.
func _tidy() -> int:
	var n := 0
	while bag.size() > BAG:
		var weak: Dictionary = bag[0]
		for i in bag:
			if item_score(i) < item_score(weak):
				weak = i
		scrap(weak)
		n += 1
	return n


func _find_relic(id: String, who: String, got := {drops = []}) -> void:
	relics.append(id)
	got.drops.append({relic = id})
	if fits(id, who) and relic_of(who) == "":
		active[who] = id


# --- Seals ---

## What a won fight pays. More on higher steps, with a weaker group, and when the fight is a challenge for the class.
static func earns(rung: int, boss: bool, extra := 0.0, hard := false) -> int:
	return roundi((4 if boss else 1) * (1.0 + 0.2 * rung) * (1.0 + extra) * (1.25 if hard else 1.0))


func pay(what: int) -> bool:
	if seals < what:
		return false
	seals -= what
	return true


func open_dungeon(dungeon: int) -> bool:
	if open.has(str(dungeon)) or not pay(OPEN):
		return false
	open[str(dungeon)] = true
	return true


func buy_relic(id: String, who: String) -> bool:
	if id in relics or RELICS[id].get("epic", false) or not pay(RELIC):
		return false
	_find_relic(id, who)
	return true


## What is in the pot of The Wager after this many bosses.
static func pot(rung: int, bosses: int) -> Dictionary:
	var sum := 0.0
	for i in bosses:
		sum += Dungeons.POT[i]
	# On Relaxed the risk is small, and so is the pot.
	return {seals = roundi(sum * (0.35 if rung == 0 else 0.9 + 0.1 * rung)), items = [0, 0, 1, 2, 3, 4][bosses] if rung else maxi(0, bosses - 3), relic = bosses == 5 and rung > 0}


## Takes the pot. The same kind of answer as reward().
func cash(who: String, rung: int, dungeon: int, bosses: int) -> Dictionary:
	var p := pot(rung, bosses)
	var got := {drops = [], dust = 0, xp = 0, scrapped = 0, bounty = false, level = level_of(who), chance = 0.0, seals = p.seals}
	seals += p.seals
	for i in p.items:
		var item := roll_item(rung + 1, dungeon, true, true)
		while item.rarity < 2:
			item = roll_item(rung + 1, dungeon, true, true)
		if i < 3:
			got.drops.append({item = item})
		if worn.has(item.slot):
			bag.append(item)
		else:
			worn[item.slot] = item
	if p.relic:
		var id := roll_relic(who)
		if id:
			luck = 0
			_find_relic(id, who, got)
		else:
			seals += RELIC
			got.seals += RELIC
	got.scrapped = _tidy()
	return got


func clear_dungeon(dungeon: int, rung: int, name: String) -> void:
	open.erase(str(dungeon))
	var d: Dictionary = cleared.get_or_add(str(dungeon), {})
	d[str(rung)] = name


# --- Saving ---

func save(path: String) -> bool:
	var text := JSON.stringify({version = 1, dust = dust, seals = seals, open = open, bag = bag, worn = worn, relics = relics, active = active, luck = luck, xp = xp, cleared = cleared, known = known, pieces = pieces, dry = dry, taught = taught, bounty = bounty}, "\t")
	# First a new file, then swap, so that a crash never leaves half a save. The old one stays as a copy.
	var f := FileAccess.open(path + ".new", FileAccess.WRITE)
	if f == null:
		return false
	f.store_string(text)
	f.close()
	if FileAccess.get_file_as_string(path + ".new") != text:
		return false
	if FileAccess.file_exists(path):
		DirAccess.rename_absolute(path, path + ".old")
	return DirAccess.rename_absolute(path + ".new", path) == OK


func load_from(path: String) -> bool:
	for p in [path, path + ".old"]:
		if FileAccess.file_exists(p):
			var json := JSON.new()
			if json.parse(FileAccess.get_file_as_string(p)) == OK and json.data is Dictionary:
				_take(json.data)
				return true
	return false


## Only takes what makes sense. JSON knows no whole numbers, so they are made whole again.
func _take(d: Dictionary) -> void:
	dust = maxi(0, int(_number(d.get("dust"))))
	luck = maxi(0, int(_number(d.get("luck"))))
	seals = maxi(0, int(_number(d.get("seals"))))
	open = {}
	for k in _dict(d.get("open")):
		open[str(k)] = true
	bag = []
	for i in _list(d.get("bag")):
		var item := _item(i)
		if item:
			bag.append(item)
	worn = {}
	var w := _dict(d.get("worn"))
	for s in SLOTS:
		var item := _item(w.get(s))
		if item and item.slot == s:
			worn[s] = item
	relics = _list(d.get("relics")).filter(func(r): return RELICS.has(r))
	active = {}
	var a := _dict(d.get("active"))
	for k in a:
		if a[k] is String:
			active[k] = a[k]
	xp = {}
	var x := _dict(d.get("xp"))
	for k in x:
		xp[k] = int(_number(x[k]))
	var b := _dict(d.get("bounty"))
	bounty = {who = str(b.who), dungeon = clampi(int(_number(b.get("dungeon"))), 0, 2)} if b.has("who") else {}
	cleared = {}
	var c := _dict(d.get("cleared"))
	for k in c:
		cleared[k] = _dict(c[k])
	taught = _list(d.get("taught"))
	pieces = {}
	dry = {}
	var s := _dict(d.get("pieces"))
	var t := _dict(d.get("dry"))
	for who in Sets.SETS:
		var have := _list(s.get(who))
		var mine := SLOTS.filter(func(x): return x in have)
		if mine:
			pieces[who] = mine
		if t.has(who):
			dry[who] = maxi(0, int(_number(t[who])))
	known = _list(d.get("known")).filter(func(x): return Dungeons.LESSONS.has(x))
	if not d.has("known"):
		# Saves from before the journal: you know what you already beat.
		for k in cleared:
			for f in Dungeons.DUNGEONS[clampi(int(k), 0, 3)].fights:
				known.append_array(f.learn.filter(func(x): return x not in known))


static func _number(v) -> float:
	return float(v) if v is float or v is int else 0.0


static func _list(v) -> Array:
	return v if v is Array else []


static func _dict(v) -> Dictionary:
	return v if v is Dictionary else {}


static func _item(v) -> Dictionary:
	if not v is Dictionary or v.get("slot") not in SLOTS:
		return {}
	var fx = v.get("fx", "")
	return {slot = v.slot, level = maxi(1, int(_number(v.get("level")))), rarity = clampi(int(_number(v.get("rarity"))), 0, 2),
		fx = fx if FX.has(fx) else "", name = str(v.get("name", "Old " + v.slot))}
