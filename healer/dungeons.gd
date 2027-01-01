extends RefCounted
## Every dungeon, fight and enemy. Each fight asks for another way of healing, `plan` says which.
## Kinds of enemy spells:
##   tank    a heavy hit on one friend; `melt` makes them take more damage for a while
##   all     hits everyone; `storm` keeps hitting everyone for that many seconds
##   random  a bolt at a friend
##   magic   an effect you can remove; a `bomb` hurts everyone near its carrier when you do
##   swallow a wound that eats healing, and bursts when it is not closed in time
##   bleed   wounds that can't be removed
##   judge   at the end of the cast, everyone below `need` of their health is hit very hard
##   link    two friends in chains: both are hurt every second while one has much more health than the other
##   greed   healing this friend hurts everyone else, for `lasts` seconds
##   dark    you can't see anyone's health, except of those who are nearly dead
##   zone    circles on the ground, `shape` is stones, wall or line

const DUNGEONS := [
	{name = "The Bell Crypt", about = "Learn your spells. One boss.", floor = [Color("262c32"), Color("2e3439")], fire = Color("ffb050"), fights = [
		{name = "The crypt stairs", learn = ["Shadow Bolt"], foes = ["skeleton", "skeleton", "skeleton", "cultist"],
			brief = "Skeletons chew on the tank. The cultist shoots at random friends."},
		{name = "The bone yard", learn = ["Smash", "Rot", "Shadow Bolt"], foes = ["warlock", "skeleton", "brute", "brute", "skeleton", "warlock"],
			brief = "Brutes wind up a Smash on the tank. Warlocks cast Rot, harmful magic, shown in purple."},
		{name = "The Bell Keeper", learn = ["Grave Mark", "Toll", "Falling Stones", "Crushing Blow", "Mourners", "The last bell"], foes = ["bell"],
			brief = "Toll hits everyone, Crushing Blow the tank. Grave Mark grows until you remove it. Walk out of red circles. Help arrives at 60%, and below 30% the bell never stops."},
	]},
	{name = "The Drowned Temple", about = "Wounds that swallow healing. Two bosses.", floor = [Color("1d2f36"), Color("24393f")], fire = Color("58d8e0"), fights = [
		{name = "The flooded stairs", learn = ["Brine Bolt", "Barnacles"], foes = ["drowned", "leech", "drowned", "drowned", "drowned", "leech", "drowned"],
			brief = "A whole group. Leech Witches cast Barnacles: a green wound that swallows healing.",
			plan = ["Your approach: one big heal after another on the same friend.", "Close the green wound before its time runs out, or it bursts.", "The friend's health only rises again once the wound is closed."]},
		{name = "The Twin Sirens", learn = ["Brine Bolt", "Sorrow", "Duet", "Barnacles", "The last sister"], foes = ["sela", "mira"],
			brief = "Two bosses at once. Their Duet hurts everyone for 6 s, again and again. When one sister dies, the other sings much faster.",
			plan = ["Your approach: steady healing for the whole party, never a pause.", "Save your longest spells for the moment when the first sister dies.", "Sorrow is purple magic, but leave nobody waiting for it in a Duet."]},
		{name = "Mother Brine", learn = ["Barnacles", "Claw", "High Tide", "Geysers", "Brine Witches"], foes = ["brine"],
			brief = "High Tide hurts everyone for 8 s, more each second. Geysers leave only one gap. Barnacles grow on two friends. Below half, two witches rise and the tide gets stronger.",
			plan = ["Your approach: protect before the tide, and heal while it rises, not after it.", "Close Barnacles before the next High Tide starts.", "Look for the gap between the geysers and walk there first."]},
	]},
	{name = "The Ember Forge", about = "Bombs, bleeding and a dragon. Two bosses.", floor = [Color("33241f"), Color("3d2a23")], fire = Color("ff6a30"), fights = [
		{name = "The coal tunnels", learn = ["Fire Bolt", "Living Bomb", "Molten Smash"], foes = ["imp", "slag", "priest", "priest", "slag", "imp"],
			brief = "A whole group. Fire Priests turn a friend into a Living Bomb. Removing it makes it explode at once, and hurts everyone nearby.",
			plan = ["Your approach: patience. The friend with the bomb runs away from the others.", "Wait until the warning says Press. If you carry it, walk away yourself."]},
		{name = "The Anvil Golem", learn = ["Shrapnel", "Hammer Blow", "Steam"], foes = ["golem"],
			brief = "Every Hammer Blow melts the tank's armor, so the next one hurts more. Shrapnel makes three friends bleed, and nothing removes that.",
			plan = ["Your approach: two jobs at once. Look after the tank first, the bleeding second.", "Heals over time and party heals are best against Shrapnel.", "Keep your protection for a tank with melted armor."]},
		{name = "Vharok, the Ember Drake", learn = ["Fire Breath", "Molten Bite", "Living Bomb", "Wing Beat", "Ashfall"], foes = ["drake"],
			brief = "On the ground he bites the tank and breathes lines of fire. At 70% and 35% he takes off: Ashfall hurts everyone for 12 s and fire rains down.",
			plan = ["Your approach: save. Spend little while he is on the ground.", "When he takes off, use everything you have: shields first, then party heals.", "Living Bomb: wait until its carrier stands alone, then remove it."]},
	]},
	# `epic`: opened with seals, and open until you beat it.
	{name = "The Hollow Moon", about = "Epic. Three bosses, unlike any other.", epic = true, floor = [Color("23233a"), Color("2c2c48")], fire = Color("b8c4ff"), fights = [
		{name = "The Gaoler", learn = ["Chains", "Iron Rain", "Verdict", "Maul"], foes = ["gaoler"],
			brief = "Chains hurt two friends while one has much more health than the other. Verdict strikes down everyone below 70% health.",
			plan = ["Your approach: nobody may be forgotten. It counts who is lowest, not how much you heal.", "After Iron Rain you have a few seconds to get everyone above 70%.", "In Chains, heal only the one with less health."]},
		{name = "The Moth Queen", learn = ["Greed", "Nightfall", "Dust Storm", "Moonlight"], foes = ["moth"],
			brief = "While Greed lies on a friend, healing them hurts everyone else. In Nightfall you can't see how much health anyone has.",
			plan = ["Your approach: hold back. The right heal at the wrong moment hurts your friends.", "Shields are fine under Greed. Healing is only for someone who would die.", "Before Nightfall, get everyone up and put heals over time on them."]},
		{name = "The Hollow King", learn = ["Kingsblow", "Greed", "Verdict", "Nightfall", "Eclipse", "Shades"], foes = ["king"],
			brief = "He knows the tricks of the others, and uses them together. At half health his Shades join him.",
			plan = ["Your approach: look ahead. Two of his spells at once are the real danger.", "A friend with Greed who is below 70% when Verdict comes needs healing anyway.", "Keep your rescue for the time after the Shades arrive."]},
	]},
	# `wager`: paid for every try. The fights are bosses of the other dungeons, drawn by sim.gd.
	{name = "The Wager", about = "Random bosses. Leave with the pot, or risk it.", wager = true, floor = [Color("2f2418"), Color("3a2c1c")], fire = Color("ffd24a"), fights = []},
]

## What the pot of The Wager grows by after every boss, in seals.
const POT := [8, 14, 22, 34, 52]

## next is when a spell comes first, [from, to] is random.
const ENEMIES := {
	skeleton = {name = "Skeleton", hp = 1500, hit = 52, every = 1.7},
	cultist = {name = "Cultist", hp = 1700, first = true, moves = [{name = "Shadow Bolt", next = 1.5, every = 3.6, cast = 1.8, damage = 190, kind = "random"}]},
	mourner = {name = "Mourner", hp = 1500, first = true, moves = [{name = "Shadow Bolt", next = 1.5, every = 3.6, cast = 1.8, damage = 190, kind = "random"}]},
	brute = {name = "Bone Brute", hp = 3100, hit = 68, every = 2.0, radius = 25, moves = [
		{name = "Smash", next = [5, 11], every = 13.0, cast = 2.6, damage = 620, kind = "tank"}]},
	warlock = {name = "Warlock", hp = 2100, first = true, moves = [
		{name = "Rot", next = [2, 7], every = 10.0, cast = 1.5, damage = 38, kind = "magic", grow = 1.0},
		{name = "Shadow Bolt", next = 3.0, every = 4.2, cast = 1.8, damage = 170, kind = "random"}]},
	bell = {name = "The Bell Keeper", hp = 29000, hit = 96, every = 1.6, radius = 44, boss = true, helpers = "mourner", helpers_at = 0.6, moves = [
		{name = "Toll", next = 13.0, every = 24.0, cast = 3.0, damage = 370, kind = "all"},
		{name = "Crushing Blow", next = 22.0, every = 21.0, cast = 2.6, damage = 860, kind = "tank"},
		{name = "Grave Mark", next = 7.0, every = 17.0, cast = 1.2, damage = 24, kind = "magic", grow = 6.0},
		{name = "Falling Stones", next = 17.0, every = 14.0, cast = 0.8, damage = 260, kind = "zone"}]},

	drowned = {name = "Drowned", hp = 1900, hit = 62, every = 1.7},
	leech = {name = "Leech Witch", hp = 2300, first = true, moves = [
		{name = "Barnacles", next = [3, 7], every = 9.0, cast = 2.0, damage = 290, kind = "swallow", eats = 470},
		{name = "Brine Bolt", next = 2.0, every = 3.8, cast = 1.7, damage = 180, kind = "random"}]},
	spawn = {name = "Brine Witch", hp = 1700, first = true, moves = [
		{name = "Barnacles", next = [4, 8], every = 14.0, cast = 2.2, damage = 200, kind = "swallow", eats = 300},
		{name = "Brine Bolt", next = 2.0, every = 4.6, cast = 1.8, damage = 130, kind = "random"}]},
	sela = {name = "Sela", hp = 13500, hit = 70, every = 1.7, radius = 30, boss = true, moves = [
		{name = "Duet", next = 8.0, every = 21.0, cast = 2.2, damage = 70, kind = "all", storm = 6},
		{name = "Barnacles", next = 17.0, every = 22.0, cast = 1.8, damage = 230, kind = "swallow", eats = 380}]},
	mira = {name = "Mira", hp = 13500, hit = 46, every = 1.7, radius = 30, boss = true, moves = [
		{name = "Duet", next = 18.5, every = 21.0, cast = 2.2, damage = 70, kind = "all", storm = 6},
		{name = "Sorrow", next = 6.0, every = 16.0, cast = 1.4, damage = 34, kind = "magic", grow = 3.0},
		{name = "Brine Bolt", next = 4.0, every = 7.0, cast = 1.6, damage = 170, kind = "random"}]},
	brine = {name = "Mother Brine", hp = 26000, hit = 92, every = 1.6, radius = 46, boss = true, helpers = "spawn", helpers_at = 0.5, moves = [
		{name = "High Tide", next = 15.0, every = 30.0, cast = 3.0, damage = 42, kind = "all", storm = 8, grow = 7.0},
		{name = "Claw", next = 10.0, every = 19.0, cast = 2.6, damage = 800, kind = "tank"},
		{name = "Barnacles", next = 5.0, every = 24.0, cast = 1.8, damage = 240, kind = "swallow", eats = 360, count = 2},
		{name = "Geysers", next = 27.0, every = 19.0, cast = 1.0, damage = 300, kind = "zone", shape = "wall"}]},

	imp = {name = "Imp", hp = 1300, hit = 44, every = 1.5, radius = 15},
	slag = {name = "Slag Brute", hp = 3200, hit = 64, every = 2.0, radius = 25, moves = [
		{name = "Molten Smash", next = [6, 12], every = 14.0, cast = 2.6, damage = 440, kind = "tank", melt = 0.15}]},
	priest = {name = "Fire Priest", hp = 2500, first = true, moves = [
		{name = "Living Bomb", next = [3, 8], every = 15.0, cast = 1.5, damage = 26, kind = "magic", grow = 2.0, bomb = 330},
		{name = "Fire Bolt", next = 2.0, every = 4.4, cast = 1.8, damage = 160, kind = "random"}]},
	golem = {name = "The Anvil Golem", hp = 27000, hit = 84, every = 1.8, radius = 42, boss = true, moves = [
		{name = "Hammer Blow", next = 9.0, every = 13.0, cast = 2.6, damage = 540, kind = "tank", melt = 0.25},
		{name = "Shrapnel", next = 5.0, every = 18.0, cast = 1.6, damage = 48, kind = "bleed", lasts = 10, count = 3},
		{name = "Steam", next = 24.0, every = 29.0, cast = 2.6, damage = 300, kind = "all"}]},
	drake = {name = "Vharok", hp = 31000, hit = 92, every = 1.6, radius = 50, boss = true, flies = [0.7, 0.35], moves = [
		{name = "Molten Bite", next = 14.0, every = 20.0, cast = 2.4, damage = 780, kind = "tank", melt = 0.25},
		{name = "Fire Breath", next = 8.0, every = 15.0, cast = 1.2, damage = 290, kind = "zone", shape = "line"},
		{name = "Living Bomb", next = 20.0, every = 26.0, cast = 1.4, damage = 26, kind = "magic", grow = 2.0, bomb = 330},
		{name = "Wing Beat", next = 28.0, every = 31.0, cast = 2.6, damage = 360, kind = "all"}]},

	gaoler = {name = "The Gaoler", hp = 32000, hit = 112, every = 1.7, radius = 44, boss = true, moves = [
		{name = "Chains", next = 5.0, every = 20.0, cast = 1.6, damage = 105, kind = "link", lasts = 11},
		{name = "Iron Rain", next = 12.0, every = 24.0, cast = 2.0, damage = 370, kind = "all"},
		{name = "Verdict", next = 15.0, every = 24.0, cast = 4.5, damage = 850, kind = "judge", need = 0.7},
		{name = "Maul", next = 26.0, every = 24.0, cast = 2.6, damage = 980, kind = "tank"}]},
	moth = {name = "The Moth Queen", hp = 32000, hit = 108, every = 1.6, radius = 44, boss = true, moves = [
		{name = "Greed", next = 6.0, every = 14.0, cast = 1.5, damage = 350, kind = "greed", lasts = 8},
		{name = "Nightfall", next = 11.0, every = 26.0, cast = 2.0, damage = 0, kind = "dark", lasts = 8},
		{name = "Dust Storm", next = 15.0, every = 26.0, cast = 2.4, damage = 96, kind = "all", storm = 6},
		{name = "Moonlight", next = 22.0, every = 14.0, cast = 0.8, damage = 330, kind = "zone"}]},
	shade = {name = "Shade", hp = 1900, first = true, moves = [
		{name = "Shadow Bolt", next = 1.5, every = 4.0, cast = 1.8, damage = 190, kind = "random"}]},
	king = {name = "The Hollow King", hp = 35000, hit = 110, every = 1.6, radius = 48, boss = true, helpers = "shade", helpers_at = 0.5, moves = [
		{name = "Kingsblow", next = 9.0, every = 21.0, cast = 2.6, damage = 820, kind = "tank", melt = 0.2},
		{name = "Greed", next = 5.0, every = 21.0, cast = 1.5, damage = 300, kind = "greed", lasts = 7},
		{name = "Eclipse", next = 14.0, every = 27.0, cast = 2.6, damage = 370, kind = "all"},
		{name = "Verdict", next = 17.5, every = 27.0, cast = 4.5, damage = 750, kind = "judge", need = 0.7},
		{name = "Nightfall", next = 24.0, every = 27.0, cast = 2.0, damage = 0, kind = "dark", lasts = 7}]},
}

## What to learn from a death. Everything else comes from the healer class.
const HINTS := {
	"Chains": "Both are hurt while their health is far apart. Heal the one with less, and leave the other alone.",
	"Verdict": "Everyone below 70% is struck down. Get all of them above the line before it ends.",
	"Greed": "Healing that friend hurt everyone else. Wait until it is over, unless they would die.",
	"Rot": "Remove it with Q. The longer you wait, the more it hurts.",
	"Grave Mark": "Remove it with Q. The longer you wait, the more it hurts.",
	"Sorrow": "Remove it with Q. The longer you wait, the more it hurts.",
	"Falling Stones": "Walk out of the red circle with W A S D.",
	"Geysers": "There is one gap in the wall of circles. Walk there as soon as they show.",
	"Fire Breath": "The line goes through one friend. Step to the side of it.",
	"Burning rain": "Keep walking while the drake is in the air.",
	"Restless ground": "These circles come every 10 s here. Keep an eye on your feet.",
	"Jagged wound": "In this depth every heavy hit leaves a wound. Keep healing the tank after the blow.",
	"Barnacles": "Keep healing the same friend until the green wound is closed.",
	"Living Bomb": "Remove it only when its carrier stands alone. Too long is bad too: it explodes by itself.",
	"Shrapnel": "It can't be removed. Heal all three bleeding friends with party heals or heals over time.",
}

## The journal: name of a danger -> [kind, what to know]. Shown only after the player met it in a fight.
## Every fight lists its dangers in `learn`; sim.gd notes them in `met` when they happen.
const LESSONS := {
	"Chains": ["link", "Ties two friends for 11 s. Both are hurt while their health is far apart: heal only the lower one."],
	"Verdict": ["judge", "Strikes down everyone below 70% health when the cast ends. The line on the health bars shows it."],
	"Greed": ["greed", "For some seconds, healing this friend hurts everyone else. Shields are fine. Heal them only if they would die."],
	"Nightfall": ["dark", "Hides everyone's health for some seconds. Only friends below 35% still show. Prepare, then trust your feeling."],
	"Iron Rain": ["all", "One hit on everyone, and Verdict follows soon after. Heal the whole party at once."],
	"Dust Storm": ["all", "Hurts everyone for 5 s, and often starts in the dark."],
	"Eclipse": ["all", "One hit on everyone, and Verdict follows soon after."],
	"Maul": ["tank", "A heavy hit on the tank. It comes right after Verdict, so keep one protection back."],
	"Kingsblow": ["tank", "A heavy hit that melts armor for 16 s, so the next one is worse."],
	"Moonlight": ["zone", "Circles fall under you and a friend. Walk out before they land."],
	"Shades": ["random", "At half health two Shades join and shoot at random friends. Your party fights them first."],
	"Shadow Bolt": ["random", "Hits one random friend, every few seconds. Nobody should be low for long."],
	"Brine Bolt": ["random", "Hits one random friend, every few seconds. Nobody should be low for long."],
	"Fire Bolt": ["random", "Hits one random friend, every few seconds. Nobody should be low for long."],
	"Smash": ["tank", "A slow, heavy hit on the tank. Protect before it lands, or heal the tank up first."],
	"Crushing Blow": ["tank", "The heaviest hit in the crypt. The tank needs protection or nearly full health."],
	"Claw": ["tank", "A heavy hit on the tank. It often comes close to High Tide, so save something for it."],
	"Molten Smash": ["tank", "A heavy hit that melts armor: the tank takes more damage for 16 s afterwards."],
	"Hammer Blow": ["tank", "Melts armor, and every further blow hurts more. Keep protection for a tank with melted armor."],
	"Molten Bite": ["tank", "A heavy hit that melts the tank's armor for 16 s. Protect the second one rather than the first."],
	"Rot": ["magic", "Purple magic that hurts more every second. The sooner you deal with it, the better."],
	"Grave Mark": ["magic", "Starts small and grows fast. After a few seconds it kills, so it can't wait."],
	"Sorrow": ["magic", "Grows every second. Deal with it before the next Duet starts."],
	"Living Bomb": ["magic", "Explodes when it is removed, and harder when it runs out. The carrier must stand alone first."],
	"Toll": ["all", "Everyone is hit at once. Protect during the long cast, heal the whole party right after."],
	"Duet": ["all", "Hurts everyone for 6 s. Keep party healing running, never stop for long."],
	"High Tide": ["all", "Hurts everyone for 8 s, more each second. Protect before it, and heal while it rises."],
	"Steam": ["all", "One hit on everyone. It hurts most while friends still bleed from Shrapnel."],
	"Wing Beat": ["all", "One hit on everyone, while he is on the ground."],
	"Ashfall": ["all", "At 70% and 35% he flies for 12 s: ash hurts everyone and fire rains. Save your big spells, keep walking."],
	"Falling Stones": ["zone", "Circles fall under you and a friend. Walk out before they land, and stay out."],
	"Geysers": ["zone", "A wall of circles with one gap. Walk to the gap as soon as they show."],
	"Fire Breath": ["zone", "A line of fire through one friend. One step to the side is enough."],
	"Barnacles": ["swallow", "A green wound that swallows healing. Heal the same friend until it closes, or it bursts."],
	"Shrapnel": ["bleed", "Three friends bleed for 10 s and nothing removes it. Use party heals or heals over time."],
	"Mourners": ["random", "At 60% two Mourners join and shoot at random friends. Your party fights them first."],
	"Brine Witches": ["random", "At half health two witches rise with more Barnacles, and High Tide gets stronger."],
	"The last sister": ["all", "When one sister dies, the other sings much faster. Save your long spells for that moment."],
	"The last bell": ["all", "Below 30% the bell hits everyone every 2 s, harder each time. Save your rescue for it, then hurry."],
}
