# Reusable mechanics

Building blocks that any game can use. Rule: nothing is deleted when a game stops using it. An automatic test fails when a mechanic in `crates/mechanics` is missing from this list.

## Simulation (`crates/mechanics`)

| Part | What it does | Could also be used for | Used now |
|---|---|---|---|
| `solid` | Weight balance and push of a material, worked out from an object's outline | shells, debris, dropped cargo | yes |
| `flight` | Flight through air with drag and gravity, and aiming | thrown tools, missiles, falling cargo | yes |
| `cavity` | A hole in soft material that opens and springs shut | wounds, soft armour, mud | yes |
| `tumble_simple` | Quick tumbling from a few measured numbers | crowds of small debris | no, kept |
| `carve` | Cuts true solid shapes with other solid shapes in real time (boolean cut), with smooth cut faces | laser holes, bullet holes, drilling, explosions, docking damage | yes |
| `rubble` | Things built from joined solids: carry weight, get cut or chipped, break off, fall, land, break again | houses, hulls, bulkheads, asteroids | yes |
| `balance` | Works out how weight travels through joined solids, a little per step | bridges, cranes, ship frames | yes |
| `plan` | Reads a building from a list of simple shapes in a text file | rooms, stations, furniture | yes |
| `bend` | Joints and bars that bend, stay bent and snap | vehicles, masts, pipes, crash barriers | yes |
| `hull` | Builds a bendable vehicle with wheels from its outline in a text file | trucks, buses, small ships | yes |
| `space` | Points, directions and rotations in 3D | everything | yes |
| `cells` | Solids made of small cubes, cut 64 at a time | digging, very large or far away objects | no, kept |
| `breakable`, `stress`, `build` | The same house physics, but for cubes | the same | only the list of materials, rest kept |
| `datafile` | Reads content from text files and explains mistakes | parts, rooms, trucks, weapons | yes |
| `fingerprint` | One number that shows two runs are identical | multiplayer checks, replays | yes |
| `math` | Sine, angle and logarithm that are equal on every PC | everything | yes |
| `pierce` | Holes, dents, slivers along the grain of wood, torn metal, cracks in glass and craters that a fast body leaves; which parts still hang together; how much of a path runs through a solid; puts slivers together again. Solids full of holes stay quick: only the rows of pieces near a place are looked at, and the smallest bits crumble away | bullets, meteorites, shrapnel, laser | yes |
| `timber` | Wood that bends between its supports and breaks along the grain into long jagged ends and loose splinters | floors, masts, crates, trees, furniture | yes |
| `blast` | Pressure wave, dents in thin metal and fragment speed of an explosion, from the weight of explosive and shell | mines, engines that blow up, meteorites | yes |
| `flame` | Fire that spreads by heat only, climbs, burns things away, feeds `haze` with smoke and is blown out by quick air | ships, forests, engines, furnaces | yes |
| `craters` | Holes that explosions dig in the ground, sized by the charge and its height, with a raised rim; later ones dig deeper. Each kind of ground has its own numbers, and hard layers only chip until a charge breaks through them | artillery, mines, meteor hits | yes |
| `flakes` | Small bits that break off as flat flakes: one lump splits into many without gaining or losing weight, and each flake's whole flight, with bounces and spin, is worked out once. After that it costs nothing until something moves it | wrecked ships, walls, ice, bark, coins | yes |
| `haze` | Smoke, dust, steam and heat that hang in the air, rise, drift with the wind, pass through real openings and are pushed away by blasts. Each kind can be switched off. Works in small slices, or as a copy next to everything else | fires, engine rooms, sand storms, gas | yes |
| `cloth` | Cloth that hangs, swings, is pulled by moving air, gets holes, tears and burns; rests when nothing happens | curtains, clothes, flags, sails, truck covers | yes |
| `flood` | Thin liquid that runs downhill, fills hollows, joins and leaves a film | rain, leaking trucks, flooded decks, lava | yes |
| `skin` | The outside of a solid that has been cut, without gaps or hidden seams, and rounded off where nothing was cut | everything that is drawn | yes |
| `loose` | Loose solid objects that fall, turn, hit things, slide, pile up and come to rest. Joints between them can have muscles that pull towards a pose with limited strength | cargo, furniture, wreckage, thrown items | yes |
| `rigid` (own folder, `crates/rigid`) | The same loose things as `loose`, but moved by the library Rapier: stacks stand, piles pile up. Takes over at any moment and hands back; `loose` keeps every fact, and does it alone when this is off | every game with crates, cargo, wrecks or rubble | yes, AK demo and battle |
| `dent` | How a round body loses its shape: blunt tip, flat and bent side, flared base, from the pressure and energy of every hit. A lopsided body then flies crooked | bullets, meteorites, shells, pipes | yes |
| `tumble` | A round body that flies, slows, turns over and gets stuck in 3D | shells, debris, thrown tools | yes |
| `leak` | A tank that leaks through real holes, by weight and pressure | fuel lines, air out of a hull breach, water | yes |
| `muscle` | Arms, legs and a trunk that are moved by muscles with limited strength: they swing, sag under weight, are flung aside by hits, tremble and go limp, without gaps at the joints; a limb too weak to hold itself up rests on the floor | people, animals, robots, cranes | yes |
| `recoil` | A kick that moves a tool, the arms and the body | any weapon, drills, fire hoses | yes |
| `carry` | Something long and heavy held against a moving body: it rests on one spot of the chest, every step shakes it, and it comes round later than the eyes. Strong, trained arms take much of that away | rifles, poles, hoses, tools, stretchers | yes |
| `handling` | Hands that work on something they hold: a row of pushes at their own moments (a bolt, a magazine). How far the thing swings follows from its weight | rifles, pumps, winches, levers | yes |
| `roads` | Finds the way for people around walls, and prefers ways where nobody can see them | crews, crowds, animals, robots | yes |
| `tactics` | Makes a plan from actions with needs and results (the idea behind F.E.A.R.), and works out how to throw something so that it lands on a spot | enemies, crews, helpers | yes |
| `vitals` | A body with organs, bones, nerves and blood: bleeding, pain, shock, breath, fainting, seizures, weakness after losing blood, first aid, blast injury, blows that break bones, hearing, sight and a voice that fits the wounds. The body itself is a text file | crews, soldiers, animals, accidents | yes |
| `ails` | How wounds show from outside: doubled over, short of breath, pale, reeling, confused, with pulse and breathing by the classes of blood loss that hospitals teach | crews, patients, animals, medics' instruments | yes |
| `resolve` | How much somebody can bear: pain, fear and sights add up until they freeze, run or give up, and some come round | soldiers, crews in danger, passengers, animals | yes |
| `makeup` | What a body is made of: strength, staying power and weight differ per person, and strong ones are mostly heavier | crews, soldiers, athletes, animals | yes |
| `stature` | One description of the average body fits everybody: tall or short, thin or stout, narrow or broad shoulders, with bones, organs and blood to match; spread as measured on soldiers | crews, soldiers, crowds, animals | yes |
| `steps` | Feet that stay planted and only step when the body would fall or moves on; weak legs limp. At a run both feet leave the ground, and feet are parts of their own that roll from heel to toe | people, animals, walking machines | yes |
| `climb` | Getting over something by force: a jump, arms that pull, a foot on the edge. It fails when the forces do not lift the weight | every game with people | yes |
| `effort` | Getting tired: muscles keep up some power for ever, the rest comes out of a store that empties in a minute and fills with rest and breath | crews, sports, animals, batteries | yes |
| `walker` | A person on foot, moved by forces: grip, weight, slopes, steps, pushes from others, and losing balance | every game with people | yes |
| `chance` | Chance that repeats: same seed, same numbers | everything | yes |
| `shell` | Thin plates that bend, stay bent, crumple and split along seams, thousands at once. Each material has its own stiffness; brittle ones shatter into splinters | ship hulls, containers, cans, aircraft, car bodies | yes |
| `control` | Computers with racks and a battery, orders that wait their turn, doors and valves that need time and power to move | ship computers, bases, factories, smart houses | yes |
| `evacuate` | The quickest way out of every room round fire and vacuum, and pods that leave when full or in danger | escape pods, lifeboats, burning buildings, mines | yes |
| `minds` | Character, nerves and fright of people in danger: they think, freeze, follow others or run anywhere | crews, passengers, crowds, city people | yes |
| `hindsight` | Keeps a copy of a game at every decision and plays it again with other choices, to show what would really have happened | reports after a mission, training, hints, computer players | yes |
| `helm` | Looks ahead: where something heavy and slow ends up with an order to engine and rudder, and whether it then misses what is coming | ships in space and at sea, submarines, lorries, warnings for drivers | yes |
| `captain` | Somebody in command who notices late, misjudges, has few ideas when afraid and sticks to a choice; so mistakes come by themselves | captains, drivers, pilots, commanders, computer players that are not perfect | yes |
| `camera` | Cameras that tell facts instead of giving a picture: seen well, blinded by smoke, broken or without a cable | ships, banks, stealth games, bases, alarms | yes |
| `sensors` | Sensors that break by heat, blasts and holes: they go silent, stick at an old value or drift off | instruments of ships, cars, power stations, alarms | yes |
| `ducts` | Ventilation that joins many rooms: air, smoke and heat go through it, and one hole can empty them all | ships, mines, tower blocks, submarines | yes |
| `plug` | Plates, hardening foam and balloons in a hole; size, pressure, heat and care decide whether they hold | ships, submarines, pipes, dykes, tyres | yes |
| `duty` | Teams that look after things by themselves: news of trouble reaches them sooner or later, they go where hands are missing, and an order from above only spares them the wait | crews, fire brigades, town workers, maintenance, guards | yes |
| `trained` | Jobs, training, experience and courage: who dares what, how fast and how well | crews, rescue teams, soldiers, workers | yes |
| `trial` | A task to solve: goals that must all stay true for a while, a time limit, and mistakes that end it | lessons, missions, driving tests, checks of machines | yes |
| `steady` | Measures the spin of a body and picks the steering jets that brake it | space ships, satellites, drones | yes |
| `strike` | Shells, rail shots, splinters and rocks that hit thin metal: they go through or stay, leave holes, explode behind a wall, and rocks break up | battles, meteorites, accidents, blasting | yes |
| `stowed` | Solid objects that do not bend: stand on a floor, break loose from a knock, are dragged along and out by escaping air, bump into walls, and burst if they are sealed and the air around them is gone | cargo, furniture, machines, supply crates | yes |
| `touch` | Two thin-walled things that press into each other, with friction | docking, trucks, wrecks | yes |
| `deckplan` | Builds decks, walls, rooms and doors from a drawing made of letters in a text file | stations, bunkers, flats | yes |
| `compartments` | Air, oxygen, smoke, fuel, water, fire and explosions per room; vacuum outside | submarines, tunnels, houses, engines | yes |
| `laws` | The three laws of Asimov, read to the letter: a machine harms nobody, obeys, and protects itself, and judges one deed at a time by what it believes | robots, ship computers, butlers, guards, puzzles about rules | yes |
| `wounds` | Wounds in short for many people: bleeding, burns and lungs, a hand on the wound, dressings, being carried, beds, and who pulls through in the hour afterwards | crews, disasters, battles, rescue and hospital games | yes |
| `crew` | People who need air, run through open doors to safety, faint, and are hurt by heat, blasts and crushing | every game with people in rooms | yes |
| `network` | Cables and pipes; what lies behind a cut goes without | power grid, plumbing, truck brakes | yes |
| `gang` | Shares many small jobs among processor cores, or does one longer job beside everything else, with the same result on every PC | anything with many of something | yes |
| `governor` | Slows game time by itself, so that the picture stays smooth on a slow PC | every demo and game | yes |
| `lattice` | A thing made of real parts that bends as a whole and can be cut; every part that nothing holds becomes an object of its own, and cut edges are bent and torn | trucks, ship hulls, trees, furniture | yes |
| `blade` | An unbreakable edge, from razor to dull bar: it dents first, breaks through under pressure, rubs, and cuts as far as the material lets it. Also free strokes from the player's eye | swords, axes, propellers, cables, laser cutters | yes |
| `bump` | Pieces of a `lattice` lie on the ground and bump into each other's real parts, also inside something hollow | wrecks, cargo, debris | yes |
| `grains` | Thousands of small hard bits that fly, bounce, slide and stop | broken glass, gravel, shells, sand | yes |
| `spill` | Liquid outside its tank: drops that fly and run together into puddles | rain, fuel, coolant, blood | yes |
| `axle` | Wheels on springs that roll by grip and stay upright, and tear or are cut off | trucks, landing gear, doors on hinges, propellers | yes |

`crates/server/src/session.rs` holds automatic slow motion and "fewer steps when the PC is slow".

## Screen (`client`)

| Part | What it does | Used now |
|---|---|---|
| `link.gd` | Starts the simulation and talks to it | yes |
| `menu.gd` | Start menu with one button per scene | yes |
| `crash_house.gd` | Draws any structure made of solids, and its loose pieces | yes |
| `crash_car.gd` | Draws any bendable vehicle | yes |
| `solid.gdshader` | Brick, wood, concrete and tile looks without image files, and a see-through opening | yes |
| `state.gd` | Remembers what was last reported | yes |
| `street/diary.gd` | Writes down how smoothly a game runs on a PC and why pictures came late | yes |
| `street/smoke.gd` | Draws the air of `haze` as real clouds in the scene | yes |
| `street/cloth.gd` | Draws the cloth of `cloth`, with holes and smooth motion | yes |
| `street/fire.gd` | Draws the flames of `flame` as one thing, with light and flicker | yes |
| `street/flood.gd` | Draws the liquid of `flood` from one small picture | yes |
| `range_view.gd` | Flat 2D view | yes, "2D" button |
| `range_3d.gd` | 3D view with a camera you can turn | yes, "3D" button |
| `models.gd` | Low-poly shapes from simple pieces | yes |
| `tube.gdshader` | Draws a changing cavity cheaply | yes |

## Street scene (`crates/street`, `client/street`)

`crates/street` puts the parts above together: a person, a car, a house. The car and the house are text files in `content/`. Damage, tanks and heat work for anything described in such a file.

| Part | What it does | Used now |
|---|---|---|
| `solids.gd` | Draws any world of solids quickly, and swaps in damaged shapes | yes |
| `hold.rs` | What holds what: mortar, glue and bolts, the way down to the ground, and balance | yes |
| `fall.rs` | After a hit: solids split, joints give way, and what is not held falls | yes |
| `crumbs.rs` | Turns light broken bits into flakes, and takes real corners off heavy brittle things that land hard | yes |
| `folk.rs` | People made of real solids: they walk, aim, crouch and lie, get wounds from what really goes through them, lose limbs, fall over, get up again by force, and pile up | yes |
| `eye.rs` | The camera behind somebody: closer under a roof, over the other shoulder when there is no room, never in or behind a wall | yes |
| `feet.rs` | Forces on people on foot: weight of gear, slippery ground, pushing chairs and boxes aside, running somebody over, finding an edge to climb | yes |
| `brain.rs` | What people see, remember and decide: cover, flanking, moving up while others shoot, grenades, first aid, calls. Training and temper are set in `content/folk.txt` | yes |
| `kit.rs` | Magazines, hot barrels, jams, broken weapons, sidearms, weapons on the ground, hands that fail, and cramped hands that keep firing | yes |
| `toss.rs` | Picking up a live grenade and throwing it away again, or kicking it, or trying to; aiming a throw through an opening, cooking and putting away. Hand and foot have to get there by their muscles | yes |
| `sense.rs` | Danger just ahead, the slow time it asks for, dodging, and cover that works by standing near it, without a mode | yes |
| `crowd.gd`, `person.gdshader`, `splat.gdshader` | Draws twenty wounded people cheaply: one drawing per person, placed by the graphics card. Blood on clothes, stains, sprays, calls | yes |
| `senses.gd`, `overlay.gdshader`, `blur.gdshader` | Marks danger; blood in the eyes, a lost eye, fainting, seeing double | yes |
| `ground.gd`, `ground.gdshader`, `scar.gdshader`, `pit.gdshader` | Ground with real holes where craters are, chipped scars in concrete, and pits where bullets and fragments hit | yes |
| `flakes.gd` | Draws hundreds of flakes in a few drawings and follows their flights by the clock, also in slow motion | yes |
| `person.gd` | Low-poly person with moving arms and legs | yes |
| `effects.gd` | Dust, splinters, steam, smoke, streams, puddles | yes |
| `lines.gd` | Debug lines of bullet paths | yes |
| `sounds.gd` | Sounds made from noise, without sound files; voices from files that `tools/voices.py` makes from free recordings and an imitated throat, and ears that ring or go deaf | yes |

## Space ships (`crates/ships`, `client/ships`)

`crates/ships` puts the parts together: two ships with rooms, tanks, cables and pipes, and a drink can. Ships, rooms and metals are in `content/ships.txt`; the ship is drawn there with letters.

| Part | What it does | Used now |
|---|---|---|
| `vessel.gd`, `thin_metal.gdshader` | Draws thousands of bending plates on the graphics card, with room light, fire and an air view | yes |
| `dust.gd`, `dust.gdshader` | Thousands of specks in a vacuum: air, drops, sparks, burning gas | yes |
| `things.gd`, `things.gdshader`, `debris.gdshader` | Thousands of solid objects, torn plates and splinters, placed by the graphics card | yes |
| `room_map.gd` | Map of all rooms with their state | yes |
| `rescue.gd` | The same map with people, shut doors and orders by clicking, for the game "Save the ship" (rules in `crates/ships/src/rescue.rs`) | yes |

## Sword scene (`crates/sword`, `client/sword`)

`crates/sword` puts `lattice`, `blade`, `bump` and `axle` together with `spill`, `leak` and the car from `content/slicing_car.txt`. The blade and how the car bends are in `content/slicing.txt`. Real, sourced properties of every material are in `content/handbook.txt`.

| Part | What it does | Used now |
|---|---|---|
| `sliced.gd`, `bend.gdshaderinc` | Draws anything built with `lattice`; the graphics card does the bending | yes |
| `liquid.gd` | Draws drops and puddles | yes |
| `sword.gd` | Draws the blade exactly where the simulation cuts | yes |
| `glass.gdshader` | Glass with reflections and a pattern of cracks | yes |

Rules that still live inside the sword scene. Move them to `crates/mechanics` as soon as a second scene needs them:

- **Glass by type**: a tempered window falls into crumbs, a windscreen with foil cracks and holds. It breaks by real strength and stiffness.
- **Coming to rest**: pieces that stay in place cost no computing time, and wake up when something hits them.
- **Material handbook**: `content/handbook.txt`, real properties with their sources. Any scene can read the file.
