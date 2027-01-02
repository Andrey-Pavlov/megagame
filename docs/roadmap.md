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

- [x] Wounded people and medics: wounds, first aid, a sick bay that works, sending medics
- [x] The three laws of Asimov for the computer, and how they clash
- [x] The crew looks after the ship by itself: medics, damage control, engineers; the computer supports them and reaches reactor, pumps and the current of every room
- [ ] Mode "Rogue computer"
- [ ] Mode "Aliens aboard"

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

### Aliens aboard

Aliens attack the ship and come inside. You are the ship's computer, on the side of the crew, and help them defend it. You have no body and no gun, only the ship.

- **Coming in.** They do not appear out of nothing. They cut a hole in the hull or use one that is there, so the first sign is a room that loses air, or a sensor that falls silent.
- **Finding them.** You only know what cameras, motion, open doors and frightened callers tell. Callers exaggerate, and the aliens break cameras.
- **Your tools.** Shut doors to lock them in or to lead them somewhere, let the air out of their room, start a fire or the sprinklers, switch the light off, warn people, and tell guards and medics where to go.
- **The crew.** Guards fight, engineers weld doors shut, others hide, run or panic. Who is wounded needs the medics.
- **The dilemmas.** Crew in the same room as the aliens. A door that saves ten people and locks out two. Air that you let out is gone for the crew too.
- **The aliens.** A few kinds with their own needs: one that breathes and dies without air, one that does not care about air but hates heat, one that breaks cables. They look for weak doors and learn which way is shut.
- **The end.** All aliens are dead or outside, the crew leaves in the pods, or the ship is lost.

What it uses: doors, air, fire, cameras, radio, wounds and medics, all of which exist. New are the aliens with a simple mind, guards who fight, and orders to the crew.

First small version: three aliens of one kind come in through one hole, and four guards are aboard. You have doors, hatches and cameras.

Tests:
- An alien that needs air dies when its room is emptied.
- A shut door holds an alien up for a while, but not for ever.
- Aliens that no camera, sensor or person notices are not shown to the player.
- The same start and the same orders give the same fight.

**Done when:** you trap an alien with a door, and are proud of it.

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
