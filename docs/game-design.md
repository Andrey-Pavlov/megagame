# Game design

Working title: none yet

## The idea

You are one person, robot or AI aboard a huge ship. You can do part of the work, but never all of it. The ship is simulated in great depth, so damage, wounds and repairs follow from believable rules, and big ships can be destroyed in spectacular detail.

Inspiration: EVE Online (scale and destruction) and Space Station 13 (crew life and chaos).

## What must stay true

- **Depth first.** Graphics never limit how deep the simulation goes.
- **Nobody can run a big ship alone.** There are always more problems than hands.
- **Detail where it matters.** Every bolt counts during a rebuild. While flying or driving, only high-level things such as mass and suspension count.
- **It runs on weak PCs.** Only the graphics differ.
- **It is not boring.** Losing should make a good story.

## Damage

People and objects use the same system. Everything is made of parts, and parts have layers of material.

1. A hit has a place, angle, energy and sharpness.
2. Each layer absorbs energy according to its material.
3. Each layer can be cut, crushed, cracked, burned or severed.
4. Damage has consequences: bleeding, a jammed door, lost power.
5. Some damage changes over time: blood loss, fire, rust, healing.

The player must always be able to find out what is wrong, for example with an inspect screen.

## Collisions between ships

Large collisions are simulated in detail and slow down time. This is part of the game: the crew can act during the slowdown, for example by closing bulkheads or cutting fuel lines.

---

# Proposals, not yet decided

Suggested by Claude. Confirm, change or delete each one.

## Playable roles

| Role | Strength | Weakness |
|---|---|---|
| Human | Can do any job | Bleeds, tires, needs air |
| Robot | Survives vacuum and fire | Needs power and spare parts |
| Ship AI | Sees cameras, controls doors and systems | No hands, blind where cables are cut |

## Keeping it fun

- AI crew does routine work. They are competent, but limited.
- Players can switch jobs.
- Empty travel time is sped up.
- Bad repairs come back to hurt you later.
- Repetitive repair work can be left to crew or tools.

## World

- A voyage lasts 1 to 2 hours, and the ship can be lost completely.
- The galaxy persists: wrecks, stations, trade and reputation.
- A lost ship becomes a wreck that others can explore.

## Griefers

- Give them a role: saboteur, pirate, smuggler or rogue AI.
- Sabotage takes time and leaves evidence.
- Sabotage creates problems to solve, not instant death for everyone.
- New crew cannot open the reactor or airlocks alone.
- Dead players return quickly as robot, ship AI or rescue crew.
- Vote-kick, bans, moderation and private crews are still needed.

# Open questions

- What is the title?
- Which role comes first?
- Does time slow for everyone in multiplayer, or only for ships involved in the collision?
- How much do you lose when a ship is destroyed?
