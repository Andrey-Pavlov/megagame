extends RefCounted
## The fight, without any graphics. main.gd draws it, bot.gd can play it.
## Same seed and same commands give the same result.

## What a healer class has to offer is in healer.gd.
const HEALERS := {
	disc = preload("res://disc_priest.gd"),
	holy = preload("res://holy_priest.gd"),
	druid = preload("res://druid.gd"),
	paladin = preload("res://paladin.gd"),
	shaman = preload("res://shaman.gd"),
	monk = preload("res://monk.gd"),
	evoker = preload("res://evoker.gd"),
	hourkeeper = preload("res://hourkeeper.gd"),
	bloodbinder = preload("res://bloodbinder.gd"),
	bard = preload("res://bard.gd"),
	threadweaver = preload("res://threadweaver.gd"),
	alchemist = preload("res://alchemist.gd"),
	shepherd = preload("res://shepherd.gd"),
	tarot = preload("res://tarot.gd"),
	tinker = preload("res://tinker.gd"),
}
## Who may join you, by role. They differ in every dungeon run.
const MATES := {
	tank = ["Bram", "Hilda", "Torvin", "Maud", "Garrick", "Ysolde"],
	melee = ["Sable", "Kett", "Rook", "Ivo", "Nessa", "Dagny"],
	ranged = ["Wren", "Odo", "Fenn", "Lark", "Pim", "Tamsin", "Quill", "Isolde"],
}
const SKILLS := {-1: "Rookie", 0: "Solid", 1: "Veteran"}
const GEARS := {-1: "worn gear", 0: "fair gear", 1: "great gear"}
## A group is never further than this from average, so every dungeon can be won with every group.
const SPREAD := 3
const GAP := 0.2         ## Chains hurt when the health is further apart than this.
const GREED := 0.3       ## This part of a heal on someone with Greed hurts each of the others.
const QUEUE := 0.5  ## A key pressed this long before you are free still counts.
const ARENA := Rect2(70, 90, 1140, 350)
const MANA := 1000.0
const Loot := preload("res://loot.gd")

const Dungeons := preload("res://dungeons.gd")
const DUNGEONS := Dungeons.DUNGEONS
const BOMB := 150.0       ## How far a Living Bomb reaches.

class Unit:
	var id := 0
	var name := ""
	var role := ""
	var kind := ""
	var friend := true
	var hp := 1.0
	var max_hp := 1.0
	var pos := Vector2.ZERO
	var home := Vector2.ZERO
	var radius := 18.0
	var alive := true
	var shield := 0.0
	var shield_t := 0.0
	var weak := 0.0       ## Can't be shielded again yet.
	var atonement := 0.0
	var atonement_max := 15.0
	var guard := 0.0      ## Seconds of less damage, and how much less.
	var guard_part := 0.5
	var magic := {}       ## {name, left, tick, damage, grow}
	var hots := {}        ## Your heals over time: {name, left, total, tick, amount, bloom, less}
	var swing := 0.0
	var every := 1.5
	var hit := 0.0
	var cast := {}        ## {name, left, total, target, damage, kind}
	var boss := false
	var base_hp := 1.0   ## Health without gear.
	var info := {}        ## Its entry in dungeons.gd.
	var moves := []       ## Spells of an enemy, see dungeons.gd.
	var flying := 0.0     ## Seconds it stays in the air.
	var flights := 0
	var swallow := {}     ## A wound that eats healing: {name, left, total, eats, most, damage}
	var bleed := {}       ## {name, left, total, tick, damage}
	var greed := {}       ## {name, left, total}: healing this friend hurts the others.
	var melt := 0.0       ## Takes this much more damage, for a while.
	var melt_t := 0.0
	var skill := 0        ## -1 rookie, 0 solid, 1 veteran: reacts and attacks slower or faster.
	var gear := 0         ## -1 worn, 0 fair, 1 great: less or more health and damage.
	var dodge_at := -1.0
	var dodge_to := Vector2.ZERO
	var took := []        ## Damage of the last seconds: [time, amount]
	var died := -99.0
	var past := []        ## Health every half second, for 5 s, oldest first.
	var hits := []        ## The latest hits, for the death report.

var rng := RandomNumberGenerator.new()
var level := 1.0
var rung := 1             ## Step on the ladder of difficulties, see loot.gd.
var twists := []          ## What makes this depth different.
var kit := {heal = 0.0, hp = 0.0, crit = 0.0, fx = [], relic = "", all = false, pieces = 0}   ## Your gear.
var relic := ""
var phoenix := false      ## The feather was used in this fight.
var warded := []          ## Friends whose first heavy hit was halved.
var cast_count := 0
var echo := {}            ## A hit on everyone that comes back: {left, damage, name}
var restless := 9.0
var time := 0.0
var fight_time := 0.0
var dungeon := 0
var pull := 0
var learned := 0          ## Spells up to this `since` are known. Later dungeons start with all.
var storm := {}           ## Hits everyone every second: {name, left, total, tick, damage, grow}
var phase := "ready"      ## ready, fight, won, lost
var party: Array[Unit] = []
var foes: Array[Unit] = []
var me: Unit
var selected: Unit        ## Friend you clicked.
var foe: Unit             ## Enemy you attack.
var mana := MANA
var gcd := 0.0
var cds := {}
var charges := {}
var casting := {}         ## {spell, left, total, target, bolts}
var queued := {}
var walk := Vector2.ZERO
var healer: GDScript
var class_id := ""
var evangelism := 0.0     ## Priest.
var holy := 0             ## Paladin: Holy Power.
var beacon: Unit
var own := {}             ## Whatever the healer class remembers.
var cover := 0.0          ## Everyone takes 45% less damage.
var quick_hots := 0.0     ## Heals over time run twice as fast.
var strength := 1.0
var slowed := 0.0         ## Enemies act at half speed.
var free_blood := false
var snapshot := 0.0
var zones := []           ## Circles on the ground: {pos, r, warn, left, tick}
var summoned := false
var bell := 0.0
var bell_hits := 0
var events := []          ## For the screen and the sounds. main.gd empties it.
var dark := 0.0           ## Seconds without seeing anyone's health.
var chain := {}           ## {a, b, name, left, total, tick, damage}
var extras := []          ## The twists its rounds bring.
var rounds := []          ## The bosses of The Wager: [dungeon, pull]
var saved := []           ## Friends the Moonstone already helped in this fight.
var deaths := []
var met := []              ## Names of the dangers that happened in this fight, for the journal.
var why := ""
var stats := {}
var next_id := 0


func _init(seed_number: int, difficulty := "Normal", of_class := "disc", which := 0, gear := {}) -> void:
	class_id = of_class
	kit.merge(gear, true)
	relic = kit.relic
	rung = Loot.rung_of(difficulty)
	twists = Loot.twists(rung, which)
	dungeon = which
	healer = HEALERS[of_class]
	strength = healer.STRENGTH
	rng.seed = seed_number
	level = Loot.damage(rung) * pow(0.92, twists.size())
	stats = {healing = 0.0, over = 0.0, absorbed = 0.0, by = {}, damage = 0.0, deaths = 0, purified = 0, wipes = 0, time = 0.0}
	party = [
		_friend("Bram", "tank", 2100, Vector2(590, 260), 1.5, 40),
		_friend("You", "healer", healer.my_health(), Vector2(330, 285), 0, 0),
		_friend("Sable", "melee", 1150, Vector2(640, 345), 1.2, 74),
		_friend("Wren", "ranged", 950, Vector2(400, 180), 1.8, 96),
		_friend("Odo", "ranged", 950, Vector2(420, 380), 2.0, 104),
	]
	me = party[1]
	selected = party[0]
	_prepare()


## Random teammates for this run: other names, skill and gear. Without this everyone is average.
func hire(seed_number: int, sum := 99) -> void:
	var dice := RandomNumberGenerator.new()
	dice.seed = seed_number
	var mates: Array = party.filter(func(p): return p != me)
	while true:
		for u in mates:
			u.skill = [-1, 0, 0, 1][dice.randi() % 4]
			u.gear = [-1, 0, 0, 1][dice.randi() % 4]
		if absi(quality()) <= SPREAD and sum in [99, quality()]:
			break
	var taken := []
	for u in mates:
		var names: Array = MATES[u.role].filter(func(n): return n not in taken)
		u.name = names[dice.randi() % names.size()]
		taken.append(u.name)
		u.base_hp *= 1.0 + 0.08 * u.gear
		u.hit *= 1.0 + 0.10 * u.gear
		u.every /= 1.0 + 0.10 * u.skill
	_prepare()


## Above 0 the group is better than average, below 0 it is worse.
func quality() -> int:
	return party.reduce(func(sum, p): return sum + p.skill + p.gear, 0)


## A weaker group pays better: this much more dust and experience.
func extra() -> float:
	return maxf(0, -quality()) * 0.1


## How long a friend needs to react to something on the ground.
func _react(u: Unit, from: float, to: float) -> float:
	return rng.randf_range(from, to) * [1.0, 0.6, 1.45][u.skill]


## Another step on the ladder, for the fights from here on.
func climb(to: int) -> void:
	rung = to
	twists = Loot.twists(to, dungeon)
	# Every twist is paid for with a little less damage.
	level = Loot.damage(to) * pow(0.92, twists.size())
	_prepare()


## Other gear, before a fight.
func equip(gear: Dictionary) -> void:
	kit.merge(gear, true)
	relic = kit.relic
	if phase == "ready":
		_prepare()


func _friend(n: String, role: String, hp: float, home: Vector2, every: float, hit: float) -> Unit:
	var u := Unit.new()
	u.id = next_id
	next_id += 1
	u.name = n
	u.role = role
	u.hp = hp
	u.max_hp = hp
	u.base_hp = hp
	u.home = home
	u.pos = home
	u.every = every
	u.hit = hit
	return u


func _enemy(kind: String, pos: Vector2) -> Unit:
	var u := Unit.new()
	var e: Dictionary = Dungeons.ENEMIES[kind]
	u.id = next_id
	next_id += 1
	u.friend = false
	u.kind = kind
	u.info = e
	u.boss = e.get("boss", false)
	u.home = pos
	u.pos = pos
	u.name = e.name
	u.hp = e.hp * Loot.toughness(rung)
	u.max_hp = u.hp
	u.hit = e.get("hit", 0)
	u.every = e.get("every", 1.5)
	u.radius = e.get("radius", 18)
	for m in e.get("moves", []):
		m = m.duplicate()
		if m.next is Array:
			m.next = rng.randf_range(m.next[0], m.next[1])
		if "hurried" in twists:
			m.every *= 0.8
		u.moves.append(m)
	u.swing = rng.randf_range(0.5, 1.5)
	return u


func fight() -> Dictionary:
	var at := where()
	return DUNGEONS[at[0]].fights[at[1]]


## Where this fight is from: [dungeon, pull]. A wager borrows its bosses from the other dungeons.
func where() -> Array:
	return rounds[pull] if rounds else [dungeon, pull]


func many() -> int:
	return rounds.size() if rounds else DUNGEONS[dungeon].fights.size()


## The Wager: five different bosses, every round a bit harder. Epic ones only when you beat them before.
func draw(seed_number: int, epic := false) -> void:
	var dice := RandomNumberGenerator.new()
	dice.seed = seed_number
	var all := []
	for d in DUNGEONS.size():
		if DUNGEONS[d].get("epic", false) and not epic:
			continue
		for p in DUNGEONS[d].fights.size():
			if DUNGEONS[d].fights[p].foes.any(func(k): return Dungeons.ENEMIES[k].get("boss", false)):
				all.append([d, p])
	var spare := Loot.TWISTS.keys()
	rounds = []
	extras = []
	while rounds.size() < 5:
		rounds.append(all.pop_at(dice.randi() % all.size()))
		extras.append(spare.pop_at(dice.randi() % spare.size()) if rounds.size() in [3, 5] else "")
	_prepare()


## Twists of this round of a wager.
func _round() -> void:
	twists = Loot.twists(rung, dungeon)
	level = Loot.damage(rung) * pow(0.92, twists.size()) * (1.0 + 0.04 * pull)
	for t in extras.slice(0, pull + 1):
		if t and t not in twists:
			twists.append(t)


## Everyone back on their feet, next group of enemies waiting.
func _prepare() -> void:
	if rounds:
		_round()
	elif DUNGEONS[dungeon].fights.is_empty():
		return
	phase = "ready"
	learned = pull if dungeon == 0 and not kit.all else 2
	storm = {}
	dark = 0.0
	chain = {}
	saved = []
	echo = {}
	restless = 9.0
	phoenix = false
	warded = []
	cast_count = 0
	fight_time = 0.0
	mana = MANA
	gcd = 0.0
	cds = {}
	charges = {}
	for s in healer.SPELLS:
		cds[s.id] = 0.0
		charges[s.id] = s.get("charges", 1)
	casting = {}
	queued = {}
	evangelism = 0.0
	holy = 0
	beacon = null
	own = {}
	slowed = 0.0
	cover = 0.0
	quick_hots = 0.0
	free_blood = false
	zones = []
	met = []
	summoned = false
	bell = 0.0
	bell_hits = 0
	for u in party:
		u.alive = true
		u.max_hp = u.base_hp * (1.0 + kit.hp) * (0.88 if "frail" in twists else 1.0) * (0.7 if relic == "glass" and u == me else 1.0)
		u.hp = u.max_hp
		u.pos = u.home
		u.shield = 0.0
		u.weak = 0.0
		u.atonement = 0.0
		u.guard = 0.0
		u.magic = {}
		u.swallow = {}
		u.greed = {}
		u.bleed = {}
		u.melt = 0.0
		u.hots = {}
		u.cast = {}
		u.hits = []
		u.took = []
		u.past = []
		u.died = -99.0
		u.dodge_at = -1.0
		u.swing = rng.randf_range(0.3, 1.3)
	foes = []
	var kinds: Array = fight().foes
	for i in kinds.size():
		foes.append(_enemy(kinds[i], Vector2(800 + 70 * (i % 2), 265 + (i - (kinds.size() - 1) / 2.0) * minf(78, 400.0 / kinds.size()))))
	foe = foes[0]
	healer.start(self)


func start() -> void:
	if phase == "ready":
		phase = "fight"
		events.append({t = "start"})


func go_on() -> void:
	if phase == "won" and pull < many() - 1:
		pull += 1
		_prepare()
	elif phase == "lost":
		_prepare()


func finished() -> bool:
	return phase == "won" and pull == many() - 1


func spell(id: String) -> Dictionary:
	for s in healer.SPELLS:
		if s.id == id:
			return s
	return {}


## The player presses a spell. `point` is the friend under the mouse, or null.
func press(id: String, point: Unit = null) -> void:
	if phase != "fight" or not me.alive:
		return
	var s := spell(id)
	if casting and casting.spell.id == id and s.has("hold"):
		_let_go()
		return
	healer.pressed(self, id)
	var target: Unit = null
	match s.on:
		"friend":
			target = point if point else selected
		"foe":
			target = foe
		"both":
			target = point if point else foe
		"self":
			target = me
	var busy: float = maxf(gcd, casting.left if casting else 0.0)
	if s.get("off_gcd", false):
		busy = 0.0
	if busy > QUEUE:
		return
	if busy > 0.0:
		queued = {id = id, target = target}
		return
	_begin(s, target)


## Whether you wear this many pieces of your class's set, see sets.gd.
func wears(many: int) -> bool:
	return kit.pieces >= many


func can_cast(s: Dictionary, target: Unit) -> String:
	if target == null or not target.alive:
		return "No target"
	if s.get("since", 0) > learned:
		return "You learn this in fight %d" % (s.since + 1)
	if charges[s.id] < 1:
		return "Not ready"
	if mana < s.mana:
		return "Not enough mana"
	if not free_blood and me.hp <= s.get("blood", 0) + 1:
		return "Not enough health"
	if holy < s.get("power", 0):
		return "Needs %d Holy Power" % s.power
	if s.has("reach") and me.pos.distance_to(target.pos) > s.reach + target.radius:
		return "Too far away"
	if s.has("cleans") and target.magic.is_empty():
		return "Nothing to remove"
	var no: String = healer.blocked(self, s.id, target)
	if no:
		return no
	if healer.cast_time(self, s) > 0 and walk != Vector2.ZERO and relic != "boots" and not s.get("mobile", false):
		return "Stand still to cast"
	return ""


func _begin(s: Dictionary, target: Unit) -> void:
	var no := can_cast(s, target)
	if no:
		events.append({t = "no", text = no})
		return
	if not s.get("off_gcd", false):
		gcd = healer.pause() * (0.92 if "quick" in kit.fx else 1.0)
	var seconds: float = healer.cast_time(self, s)
	if seconds > 0:
		casting = {spell = s, left = seconds, total = seconds, target = target, bolts = 0}
		if s.has("channel"):
			_pay(s)
		events.append({t = "cast"})
	else:
		_pay(s)
		_effect(s, target)


func _pay(s: Dictionary) -> void:
	mana -= s.mana
	holy -= s.get("power", 0)
	if s.has("blood") and not free_blood:
		me.hp -= s.blood
	if s.cd > 0:
		charges[s.id] -= 1
		if cds[s.id] <= 0:
			cds[s.id] = s.cd


func stop_cast() -> void:
	casting = {}
	queued = {}


## Ends a held spell. The longer it was held, the higher the stage.
func _let_go() -> void:
	var s: Dictionary = casting.spell
	own.stage = clampi(1 + int((casting.total - casting.left) / casting.total * 3 + 0.15), 1, 3)
	var target: Unit = casting.target
	casting = {}
	if mana >= s.mana:
		_pay(s)
		_effect(s, target)


func _effect(s: Dictionary, u: Unit) -> void:
	events.append({t = "spell", id = s.id, unit = u})
	healer.effect(self, s.id, u)
	if relic == "grimoire" and not s.has("channel") and (not s.get("off_gcd", false) or s.has("bottle")):
		cast_count += 1
		if cast_count >= 8 and u.alive and healer.blocked(self, s.id, u) == "" and holy >= s.get("power", 0):
			cast_count = 0
			events.append({t = "twice", unit = me})
			healer.effect(self, s.id, u)


func lowest(but: Unit = null) -> Unit:
	var low: Unit = null
	for p in party:
		if p.alive and p != but and (low == null or p.hp / p.max_hp < low.hp / low.max_hp):
			low = p
	return low


func heal_all(amount: float, from: String) -> void:
	for p in party:
		heal(p, amount, from)


## Gives back exactly this much, without luck.
func heal_exact(u: Unit, amount: float, from: String) -> void:
	amount = clampf(_eat(u, amount), 0, u.max_hp - u.hp)
	if u.alive and amount >= 1:
		u.hp += amount
		stats.healing += amount
		stats.by[from] = stats.by.get(from, 0.0) + amount
		events.append({t = "heal", unit = u, amount = amount, big = amount > 300, from = from})


func absorb(u: Unit, amount: float, seconds: float) -> void:
	if u.alive:
		u.shield = maxf(u.shield, amount * strength * (1.0 + kit.heal) * (1.3 if relic == "glass" else 1.0))
	u.shield_t = seconds


## Adds to what is there, up to `most`.
func absorb_more(u: Unit, amount: float, most: float, seconds: float) -> void:
	absorb(u, minf(most, u.shield / strength / (1.0 + kit.heal) / (1.3 if relic == "glass" else 1.0) + amount), seconds)


## Less damage for a while: part 0.5 is half.
func guard(u: Unit, seconds: float, part: float) -> void:
	u.guard = seconds
	u.guard_part = part


## Moves someone at once. Friends then stay there until the ground is safe.
func move(u: Unit, to: Vector2) -> void:
	u.pos = _inside(to)
	if u != me and zones:
		u.dodge_at = fight_time
		u.dodge_to = u.pos


## Brings a spell back earlier.
func sooner(id: String, seconds: float) -> void:
	if cds[id] > 0:
		cds[id] = maxf(0.01, cds[id] - seconds)


## Damage that reached this friend in the last seconds.
func recent(u: Unit, seconds: float) -> float:
	var sum := 0.0
	for t in u.took:
		if t[0] > fight_time - seconds:
			sum += t[1]
	return sum


## Health lost without a hit, such as a share of someone else's wound.
func lose(u: Unit, amount: float, from: String) -> void:
	u.hp -= amount
	u.hits.append({time = fight_time, from = from, amount = amount, soaked = 0.0, left = maxf(0, u.hp)})
	if u.hits.size() > 5:
		u.hits.pop_front()
	if u.hp <= 0 and not _saved(u):
		_die(u, from)


func heal(u: Unit, amount: float, from: String, boosted := true) -> void:
	if not u.alive:
		return
	amount *= rng.randf_range(0.95, 1.05)
	if from != "Beacon":
		# That is a copy of a heal that was already scaled.
		amount *= strength * _gear_power(u)
	if boosted:
		amount *= healer.power(self, u, from)
	var big: bool = rng.randf() < 0.15 + kit.crit and from not in ["Beacon", "Threads", "Hare"]
	if big:
		amount *= 1.5
	var left := _eat(u, amount)
	var real := minf(left, u.max_hp - u.hp)
	u.hp += real
	stats.healing += real
	stats.over += left - real
	if u.greed and real >= 1:
		for p in party:
			if p != u and p.alive:
				lose(p, real * GREED, u.greed.name)
		if not u.alive:
			return
	if relic == "lantern" and left - real > 15:
		var weak := lowest(u)
		if weak and weak.hp < weak.max_hp:
			heal_exact(weak, (left - real) * 0.5, "Lantern")
	stats.by[from] = stats.by.get(from, 0.0) + real
	if real >= 1:
		events.append({t = "heal", unit = u, amount = real, big = big, from = from})
	if "overflow" in kit.fx and left > real:
		u.shield = maxf(u.shield, minf(u.max_hp * 0.15, u.shield + (left - real) * 0.3))
		u.shield_t = maxf(u.shield_t, 8.0)
	if big and "ripple" in kit.fx:
		var low := lowest(u)
		if low:
			heal_exact(low, amount * 0.35, "Ripple")
	if big and "lucky" in kit.fx:
		for s in healer.SPELLS:
			sooner(s.id, 0.5)
	if boosted:
		healer.healed(self, u, amount, from)


## What gear adds to a heal on this friend.
func _gear_power(u: Unit) -> float:
	var k: float = 1.0 + kit.heal
	if relic == "glass":
		k *= 1.3
	if "kindle" in kit.fx and u.hp < u.max_hp * 0.35:
		k *= 1.3
	if "opener" in kit.fx and fight_time < 20:
		k *= 1.25
	if "last" in kit.fx and party.filter(func(p): return p.alive and p.hp < p.max_hp * 0.45).size() >= 2:
		k *= 1.25
	return k


## A wound such as Barnacles takes its part of a heal first.
func _eat(u: Unit, amount: float) -> float:
	if u.swallow.is_empty() or not u.alive:
		return amount
	var part := minf(amount, u.swallow.eats)
	u.swallow.eats -= part
	stats.healing += part
	events.append({t = "eaten", unit = u, amount = part})
	if u.swallow.eats <= 0:
		u.swallow = {}
		events.append({t = "closed", unit = u})
	return amount - part


## A heal over time, once a second. `bloom` heals when it runs out, `less` weakens every tick.
func hot(u: Unit, id: String, title: String, seconds: float, amount: float, bloom := 0.0, less := 0.0) -> void:
	if u.alive:
		u.hots[id] = {name = title, left = seconds, total = seconds, tick = 1.0, amount = amount, bloom = bloom, less = less}


## The same for the weakest friend who doesn't have it yet.
func hot_weakest(id: String, title: String, seconds: float, amount: float) -> void:
	var to: Unit = null
	for p in party:
		if p.alive and not p.hots.has(id) and (to == null or p.hp / p.max_hp < to.hp / to.max_hp):
			to = p
	if to:
		hot(to, id, title, seconds, amount)


func clean(u: Unit) -> void:
	stats.purified += 1
	var m := u.magic
	u.magic = {}
	if relic == "mirror":
		for p in party:
			heal_exact(p, 110.0 * (1.0 + kit.heal), "Mirror Shard")
	if m.has("bomb"):
		_explode(u, m, 1.0)


## For spells that remove magic along the way: a bomb stays until its carrier stands alone.
func wash(u: Unit) -> void:
	if u.alive and u.magic and clear(u):
		clean(u)


## A bomb hurts everyone near its carrier, and the carrier a bit.
func _explode(u: Unit, m: Dictionary, force: float) -> void:
	events.append({t = "bomb", pos = u.pos, r = BOMB})
	for p in party:
		if p.alive and p != u and p.pos.distance_to(u.pos) < BOMB:
			_hurt(p, m.bomb * force, m.name)
	_hurt(u, m.bomb * (0.25 if force <= 1 else 1.0), m.name)
	if u.alive and u != me:
		u.dodge_at = -1.0


## Whether removing this effect now hurts nobody else.
func clear(u: Unit) -> bool:
	return not u.magic.has("bomb") or party.all(func(p): return p == u or not p.alive or p.pos.distance_to(u.pos) > BOMB + 5)


func my_damage(u: Unit, amount: float) -> void:
	if not u.alive:
		return
	if "zeal" in kit.fx:
		amount *= 1.5
	stats.damage += amount
	_hurt(u, amount, "You")
	healer.damaged(self, amount)


func _hurt(u: Unit, amount: float, from: String) -> void:
	if not u.alive:
		return
	if u.friend:
		amount *= level * rng.randf_range(0.94, 1.06)
		amount *= 1.0 + u.melt
		if "thick" in kit.fx and u.role == "tank":
			amount *= 0.92
		if "ward" in kit.fx and u not in warded and amount > u.max_hp * 0.22:
			warded.append(u)
			amount *= 0.5
		if u.guard > 0:
			amount *= 1.0 - u.guard_part
		if cover > 0:
			amount *= 0.55
		amount = healer.incoming(self, u, amount)
		if not u.alive:
			return
		var soaked := minf(u.shield, amount)
		u.shield -= soaked
		amount -= soaked
		stats.absorbed += soaked
		u.hits.append({time = fight_time, from = from, amount = amount, soaked = soaked, left = maxf(0, u.hp - amount)})
		u.took.append([fight_time, minf(amount, u.hp)])
		if relic == "moonstone" and u not in saved and amount < u.hp and u.hp - amount < u.max_hp * 0.3:
			saved.append(u)
			u.shield = maxf(u.shield, 300.0 * (1.0 + kit.heal))
			u.shield_t = 10.0
			events.append({t = "phoenix", unit = u, moon = true})
		if u.hits.size() > 5:
			u.hits.pop_front()
		if soaked > 0:
			events.append({t = "soak", unit = u, amount = soaked})
	elif u.flying > 0:
		amount *= 0.5
	u.hp -= amount
	if amount >= 1:
		events.append({t = "hurt", unit = u, amount = amount, from = from})
	if u.hp <= 0 and not (u.friend and _saved(u)):
		_die(u, from)
	elif u.friend:
		healer.was_hurt(self, u)


func _saved(u: Unit) -> bool:
	if healer.saves(self, u):
		return true
	if relic == "phoenix" and not phoenix:
		phoenix = true
		u.hp = u.max_hp * 0.4
		events.append({t = "phoenix", unit = u})
		return true
	return false


## Takes a death back.
func revive(u: Unit, health: float) -> void:
	u.alive = true
	u.hp = minf(health, u.max_hp)
	u.took = []
	events.append({t = "praise", unit = u, text = "Alive again"})


func _die(u: Unit, from: String) -> void:
	u.hp = 0
	u.died = fight_time
	u.alive = false
	u.cast = {}
	u.shield = 0
	u.atonement = 0
	u.magic = {}
	u.swallow = {}
	u.greed = {}
	u.bleed = {}
	u.melt = 0.0
	u.hots = {}
	events.append({t = "death", unit = u})
	if u.friend:
		stats.deaths += 1
		deaths.append({unit = u.name, from = from, pull = pull, hits = u.hits.duplicate(), hint = _hint(from), time = fight_time})
	elif u.boss and foes.any(func(f): return f.alive and f.boss):
		# A sister is left, and she is furious.
		_meet("The last sister")
		for f in foes:
			if f.alive and f.boss:
				for m in f.moves:
					m.every *= 0.62
					m.next = minf(m.next, m.every)
				events.append({t = "say", text = "%s sings alone, and much faster!" % f.name})
	elif u.boss:
		# Its helpers fall with it.
		for f in foes:
			if f.alive:
				f.alive = false


func _hint(from: String) -> String:
	if Dungeons.HINTS.get(from, "").begins_with("Remove it with Q"):
		return "Purple magic:  " + healer.CURE
	if Dungeons.HINTS.has(from):
		return Dungeons.HINTS[from]
	if from == "The last bell":
		return healer.HINTS.last
	for k in Dungeons.ENEMIES.values():
		for m in k.get("moves", []):
			if m.name == from:
				return healer.HINTS.heavy if m.kind == "tank" else healer.HINTS.all if m.kind == "all" else healer.HINTS.bolt
	return healer.HINTS.other


func step(dt: float) -> void:
	time += dt
	if phase != "fight":
		return
	fight_time += dt
	stats.time += dt
	snapshot -= dt
	if snapshot <= 0:
		snapshot = 0.5
		for u in party:
			u.past.append(u.hp)
			if u.past.size() > 10:
				u.past.pop_front()
			while u.took and u.took[0][0] < fight_time - 6:
				u.took.pop_front()
	slowed = maxf(0, slowed - dt)
	cover = maxf(0, cover - dt)
	quick_hots = maxf(0, quick_hots - dt)
	healer.tick(self, dt)
	_my_turn(dt)
	for u in party:
		_friend_turn(u, dt)
	for u in foes.duplicate():
		_foe_turn(u, dt * (0.5 if slowed > 0 else 1.0))
	_twist(dt)
	_moon(dt)
	_storm(dt)
	_zones(dt)
	_check_end()


func _my_turn(dt: float) -> void:
	mana = minf(MANA, mana + 6.0 * dt)
	gcd = maxf(0, gcd - dt)
	evangelism = maxf(0, evangelism - dt)
	for s in healer.SPELLS:
		if cds[s.id] > 0:
			cds[s.id] -= dt * (1.5 if relic == "crown" and s.key == KEY_F else 1.0)
			if cds[s.id] <= 0:
				charges[s.id] += 1
				cds[s.id] = s.cd if charges[s.id] < s.get("charges", 1) else 0.0
	if not me.alive:
		casting = {}
		return
	if foe == null or not foe.alive:
		foe = _first(foes)
	if walk != Vector2.ZERO:
		me.pos = _inside(me.pos + walk.normalized() * 185 * (1.3 if "nimble" in kit.fx else 1.0) * dt)
		if casting and relic != "boots" and not casting.spell.get("mobile", false):
			stop_cast()
			events.append({t = "no", text = "Moving stopped your cast"})
	if casting:
		var s: Dictionary = casting.spell
		casting.left -= dt
		if not casting.target.alive:
			if casting.target.friend or foe == null:
				stop_cast()
				return
			casting.target = foe
		if s.has("channel"):
			var due := int((casting.total - casting.left) / casting.total * s.channel + 0.001)
			while casting.bolts < mini(due, s.channel):
				casting.bolts += 1
				_effect(s, casting.target)
		if casting.left <= 0 and s.has("hold"):
			_let_go()
		elif casting.left <= 0:
			var target: Unit = casting.target
			casting = {}
			if not s.has("channel"):
				if mana >= s.mana:
					_pay(s)
					_effect(s, target)
	if queued and gcd <= 0 and casting.is_empty():
		var q := queued
		queued = {}
		_begin(spell(q.id), q.target if q.target and q.target.alive else (foe if q.target and not q.target.friend else null))


func _first(list: Array[Unit]) -> Unit:
	for u in list:
		if u.alive:
			return u
	return null


func _inside(p: Vector2) -> Vector2:
	return p.clamp(ARENA.position, ARENA.end)


## Your party fights the casters and the helpers first.
func focus() -> Unit:
	var best: Unit = null
	for f in foes:
		if f.alive and (best == null or f.info.get("first", false) and not best.info.get("first", false)):
			best = f
	return best


func _friend_turn(u: Unit, dt: float) -> void:
	if not u.alive:
		return
	u.weak = maxf(0, u.weak - dt)
	u.atonement = maxf(0, u.atonement - dt)
	u.guard = maxf(0, u.guard - dt)
	u.shield_t -= dt
	if u.shield_t <= 0:
		u.shield = 0
	if u.magic:
		var m := u.magic
		m.left -= dt
		m.tick -= dt
		if m.tick <= 0:
			m.tick += 1.0
			_hurt(u, m.damage * (0.5 if "pure" in kit.fx else 1.0), m.name)
			m.damage += m.grow
		if m.left <= 0 and u.magic:
			u.magic = {}
			if m.has("bomb"):
				_explode(u, m, 1.7)
		if not u.alive:
			return
	if u.swallow:
		u.swallow.left -= dt
		if u.swallow.left <= 0:
			var w := u.swallow
			u.swallow = {}
			events.append({t = "burst", unit = u})
			_hurt(u, 200.0 + w.eats / maxf(level, 0.1), w.name)
			if not u.alive:
				return
	if u.bleed:
		u.bleed.left -= dt
		u.bleed.tick -= dt
		if u.bleed.tick <= 0:
			u.bleed.tick += 1.0
			_hurt(u, u.bleed.damage, u.bleed.name)
			if not u.alive:
				return
		if u.bleed.left <= 0:
			u.bleed = {}
	u.melt_t -= dt
	if u.melt_t <= 0:
		u.melt = 0.0
	for id in u.hots.keys():
		var h: Dictionary = u.hots[id]
		h.left -= dt
		h.tick -= dt * (2 if quick_hots > 0 else 1)
		if h.tick <= 0.001:
			h.tick += 1.0
			heal(u, h.amount, h.name)
			h.amount -= h.less
		if h.left <= 0:
			u.hots.erase(id)
			if h.bloom > 0:
				heal(u, h.bloom, h.name)
				healer.bloomed(self, u)
	if u == me:
		return
	# Walking: out of circles after a moment to react, otherwise to the own place.
	var goal := u.home
	if u.role == "melee":
		var f := focus()
		if f and f.flying <= 0:
			goal = f.pos + Vector2(-f.radius - 30, 26)
	if u.dodge_at >= 0:
		goal = u.pos if fight_time < u.dodge_at else u.dodge_to
		if zones.is_empty() and not u.magic.has("bomb"):
			u.dodge_at = -1.0
	u.pos = u.pos.move_toward(goal, 170 * dt)
	u.swing -= dt
	if u.swing <= 0:
		u.swing += u.every
		var f := focus()
		if u.role == "tank":
			f = _first(foes)
		if f and (u.role != "melee" or u.pos.distance_to(f.pos) < f.radius + 70):
			events.append({t = "attack", unit = u, target = f})
			_hurt(f, u.hit * rng.randf_range(0.9, 1.1), u.name)


func _victim() -> Unit:
	if party[0].alive:
		return party[0]
	for i in [2, 1, 3, 4]:
		if party[i].alive:
			return party[i]
	return null


func _random_friend(spare_tank := true) -> Unit:
	var list := party.filter(func(p): return p.alive and not (spare_tank and p.role == "tank"))
	if list.is_empty():
		return _victim()
	return list[rng.randi() % list.size()]


func _foe_turn(u: Unit, dt: float) -> void:
	if not u.alive:
		return
	var victim := _victim()
	if victim == null:
		return
	if u.info.has("flies"):
		_flight(u, dt)
	if u.hit > 0 and u.cast.is_empty() and u.flying <= 0:
		var away := u.pos - victim.pos
		var spread := Vector2(u.radius + 34, (u.home.y - 265) * (1.3 if u.boss else 0.55))
		u.pos = u.pos.move_toward(victim.pos + spread, 150 * dt)
		u.swing -= dt
		if u.swing <= 0 and away.length() < u.radius + 110:
			u.swing = u.every
			events.append({t = "attack", unit = u, target = victim})
			_hurt(victim, u.hit, u.name)
	if u.boss:
		_boss(u, dt)
	if u.flying > 0:
		return
	for m in u.moves:
		m.next -= dt
	if u.cast:
		u.cast.left -= dt
		if u.cast.target and not u.cast.target.alive:
			u.cast.target = victim if u.cast.kind == "tank" else _random_friend()
		if u.cast.left <= 0:
			var c := u.cast
			u.cast = {}
			_land(u, c)
		return
	var ready = null
	for m in u.moves:
		if m.next <= 0 and (ready == null or m.next < ready.next):
			ready = m
	if ready:
		ready.next = ready.every
		var target: Unit = null
		match ready.kind:
			"tank":
				target = victim
			"random":
				target = _random_friend()
			"magic":
				var clean := party.filter(func(p): return p.alive and p.magic.is_empty() and p.role != "tank")
				target = clean[rng.randi() % clean.size()] if clean else null
				if target == null:
					return
		u.cast = ready.duplicate()
		u.cast.merge({left = ready.cast, total = ready.cast, target = target})
		events.append({t = "foe_cast", name = ready.name, kind = ready.kind, boss = u.boss})


## The journal explains it after the fight.
func _meet(what: String) -> void:
	if what not in met:
		met.append(what)


func _land(u: Unit, c: Dictionary) -> void:
	_meet(c.name)
	match c.kind:
		"all":
			events.append({t = "toll", unit = u, bell = u.kind == "bell"})
			if c.has("storm"):
				var more: float = 1.25 if summoned else 1.0
				storm = {name = c.name, left = float(c.storm), total = float(c.storm), tick = 0.3, damage = c.damage * more, grow = c.get("grow", 0.0) * more}
				return
			if "echoing" in twists:
				echo = {left = 2.5, damage = c.damage * 0.4, name = c.name}
			for p in party:
				_hurt(p, c.damage, c.name)
		"tank", "random":
			if c.target:
				events.append({t = "bolt" if c.kind == "random" else "smash", unit = u, target = c.target})
				_hurt(c.target, c.damage, c.name)
				if "jagged" in twists and c.kind == "tank" and c.target.alive:
					c.target.bleed = {name = "Jagged wound", left = 8.0, total = 8.0, tick = 1.0, damage = 75.0}
				if c.has("melt") and c.target.alive:
					c.target.melt = minf(1.0, c.target.melt + c.melt)
					c.target.melt_t = 16.0
		"magic":
			if c.target and c.target.alive:
				c.target.magic = {name = c.name, left = 14.0, tick = 1.0, damage = float(c.damage), grow = c.grow}
				if c.has("bomb"):
					c.target.magic.bomb = c.bomb
					_run_away(c.target)
				events.append({t = "magic", unit = c.target})
		"judge":
			events.append({t = "toll", unit = u, bell = false})
			for p in party:
				if p.alive and p.hp < p.max_hp * c.need:
					events.append({t = "smash", unit = u, target = p})
					_hurt(p, c.damage, c.name)
		"dark":
			dark = float(c.lasts)
			events.append({t = "say", text = "It gets dark!"})
		"greed":
			var list := party.filter(func(p): return p.alive and p.role != "tank" and p.greed.is_empty())
			if list:
				var p: Unit = list[rng.randi() % list.size()]
				p.greed = {name = c.name, left = float(c.lasts), total = float(c.lasts)}
				events.append({t = "wound", unit = p, kind = c.kind})
				_hurt(p, c.damage, c.name)
		"link":
			var list := party.filter(func(p): return p.alive and p.role != "tank")
			if list.size() >= 2:
				var a: Unit = list.pop_at(rng.randi() % list.size())
				var b: Unit = list.pop_at(rng.randi() % list.size())
				chain = {a = a, b = b, name = c.name, left = float(c.lasts), total = float(c.lasts), tick = 1.0, damage = float(c.damage)}
				for p in [a, b]:
					events.append({t = "wound", unit = p, kind = c.kind})
				# One of them starts lower, so there is something to do.
				_hurt(a, a.max_hp * 0.3, c.name)
		"swallow", "bleed":
			var list := party.filter(func(p): return p.alive and p.role != "tank" and p.swallow.is_empty() and p.bleed.is_empty())
			for i in c.get("count", 1):
				if list.is_empty():
					break
				var p: Unit = list.pop_at(rng.randi() % list.size())
				events.append({t = "wound", unit = p, kind = c.kind})
				if c.kind == "swallow":
					p.swallow = {name = c.name, left = 11.0, total = 11.0, eats = c.eats * level, most = c.eats * level, damage = c.damage}
					_hurt(p, c.damage, c.name)
				else:
					p.bleed = {name = c.name, left = float(c.lasts), total = float(c.lasts), tick = 1.0, damage = float(c.damage)}
		"zone":
			match c.get("shape", "stones"):
				"stones":
					# One under you, one under someone else.
					for p in [me, _random_friend()]:
						if p and p.alive:
							_zone(p.pos, 74.0, c.damage, c.name)
				"wall":
					# A wall from top to bottom through you, with one gap that is not where you stand.
					var gap := rng.randi() % 4
					if absf(ARENA.position.y + 35 + gap * 93 - me.pos.y) < 50:
						gap = (gap + 1 + rng.randi() % 2) % 4
					for x in [me.pos.x, me.pos.x + 130]:
						for i in 4:
							if i != gap:
								_zone(Vector2(x, ARENA.position.y + 35 + i * 93), 62.0, c.damage, c.name)
					_scatter()
				"line":
					# From the enemy through a friend, all the way to the wall.
					var to := _random_friend().pos
					var step_by := (to - u.pos).normalized() * 88
					var at := u.pos + step_by * 1.6
					while ARENA.grow(30).has_point(at):
						_zone(at, 54.0, c.damage, c.name)
						at += step_by
					_scatter()


## The carrier of a bomb runs to the emptiest corner.
func _run_away(u: Unit) -> void:
	if u == me:
		return
	u.dodge_at = fight_time + _react(u, 0.3, 0.8)
	u.dodge_to = lonely(u)


## The nearest good place far from everyone else.
func lonely(u: Unit) -> Vector2:
	var best := u.pos
	var most := -INF
	for p in [Vector2(120, 110), Vector2(120, 265), Vector2(120, 420), Vector2(400, 425), Vector2(620, 430), Vector2(250, 110), Vector2(250, 425)]:
		var near := INF
		for f in party:
			if f != u and f.alive:
				near = minf(near, f.pos.distance_to(p))
		var good: float = minf(near, BOMB + 40) * 4 - p.distance_to(u.pos) - (800.0 if in_zone(p, 20) else 0.0)
		if good > most:
			most = good
			best = p
	return best


func in_zone(p: Vector2, more := 0.0) -> bool:
	return zones.any(func(z): return p.distance_to(z.pos) < z.r + more)


## The nearest place outside of every circle.
func safe(from: Vector2) -> Vector2:
	if not in_zone(from, 12):
		return from
	for far in range(30, 420, 30):
		var best := Vector2.INF
		for i in 16:
			var p := from + Vector2.from_angle(i * TAU / 16) * far
			if ARENA.has_point(p) and not in_zone(p, 16):
				if best == Vector2.INF or p.distance_to(Vector2(450, 265)) < best.distance_to(Vector2(450, 265)):
					best = p
		if best != Vector2.INF:
			return best
	return from


## Friends look for a safe place after a moment to react.
func _scatter() -> void:
	for p in party:
		if p != me and p.alive and p.role != "tank" and in_zone(p.pos, 12):
			p.dodge_at = fight_time + _react(p, 0.3, 1.1)
			p.dodge_to = safe(p.pos)


func _zone(at: Vector2, r: float, damage: float, from: String) -> void:
	zones.append({pos = at, r = r, warn = 2.0, left = 4.5, tick = 0.0, damage = damage, name = from})
	if from != "Falling Stones":
		return
	for p in party:
		if p != me and p.alive and p.role != "tank" and p.pos.distance_to(at) < r + 15:
			var away := p.pos - at
			if away.length() < 5:
				away = Vector2(-1, rng.randf_range(-0.6, 0.6))
			p.dodge_at = fight_time + _react(p, 0.4, 1.7)
			p.dodge_to = _inside(at + away.normalized() * (r + 35))


## What the depths add to every fight.
func _twist(dt: float) -> void:
	if echo:
		echo.left -= dt
		if echo.left <= 0:
			events.append({t = "wave"})
			for p in party:
				_hurt(p, echo.damage, echo.name)
			echo = {}
	if "restless" in twists:
		restless -= dt
		if restless <= 0:
			restless = 10.0
			for p in [me, _random_friend()]:
				_zone(p.pos, 62.0, 200.0, "Restless ground")
				zones[-1].left = 3.0
			_scatter()


## The tricks of The Hollow Moon.
func _moon(dt: float) -> void:
	dark = maxf(0, dark - dt)
	for p in party:
		if p.greed:
			p.greed.left -= dt
			if p.greed.left <= 0:
				p.greed = {}
	if chain.is_empty():
		return
	chain.left -= dt
	chain.tick -= dt
	if chain.left <= 0 or not chain.a.alive or not chain.b.alive:
		chain = {}
		return
	if chain.tick <= 0:
		chain.tick += 1.0
		if gap() > GAP:
			var both := [chain.a, chain.b]
			var c := chain
			for p in both:
				_hurt(p, c.damage, c.name)


## How far apart the health of the two in Chains is.
func gap() -> float:
	return absf(chain.a.hp / chain.a.max_hp - chain.b.hp / chain.b.max_hp) if chain else 0.0


func _storm(dt: float) -> void:
	if storm.is_empty():
		return
	storm.left -= dt
	storm.tick -= dt
	if storm.tick <= 0:
		storm.tick += 1.0
		events.append({t = "wave"})
		for p in party:
			_hurt(p, storm.damage, storm.name)
		storm.damage += storm.grow
	if storm.left <= 0:
		storm = {}


## A dragon takes off when its health is low enough, and rains fire until it lands.
func _flight(u: Unit, dt: float) -> void:
	if u.flying > 0:
		u.flying -= dt
		u.pos = u.pos.move_toward(Vector2(740, 225), 260 * dt)
		if int((u.flying + dt) / 2.4) != int(u.flying / 2.4) and u.flying > 2:
			for p in [me, _random_friend()]:
				_zone(p.pos, 62.0, 230.0, "Burning rain")
				zones[-1].left = 3.0
			_scatter()
		if u.flying <= 0:
			events.append({t = "say", text = "%s lands" % u.name})
			for m in u.moves:
				m.next = maxf(m.next, 3.0)
	elif u.flights < u.info.flies.size() and u.hp < u.max_hp * u.info.flies[u.flights] and u.cast.is_empty():
		u.flights += 1
		u.flying = 12.0
		_meet("Ashfall")
		storm = {name = "Ashfall", left = 12.0, total = 12.0, tick = 1.5, damage = 78.0 + 10.0 * u.flights, grow = 0.0}
		events.append({t = "say", text = "%s takes off!" % u.name})
		events.append({t = "last"})


func _zones(dt: float) -> void:
	for z in zones:
		if z.warn > 0:
			z.warn -= dt
			if z.warn <= 0:
				events.append({t = "stones", pos = z.pos, r = z.r})
			continue
		z.left -= dt
		z.tick -= dt
		if z.tick <= 0:
			for p in party:
				if p.alive and p.role != "tank" and p.pos.distance_to(z.pos) < z.r:
					_hurt(p, z.damage if z.tick > -0.5 and not z.has("hit") else z.damage * 0.35, z.name)
			z.tick = 1.0
			z.hit = true
	zones = zones.filter(func(z): return z.left > 0)


func _boss(u: Unit, dt: float) -> void:
	if not summoned and u.hp < u.max_hp * u.info.get("helpers_at", 0.0):
		summoned = true
		_meet({bell = "Mourners", brine = "Brine Witches", king = "Shades"}[u.kind])
		for y in [150, 390]:
			foes.append(_enemy(u.info.helpers, Vector2(1010, y)))
		events.append({t = "help", text = "Two %ses rise from the water" % foes[-1].name if u.info.helpers == "spawn" else "%ss join the fight" % foes[-1].name})
	if u.kind != "bell":
		return
	if u.hp < u.max_hp * 0.3:
		if bell_hits == 0 and bell == 0.0:
			events.append({t = "last"})
			events.append({t = "say", text = "The bell will not stop!"})
			bell = 2.0
		bell -= dt
		if bell <= 0:
			bell = 2.0
			bell_hits += 1
			_meet("The last bell")
			for p in party:
				_hurt(p, 36.0 + 4.0 * bell_hits, "The last bell")


func _check_end() -> void:
	if _first(foes) == null:
		phase = "won"
		stop_cast()
		zones = []
		events.append({t = "won"})
	elif not me.alive or party.filter(func(p): return p.alive).size() < 2:
		phase = "lost"
		stats.wipes += 1
		why = "You died" if not me.alive else "Your party died"
		events.append({t = "lost"})


## What the enemies do next, soonest first: [{name, left}]
func upcoming() -> Array:
	var list := []
	for f in foes:
		if f.alive and f.flying <= 0:
			for m in f.moves:
				if m.kind != "random" and f.cast.get("name", "") != m.name:
					list.append({name = m.name, left = maxf(0, m.next), kind = m.kind})
	list.sort_custom(func(a, b): return a.left < b.left)
	return list
