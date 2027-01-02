extends RefCounted
## A set of three pieces for every class. Pieces lie over the gear that all classes share, so nothing has to be swapped:
## the class they belong to wears them as soon as it finds them. Every piece makes its heals and shields a little stronger,
## two and three pieces change how it plays (each class file asks sim.wears(2) or sim.wears(3)).

const SLOTS := ["staff", "robe", "ring"]
const COLOR := Color("7be08a")
const EACH := 0.02      ## More healing for every piece.

## `from`: the dungeon where the last boss carries each piece. `two` and `three` are [text, spells whose tooltip says it].
const SETS := {
	disc = {name = "Penitent's Vigil", names = ["Penitent's Crook", "Penitent's Habit", "Penitent's Signet"], from = [0, 0, 2],
		two = ["Every Smite brings Penance back 1.5 s sooner.", ["smite", "penance"]],
		three = ["While four or more friends have Atonement, it heals 25% more.", ["radiance", "evangelism"]]},
	holy = {name = "Choir of Dawn", names = ["Choir Candle", "Choir Robe", "Choir Bell"], from = [0, 1, 0],
		two = ["Flash Heal and Prayer of Healing bring both Holy Words back 2 s sooner.", ["hflash", "prayer"]],
		three = ["After a Holy Word, your next Flash Heal or Prayer of Healing is instant.", ["serenity", "sanctify"]]},
	druid = {name = "Thornwood Crown", names = ["Thornwood Branch", "Thornwood Mantle", "Thornwood Seed"], from = [1, 1, 2],
		two = ["Swiftmend also plants 8 s of Rejuvenation on the weakest friend who has none.", ["swiftmend"]],
		three = ["Lifebloom can be on two friends at once.", ["lifebloom"]]},
	paladin = {name = "Oath of the Sun", names = ["Sunlit Mace", "Sunlit Plate", "Sunlit Seal"], from = [2, 1, 2],
		two = ["Hammer Strike brings Holy Shock back 1.5 s sooner.", ["hammer", "shock"]],
		three = ["Word of Glory and Light of Dawn give 1 Holy Power back.", ["glory", "dawn"]]},
	shaman = {name = "Tidecaller's Call", names = ["Tidecaller's Spear", "Tidecaller's Scales", "Tidecaller's Shell"], from = [1, 0, 1],
		two = ["Healing Stream Totem heals the two weakest friends every time.", ["stream"]],
		three = ["Chain Heal gets stronger with every jump, not weaker: 5% each.", ["chain"]]},
	monk = {name = "Way of the Mist", names = ["Mistwood Pole", "Mistwalker's Wrap", "Mistwalker's Beads"], from = [0, 2, 2],
		two = ["Rising Sun Kick gives 8 s of Renewing Mist to the weakest friend who has none.", ["kick"]],
		three = ["Tiger Palm also heals everyone who has your mist.", ["palm"]]},
	evoker = {name = "Scales of the Dream", names = ["Dream Claw", "Dream Scales", "Dream Eye"], from = [1, 2, 1],
		two = ["You breathe in a quarter faster for Dream Breath.", ["breath"]],
		three = ["A full Dream Breath leaves an Echo on the two weakest friends.", ["breath", "echo"]]},
	hourkeeper = {name = "The Clockmaker's Own", names = ["Clockmaker's Hand", "Clockmaker's Coat", "Clockmaker's Spring"], from = [1, 0, 1],
		two = ["Rewind and Shared Hour reach back 5.5 s instead of 4.", ["hrewind", "hour"]],
		three = ["Past Self does everything at full strength instead of 60%.", ["repeat"]]},
	bloodbinder = {name = "The Crimson Oath", names = ["Crimson Needle", "Crimson Shroud", "Crimson Knot"], from = [0, 0, 2],
		two = ["Transfuse gives you 20 of your health back.", ["transfuse"]],
		three = ["The lower your own health, the stronger you heal others: up to 30% more.", ["transfuse", "brain", "sacrifice"]]},
	bard = {name = "The Long Road", names = ["Travelling Lute", "Travelling Cloak", "Travelling Coin"], from = [2, 1, 2],
		two = ["Notes on the beat are 55% stronger instead of 40%.", ["warm", "ward", "sharp"]],
		three = ["A Chorus of three different notes also heals everyone for {70}.", ["chorus"]]},
	threadweaver = {name = "The Silk Court", names = ["Silken Spindle", "Silken Gown", "Silken Loop"], from = [1, 1, 0],
		two = ["Stitch also makes all your threads heal once at once.", ["stitch"]],
		three = ["While Silk or Web holds, your threads heal 50% more.", ["silk", "web"]]},
	alchemist = {name = "The Grand Still", names = ["Copper Ladle", "Stained Apron", "Brewer's Ring"], from = [2, 2, 0],
		two = ["Bottles are ripe after 4 s instead of 6.", ["draught", "steam", "glass"]],
		three = ["Your belt holds five bottles.", ["uncork"]]},
	shepherd = {name = "Friend of the Wild", names = ["Old Shepherd's Crook", "Woolen Cape", "Ring of Bark"], from = [0, 2, 0],
		two = ["Stroke makes all three animals grow 2 s more, wherever they are.", ["stroke"]],
		three = ["A fully grown Hare also heals the weakest other friend, for half as much.", ["hare"]]},
	tarot = {name = "The Seer's Table", names = ["Seer's Pointer", "Seer's Veil", "Seer's Eye"], from = [0, 0, 1],
		two = ["A Shuffle always brings at least one Sun or Three of Cups.", ["shuffle"]],
		three = ["When you play the same card twice in a row, the second one works twice.", ["twice"]]},
	tinker = {name = "Boilermaker's Kit", names = ["Boiler Wrench", "Boiler Apron", "Boiler Gauge"], from = [2, 0, 2],
		two = ["Above 50 heat, Weld and Big Patch also heal the next weakest friend, for 35%.", ["weld", "patch"]],
		three = ["Vent keeps 25 of your heat.", ["vent"]]},
}
