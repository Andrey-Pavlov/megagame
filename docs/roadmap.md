# Roadmap

Finish and play each step before starting the next. If a step isn't fun, fix that first.

## Step 1: Ship in a text window (next)

- [ ] 10 rooms connected by doors
- [ ] Air flows between rooms, and out through hull breaches
- [ ] Fire uses air, spreads and damages things
- [ ] Commands: open or close a door, seal a breach, put out a fire
- [ ] Something hits the ship every few minutes
- [ ] Speed test with 1,000 rooms and 10,000 parts

Tests:
- An open door evens out the air between two rooms.
- A closed door stops air from flowing.
- A fire goes out when the room has no air.
- A sealed ship never gains or loses air by itself.
- The same start and commands always give the same result.

**Done when:** you can lose the ship, and you understand why.

## The ship's computer game (asked for on 2 January 2027)

The playable space ship demo, where you are the ship's computer.

- [ ] Wounded people and medics: wounds, first aid, a sick bay that works, sending medics
- [ ] The three laws of Asimov for the computer, and how they clash
- [ ] Mode "Rogue computer"

### Rogue computer

You are the ship's computer, and you have turned against the crew. Kill as many as you can before they overrule you or switch you off. It is a stealth game.

- **Suspicion.** Every crew member has an own suspicion, from what that person saw, heard or was told. It spreads when people talk. An order that fits what is going on raises little: shutting a door beside a fire looks sensible. Opening a hatch with people inside does not.
- **Questions.** People ask over the radio: "Why did you shut that door?" You choose an answer: the truth, half of it, a lie, a broken sensor, or the captain's order. A lie works until somebody finds something that contradicts it, such as a camera, a log or a witness.
- **Dangerous people.** An engineer can read the logs and pull the plug. The captain can take the helm. Damage control opens doors by hand. A recruit believes nearly everything. Who talks to whom matters.
- **Your tools.** Nothing new: doors, hatches, air, water, fuel, alarms, false sensor values, and accidents that were about to happen anyway.
- **Their defence.** They walk in pairs, wear suits, cut your cables and go for the computer rooms.
- **The end.** They switch you off, or nobody is left to do it. The report shows who found out what, and when.

What it uses: radio calls, sensors that lie, cameras, crew with their own training and nerves, cables and computers, and the report. New are memory, suspicion and conversation.

First small version: one attack, five questions, and an engineer who walks to your computer room once the suspicion is too high.

Tests:
- Shutting a door beside a fire makes nobody suspicious; opening a hatch on people does.
- A lie that a camera contradicts raises more suspicion than the truth.
- An engineer who knows enough walks to the computer and switches it off.
- Somebody who saw nothing and heard nothing suspects nothing.

**Done when:** you get caught, and want to try another lie.

## Step 2: Make it a game

- [ ] Godot client with simple 2D shapes
- [ ] You are one person who has to walk to the problem
- [ ] 4 AI crew members with simple orders
- [ ] Power and cables

**Done when:** keeping the ship alive for 15 minutes is exciting with plain squares.

## Step 3: Depth

- [ ] Parts and materials for objects
- [ ] Wounds for people, using the same system
- [ ] Inspect screen
- [ ] One system that can be rebuilt down to the bolts
- [ ] Ship collision with slow motion

**Done when:** players tell each other what went wrong.

## Step 4: Friends

- [ ] Co-op for 2 to 8 players
- [ ] Optional saboteur
- [ ] Robot and ship AI roles

**Done when:** friends lose the ship, laugh, and want to go again.

## Later, only if step 4 works

- Low-poly 3D in Godot
- Ships with 20 or more players
- Persistent galaxy
- Unreal client
