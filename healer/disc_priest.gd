extends RefCounted
## The Discipline Priest: numbers and texts. What each spell does is in sim.gd, `_effect`.
## `on`: friend, foe, both (friend when you point at one, otherwise foe) or self.

const NAME := "Discipline Priest"
const ATONEMENT := 0.5  ## Part of your damage that heals everyone with Atonement.
const SPELLS := [
	{id = "shield", name = "Shield", key = KEY_1, on = "friend", cast = 0.0, mana = 30, cd = 0.0,
		text = "Absorbs 300 damage and gives Atonement for 15 s. The same friend can't be shielded again for 6 s."},
	{id = "flash", name = "Flash Heal", key = KEY_2, on = "friend", cast = 1.4, mana = 38, cd = 0.0,
		text = "Heals 340 and gives Atonement for 15 s. Quick but expensive."},
	{id = "penance", name = "Penance", key = KEY_3, on = "both", cast = 1.6, mana = 16, cd = 9.0, channel = 3, mobile = true,
		text = "Three bolts of 120 damage, or 200 healing each when you point at a friend. You can walk during it."},
	{id = "smite", name = "Smite", key = KEY_4, on = "foe", cast = 1.3, mana = 5, cd = 0.0,
		text = "95 damage. Half of all your damage heals every friend with Atonement."},
	{id = "radiance", name = "Radiance", key = KEY_5, on = "friend", cast = 1.6, mana = 60, cd = 16.0, charges = 2,
		text = "Heals the whole party for 120 and gives everyone Atonement for 9 s. Two charges."},
	{id = "purify", name = "Purify", key = KEY_Q, on = "friend", cast = 0.0, mana = 12, cd = 7.0,
		text = "Removes a magic effect, shown in purple on the party frame."},
	{id = "pain", name = "Searing Word", key = KEY_E, on = "foe", cast = 0.0, mana = 14, cd = 0.0,
		text = "260 damage over 16 s. Heals through Atonement the whole time. Can be cast while walking."},
	{id = "suppress", name = "Pain Suppression", key = KEY_R, on = "friend", cast = 0.0, mana = 0, cd = 45.0, off_gcd = true,
		text = "The friend takes half damage for 8 s. Save it for a heavy hit."},
	{id = "evangelism", name = "Evangelism", key = KEY_F, on = "self", cast = 0.0, mana = 0, cd = 50.0,
		text = "All active Atonements last 7 s longer, and your damage heals 50% more for 7 s."},
	{id = "fiend", name = "Shadowfiend", key = KEY_T, on = "foe", cast = 0.0, mana = 0, cd = 75.0,
		text = "A shadow attacks for 12 s. Every bite gives back mana."},
]
