# Technical plan

## Overview

```
Rust server, no graphics
  rules <-> world state <-> network
                 |
   state and events down, commands up
                 |
     Godot client        Unreal client
     now                 later, optional
```

- **Alone:** the game starts the Rust server invisibly on the player's own PC.
- **With friends:** everyone connects to one shared Rust server.

| Part | Technology |
|---|---|
| Simulation and server | Rust |
| First client | Godot, GDScript, Compatibility renderer |
| High-end client | Unreal, C++, only if the game is already fun |

## Messages

- Messages describe meaning, not graphics: `pipe 88 burst, room 4, pressure 40%`.
- On joining, a client gets the layout it can see. After that it gets only changes.
- Fine detail, such as every bolt, is sent only when a player opens a panel.
- A client never receives what its character cannot see.
- All messages are defined in one file, `protocol/messages.txt`. Tests compare it with what the simulation sends and with what the screen sends.
- Objects have an ID and fixed dimensions in the simulation. Each client has its own model for that ID.

## Replacing the renderer

- Godot can be replaced without touching the simulation. Godot only draws, plays sounds and passes on what the player does.
- Proof: `crates/sketch` is a second, very plain screen without Godot and without any library. It shows all six scenes from the messages alone.
- Tests guard this. They fail when the simulation mentions a graphics engine, when Godot starts to do physics or reads the content files, when it sends a command that is not in the list, or when the second screen can no longer show a scene.
- `docs/new-renderer.md` explains how to build a new one.
- Not carried over in a swap: models of weapons and clothing, light, smoke and fire as pictures, sounds, menus, on-screen text, keys and camera. About 11,000 lines today. They have to be made again for a new renderer.
- Anything new that decides something goes into the simulation, never into the screen.

## Update speeds (starting values)

| What | How often |
|---|---|
| Bullet close to or inside a target | 1,000,000 per second, only for those few thousandths of a second |
| Bullet flying far from its target | 1,000 per second |
| Vehicle and ship movement | 60 to 120 per second |
| Falling rubble, cutting | 120 per second |
| Bending of a crashing car | 3,840 per second, only while it moves |
| People, combat | 20 per second |
| Air, bleeding, heat, fire | 1 per second, faster if needed for stability |
| Rust, healing, wear | Every few minutes, or when looked at |
| Breakage, wounds | Only when something happens |

Clients slide objects between the last two known positions, so movement looks smooth.

## Bullets

- Air slows a bullet and gravity pulls it down, so distance changes flight time and impact energy.
- In a soft material, pressure on each piece of the bullet's surface slows it, bends its path and turns it over. Nothing is set per bullet except its outline and mass.
- Spin keeps a bullet straight in air. In gel it is far too weak.
- The energy a bullet loses is always the energy the material receives.
- Bullets, weapons and materials are described in the `content` text files.

## Cutting and breaking

- Objects are true solids, not cells. Any solid shape can be cut out of them in real time, with smooth faces. Car, laser and bullet use the same cut.
- A solid object is a set of simple solids joined face to face. The engine works out the load on each joint and breaks those that are too weak.
- What is no longer held falls, and can break again when it lands.
- Vehicles are a frame of joints and bars that bend, stay bent and snap.
- In the crash scene the car erases what it touches of the house. That is a design choice; a button lets the house slow the car.
- Never script an outcome. Choose only how things start.

## Solids, holes and leaks

- Cars, walls and furniture are made of solids with exact flat faces. Each brick and each car part is one solid with its own material.
- A bullet goes through them in steps of one millionth of a second. Each material pushes on the bullet's shape. That alone decides how deep it goes, how it turns and where it stops.
- The bullet's path is cut out of the solid with exact boolean operations. The next bullet can fly through that hole.
- Brittle materials break out in a cone. Its size follows from the force of the bullet and the strength of the material.
- Equal bricks share one shape. A brick only gets its own shape once it is damaged.
- Tanks leak through the real holes, down to the height of the hole. Coolant on hot parts makes steam. An engine without coolant slowly overheats, smokes and stops.
- Slow motion only changes how fast you watch. It never changes the result.
- In the street scene everything is held by mortar, glue or bolts. What loses its hold becomes one loose body with real mass, up to half a house.
- The laser is a cut, not damage points: a thin wedge between where the beam was and where it is now is taken out of every solid in the way.
- Every hit changes a bullet's shape: the tip gets blunt (12 steps, each a real shape with its own weight), the pressed side gets flat and bent, the base flares. How much follows from the pressure against the bullet's strength and the energy it loses. A lopsided bullet is pushed off centre, so it turns and flies crooked. Splinters and grenade fragments keep their shape.
- Splinters and grenade fragments are ordinary bullets. Weak ones (under 14 joules) stop at the first solid, to save work.
- When too much breaks in one picture (over 70% of its time), game time runs slower for a moment. Steps never get bigger.
- No single moment may take long: air is worked out in slices, a blast reaches a few things per millisecond, and slow jobs never share a millisecond.
- A hit costs about the same however many holes there are: only the pieces near it are looked at, and a solid has a limited number of pieces. Above that the smallest bits crumble away. Big things are built from panels or bags, so a hole changes only one of them.
- Smoke and air are worked out on another processor core while everything else goes on. The result is always picked up at the same moment of the scene, so it is the same on every PC.
- The speed check plays a whole battle of 75 seconds, because damage piles up. At most 1 picture in 200 may be late.
- Bits lighter than 250 g are flakes, not loose bodies. Their flight is worked out once and sent once. A bigger piece stays a real body, and loses corners in flakes when it lands hard.
- Bullets in free air cover a whole millisecond in one go. Splinters that can no longer hurt or break anything end in the air.
- In strong slow motion a step is shown in small parts, so time never stands still. Clicking again while a bullet is watched lets time run until the gun fires.
- Every run of a game writes its own folder of logs on the player's PC: errors and warnings, why the simulation broke and the last 200 commands before it, slow steps, and how smoothly it ran. Nothing is sent anywhere.
- Windows place: `%APPDATA%\Godot\app_userdata\Engine tests\logs`, one folder per run, named by date and time.
- Logs clean up after themselves at every start: the last 10 runs stay, nothing older than 14 days, and the error files stop at about 1 MB each.
- The screen asks for one fresh state per picture. When the screen falls behind, it asks later, so the scene slows down instead of the picture.
- Everything that can be drawn is drawn once behind a "Getting ready" cover, so nothing has to be prepared during play. The first picture level is measured there too.
- Air is worked out in boxes of 35 cm, 20 times per second, only where there is something in it. Which sides are open comes from the real solids, so a new hole lets smoke through. Liquid on the ground is worked out in squares of 7 cm, only while it moves.
- Furniture and loose items are ordinary solids from the content file. Stacks stand still with the new physics below; with our older one a stack of light things can slide a few centimetres when it is touched.
- Loose things in the street scene and the battle are moved by the library Rapier (decided by Chuxel on 2027-01-01, version 0.36.1, 125 steps per second, repeatable on every PC). Key O changes to our own older physics and back at any moment. Cutting, bullets, blasts, bending and the facts about every loose thing stay ours: `crates/rigid` only tells the library what there is and takes back where it went.
- To keep that quick, something broken into many pieces counts as a few simple shapes when it bumps into things. Its holes and its weight stay exact for everything else.
- Metal sheet thinner than the bullet only tears and folds, so it takes far less energy than thick metal. Spent bullets belong to what stopped them.
- Bricks inside a whole wall are drawn with two sides only, until something next to them changes.
- Cloth is a net of points held by threads, worked out 50 times per second and only while it moves. Bullets, blasts, the laser, fire and moving air all act on it.
- Fire spreads by heat only. What can burn is divided into parts of about 40 cm. A burning part warms its surroundings through open air, most of all above it, and uses up the oxygen there: in a closed room the fire smoulders and smokes, and it flares up when a wall or window opens. Burned parts are cut out of the solid, and what they held falls. Solid things burn 6 times quicker than in reality (`haste` in street_house.txt), so that a fire is worth watching.
- Wood bends between its supports, 500 steps per second, and only while it moves. Stretched too far it breaks along the grain into jagged ends and splinters; ends that still have their nails keep hanging. Stiffness and tearing point are in `materials.txt`.
- A pressure wave travels outwards from an explosion and reaches near things first. It pushes smoke, dust and heat away through real openings, and air quicker than 6 metres per second blows flames out.
- Fire (key T) and smoke and dust (key Y) can be switched off. The simulation then skips that work altogether.
- The picture has 6 levels of detail. It picks one by itself, from the frame rate, and never changes the simulation.
- Not included in the street scene yet: tyres that go flat, putting a fire out.

## Thin metal and rooms (space ships)

- A ship is a few thousand steel plates between joints. Plates bend, stay bent, crumple, split along seams and tear off. Where a ship breaks is never written down anywhere.
- Steel in the simulation is about eleven times springier than real steel, so that steps can be longer. The force and energy needed to wreck a plate stay real.
- Each room is one mixture of gas and liquid. Air, fuel and water stream through doors, cracks and holes. Fire needs fuel and oxygen, and dies in a vacuum. Explosions follow from the heat.
- Cables and pipes run through the metal and break with it.
- Ships are drawn with letters in `content/ships.txt`.
- Shots are lines, not solid bodies: a shot goes through a plate when its movement can pay for the hole (Recht and Ipson), and the punched-out metal flies on as splinters. Rocks are balls that push metal aside and break up. Real meteors are 30 to 100 times faster than ours; then rock and metal turn to gas, which we do not work out.
- Pressure pushes a closed room equally to all sides, so only gas that streams out can move a ship.
- A room obeys only if a cable ties it to a working computer and it has electricity, from the reactor or a battery. Each computer has its own cables along other walls.
- An order takes the computer 0.02 s (backup 0.06 s). Doors take 0.8 s and stop where they are without electricity.
- People choose the quickest way out, worked out from the pods backwards through all rooms: on foot, or first to a spacesuit and then through any hole.

- Armour covers only rooms whose loss costs the whole ship: fuel tanks, reactor and computers. 100 mm outside, 40 mm around them inside, 18 percent of the ship's weight. It stops cannon shells and splinters. Big shells and rail shots go through, as in reality.
- Everyone in the crew has a character and nerves. Fright adds up from fire, bad air, bangs and deaths; calm people nearby bring it down. Too much of it and people freeze, follow others or do something stupid.
- Radio calls are never written beforehand. Ten times per second the simulation looks for people who want something that puts others at risk.
- The computer sees rooms only through sensors. Heat, blasts and holes break them. A broken one goes silent, sticks at an old value or drifts off. The built-in AI reads the same sensors as the player.
- Rooms that everybody uses have a camera, rooms where people sleep or are ill do not (flag `camera` in ships.txt). A camera is text, not a picture: how many people stand, have fainted or died, what they do, fire and holes. It needs cable and power, smoke blinds it, heat and blasts break it. What a camera sees well counts as true; sensors, camera and radio are also sent apart, with a mark where they contradict each other.
- Air ducts join all rooms, so one hole can empty them all. The water main feeds the sprinklers; water takes heat out of a fire and carries current. Radiators cool the reactor. Steering jets brake a spin, and one whose cable is cut fires until its tank is empty.
- Solar wings (brittle), radiators (metal) and covers (cloth) are plates of the same kind as the hull with other numbers in the content file. No separate rules for soft and fragile things.
- "Save the ship" has two pictures. "Outside" is the real, bent metal. Inside is a straight plan: every room as it was built, level, always lying the same way on the screen, with a nearly flat camera. The simulation sends the corners of the metal; the screen sees from them which rooms no longer hang together and draws those parts a little aside. People, machines and pods are drawn in their own room of the plan. "Decks apart" only changes the picture, never the simulation. A self-test fails when a room of the plan is not straight.
- The captain lives in the simulation (`captain`, `helm`, `vessel/bridge.rs`). What comes is moved as a point until 0.4 seconds before it arrives, so a second attack that is 14 km away costs nothing. Until the first hit the ship moves as one solid body, driven by the same engine and jets; after it, the forces act on the metal. The captain decides at most twice a second from estimates that are wrong by a share of the distance. The server sends the true outlook (`danger`), because the computer knows more than the captain.
- What rooms, machines, systems and attacks are for stands in content/ships_words.txt and is sent by the simulation program (`words`), as are the tips (`tips`): for every problem the order that helps, the reason, how many people it helps and how many it leaves behind, or why no order helps. Another screen program gets the same words.
- The training stands in content/training.txt: per lesson how it starts, what counts as solved, one way to solve it, and the texts. crates/ships/src/drill.rs sets it up and checks the goals; it never decides how it goes. Messages: `lesson`, `drill` down; `train`, `look` up. As long as nothing strains the metal of a ship in a lesson, the metal is not worked out (`World::asleep`); the first overload or shot wakes it.
- Leaking fuel mostly forms a puddle; only strong pressure sprays it into mist. Thin mist feeds flames, thick mist explodes. A puddle burns only as wide as the fuel can wet the floor. Hot gas loses heat to the steel walls, faster the hotter it is.
- A fire starts on 2 percent of the spilled fuel and grows. In the first seconds one or two people can put it out.
- Crew: job, training per kind of work, experience and courage decide who dares what. Whether foam, a balloon or a plate holds follows from the size of the hole, the pressure, the heat and the care.
- A whole ship must be still: no spin and nobody falls over (test).
- Libraries, looked at on 2026-12-30: Rapier is ready-made and repeatable for hard objects, and is in use since 2027-01-01 for loose things in the street scene and the battle. For metal that tears we keep our own code: the ready-made soft-body libraries found are very young.
- The report is not a guess. The whole ship is copied at every decision. After the game each decision is played again with other orders, everything else unchanged. "Best" means the best of what was tried, up to 3 other choices per decision.

## People in a battle

- A person is eleven loose bodies made of the same solids as everything else: flesh, bone and armour. A bullet cuts them the way it cuts a wall. What the hole went through decides which organs, nerves, bones and vessels are hurt.
- There are no animation clips. The simulation decides where somebody wants a foot, a hand or the barrel; muscles with limited strength bring it there, and as soon as somebody faints, loses a leg or is thrown over, the same solids fall by physics.
- Getting up is a push of arms and legs against the weight. Who is too weak tries, and stays down.
- Feet, arms and blows are forces on a body with the real weight of its gear. Walking, climbing and being knocked over follow from those forces. Feet stay planted and step when the body would otherwise fall. Balance itself is not worked out from muscles: that costs too much and would make the controls vague.
- Pain, fear, lost limbs and friends who die add up against the nerves of each person. Over the limit they freeze, run or give up, and some come round. The limit was set so that one rifle hit stops about 6 in 10 soldiers at once, as in one list of real shootings.
- Hits in the brain, close blasts and fainting can set off seizures: muscles pull hard and in jerks, and a finger on the trigger pulls too.
- Bodies are made to measure (mechanic `stature`). `content/body.txt` holds one average person with real proportions; height, weight, shoulders and head of everybody else follow from their weight and luck, and flesh, bones, organs and armour are cut to fit. Strength of the legs grows with the legs. The player is always average. `alike = 1` in a team makes everybody average, for exact tests.
- The simulation works with few flat-sided blocks. Only the picture is round: `skin` bends the surface between the corners and keeps cuts and edges sharp.
- Work of the hands on a weapon (mechanic `handling`) is a row of pushes at their own moments. How far the barrel and the scope swing follows from weight and grip, as with the kick. A bolt is only worked when the trigger is let go.
- A scope has no second picture, because that would cost the graphics card twice: the camera goes behind the scope, and a dark ring moves with the barrel.
- A bullet tears flesh away when it leaves more energy per centimetre than flesh can take; an opened bullet does so much sooner than a smooth one. It is one rule for all bullets, so a pistol, a rifle and a .50 differ by themselves. The strength of flesh (4.5 joules per cubic centimetre) is an estimate.
- Nobody in a battle is the same. Training (content) gives averages, a temper (content) changes them, and luck fixed at the start gives every person their own strength, stamina, weight, aim and nerve. The player is always exactly what was chosen.
- What a wound does follows from what is torn, in two steps: `vitals` knows organs, blood and pain, `ails` turns that into what shows (bent, breathless, reeling, pale, confused, pulse). Movement, voices, aim and decisions only read those numbers, so there is no script per wound. Each person has one number for training (content) that decides how much the body does by itself: drop, hold, scream, or cover, report, bind.
- Cover has no mode. Firing without aiming holds only the weapon out: where the edge is comes from the real shape of the wall, so a wall shot to pieces hides less. Aiming at an edge leans the body over and steps out only as far as the barrel needs.
- People are not perfect, and the numbers for it follow from training, tiredness, pain and fear: reflex ducking, tripping over what lies there, fumbled magazines, slow answers to somebody close, turning too far, panic fire into their own side. The player is never tripped or startled, because losing control without a reason is no fun.
- Bodies lean against every change of speed, worked out from the real acceleration.
- "Heal at once" is a tool for trying things out. It builds a new body in the place of the old one.
- Blood on the ground is part of the simulation: every square of the map knows its millilitres. Pools, smears and footprints come from that, and the screen only draws them.
- The grenade in the hand is a real object moved by the arm. The simulation works out how to reach what the player looks at, but the screen shows neither the way nor the landing point, and no fuse times: only a rough feeling for a grenade in one's own hand. It goes back into the pocket at any moment before it leaves the hand, unless it burns. While a grenade is handled, time is never more than 4 times slower, because in the slow motion for bullets a hand seems frozen. The real throw then misses by nerves, pain, tiredness, running and hurry.
- A kick is the real foot hitting a real object. Where the boot meets it decides where it goes.
- Weight, tiredness and lost blood slow every action by the same factor, so no action needs its own rule.
- Nobody is told in advance that a climb will fail. The enemies also learn it by trying, and then look for another way.
- Enemies think one at a time, every fifth of a second, with a plan of actions. They only know what somebody on their side saw or heard.
- Arms, legs and trunk are moved by muscles with limited strength. Where a limb should be is a rule; whether it gets there is physics: weight, hits, pain and broken bones decide. Somebody who falls is a set of solid parts with joints, and uses the same muscles to curl up and to get up again.
- Blasts tear a limb off above a pressure that depends on how much flesh and bone is left there; half of that breaks the bone. The limits are estimates.
- Cover has no mode. Being close to something solid lowers the head; aiming leans out over the nearest free side. Nothing holds the player.
- Weapons and lying people stay out of walls: the weapon is pulled in, then tilted up, and then it cannot fire.
- What the ground is made of is content (`[ground ...]` in the house and city files). Soil gets craters, asphalt a flat dish, concrete a chipped scar.
- Groans, screams and breaths are 48 sound files made by `tools/voices.py`, partly from Freedoom recordings (BSD licence, its text must go with the game).
- Words are spoken by the open speech program Piper, once, when the game is made: `tools/lines.txt` holds every line in English and Russian, `tools/speak.py` makes one sound file per voice. A speech recogniser picks the clearest of several takes. The players' PCs only play the files. Where the voices come from stands in `client/street/voices/SPOKEN.txt`.
- A held weapon is a weight on a moving body (`carry`): it rests at a spot of the chest, so it goes where the body goes, and kicks go into the chest.
- Far cloth is worked out less often (every second or fourth step) until something hits it.
- Sounds have three groups with room of their own: what the player hears in the head, what comes from a place, and voices. So twenty rifles never cut off a voice. When a group is full, the quietest sound makes room, and what nobody would hear is not played. Running sounds follow the slow motion smoothly.
- Debris hurts by the energy it brings along itself. Heavy things that lie still, lean on somebody or are walked into do no harm. A helmet or plate takes 45 joules of a blow. Small bits need a certain speed to get through skin, and only nick a large vessel.
- A leg that is hit lets go at once, and the other one helps only when the weight has moved over to it.
- Danger slows time on the screen only. The simulation keeps its steps, so the same battle always ends the same way.
- The screen gets one packed line per picture for all people, and the graphics card puts the parts in place.
- Path finding, planning and the muscles of bodies are our own code, because wounds and cuts have to work with our solids. A body that has fallen is moved by Rapier like everything loose.

## Sound past real walls (experiment)
- Steam Audio (Valve, Apache 2.0) inside the Godot addon Nexus Resonance (MIT), version 1.2.0. `tools/get_audio.sh` downloads exactly this version and checks it; it is not kept in Git because it is large (about 55 MB for Windows). Without it the game works, with the simple sound.
- Only the screen uses it. The simulation does not know about it, and soldiers still hear by the simulation's own rule.
- `client/street/acoustics.gd` hands the library the real shapes, holes included. Whole walls are joined into big sheets and 64 cubes into one shape, because the library looks through every shape for every ray. That cut its work in the battle from more than one processor core to about a third of one.
- Only what changed is done again, at most 12 times a second and next to the picture.
- Sound does not bend round corners here. The library can do that only with data worked out beforehand, which a wall that can be shot away makes wrong. Instead, at most two faces of a wall count, so a house never swallows everything.
- The library's quicker ray tracer (Embree) crashes when many shapes are added, so the slower one is used.
- Off by default. Whether it stays is decided after playing.

## Reusable mechanics

- General rules live in their own library, `crates/mechanics`, which knows nothing about a particular game.
- Mechanics that are no longer used stay in the library, with their tests. `MECHANICS.md` lists them all.

## Levels of detail

1. **Full detail:** all parts loaded, for example during a rebuild.
2. **Summary:** a few values, a fault list and a usage log, for example while driving.
3. **Asleep:** saved to disk. Elapsed time is worked out on return.

- Parts are the truth. Summaries are always calculated from them.
- Recalculate only what changed.
- When parts are loaded again, the usage log is applied to them.

## When the PC is too slow

Cut in this order:
1. Graphics
2. Background work, which can wait a few seconds
3. The number of people and objects in full detail
4. Game speed, gradually, with an on-screen indicator

Limit how many steps may be caught up per frame, and drop the rest.

Collision slow motion works in two layers:
- **By design:** a collision can be slowed on purpose, the same for every player.
- **Automatic:** when a PC cannot keep up, game time runs slower still and the picture stays smooth. The simulation measures how long a step takes and runs only as many as fit in a frame. The result of the crash never changes.

Bending metal and solid objects are two different calculations that push each other. Hulls, walls and panels bend, tear or shatter. Machines, cargo and furniture stay solid: they only move, turn, bump and burst. A solid object costs far less than a bending one, so only what a player should see bend is made to bend.

Damage has to match a real rule. The energy a ship crash takes is compared with Minorsky's rule from real ship collisions (47.2 MJ per cubic metre of damaged steel, plus 32.7 MJ) and must stay within a factor of two. When a large steel plate tears follows Germanischer Lloyd's rule for ship collisions. Only the springiness is not real: metal springs about ten times further, so that a step can be ten times cheaper.

Things that touch each other only now and then, such as two ships, are worked out at the same time on separate processor cores. The result stays the same on every PC.

Open: in multiplayer the shared server sets the pace, so one slow player's PC must not slow the others.

## Speed test

Speed is a ratchet: it may only get better. `tools/ratchet.py` counts the processor instructions of six fixed scenes of the battle (crowd, running, cover, bullets, grenade, ten seconds of battle). For the ships it counts four: two ships that collide, a hail of cannon shells, a crew with wounded and fires, and what the computer works out for the player. That count is the same every time, unlike a stopwatch. `tools/speed-best.txt` keeps the best result of every scene; a version that costs more than that (3% room, more for the whole battle, which takes another course after every change) is not saved.

A fixed test with 1,000 rooms and 10,000 parts, run after every change to the simulation. Record the results, so a slowdown is noticed at once.

## Security

Before opening a public server, an experienced developer must review it.
- A bullet that only lies on a surface is thrown up by the next bump, and one that lies across its way catches on bumps and loses up to a third of its speed. Without that, slow bullets glided over the ground for a hundred metres.
- The bullet camera gives time by distance: full slow motion in the last 2.5 m before the next thing, faster on a long empty way, and 1.4 real seconds after the first hit it is over.
- Ricochets follow from the shape of the contact: only the part of a bullet that is inside the surface is braked, hard surfaces spring back, and every material has a thin crust and a roughness in the content file. Checked against measured critical angles (rifle on concrete about 11 to 13 degrees).
- A hand grenade has 470 fragments of about 0.45 g. To save work, all that fly towards people are followed and one in five of the rest. Its pressure does four things by distance: tears organs (under 1 m), knocks out (under 1.5 m), breaks eardrums (some 3 m) and makes ears ring (30 m).
- What is in front as cover is looked up in the real shapes 40 times a second, not in the walking map, because the squares of the map miss edges that stand at an angle. The map only makes the first choice when looking for cover further away.

The teams of the ship's crew use the mechanic `duty`: what each team has heard per room, and one field of ways per team that everybody in it follows. That is one search of ways per team, not per person, and it runs four times per second only while there is trouble. Ship side: `crates/ships/src/vessel/teams.rs`.
