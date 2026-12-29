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
