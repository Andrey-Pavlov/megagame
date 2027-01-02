# Gameplay mechanics

What a player can do, in any of the demos. The rules of nature behind it are in `MECHANICS.md`.
Rules: nothing is deleted when a demo stops using it, and the simulation decides every outcome; the player only gives commands.
An automatic test fails when a command from the player is missing from this list.

"Command" is what the screen sends to the simulation; the exact form is in `protocol/messages.txt`.

## Time

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| Slow motion by choice | Picks how much slower time runs. Clicking again while watching a bullet lets time run until the gun fires | See what really happened; aiming | all demos | `pace`, `slow` |
| Slow motion by itself | Nothing: time slows down when something hits or cuts | Big moments are never missed | gel, car crash, sword, AK | |
| The scene waits for the picture | Nothing: a slow PC gets slow motion, not jerks | Works on every PC | AK | `beat` |
| Time to think | Time slows most right after the hit, and less later on | Pressure without needing fast fingers | Save the ship | `hurry` for less of it |
| Freeze and look around | Pauses, and turns the camera | Study the damage | gel, car crash, sword, ships | `pause` |
| Do it again | Restarts with other settings, or repairs everything | "What if I hit it sideways?" | all demos | `reset`, `clear` |

## Set up a crash and watch

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| Launch a car | Sets speed, skid and spin; curb and house do the rest | Stunts, crash tests, demolition | car crash | `crash` |
| Drive into a blade | Sets speed, angle and position of the car; tilt, height and sharpness of the blade; upright or lying | Traps, saw mills, find the lowest speed that still cuts | sword | `slice_ready`, `slice_go` |
| Ram a ship | Sets speeds, angle and where to hit | Ramming, docking gone wrong | ships | `ships` |
| Choose the attack | Meteor, shells, rail shots, explosive shells or cannon shells, in three sizes | Battles, storms, difficulty levels | ships | `attack` |
| Burst something from inside | Sets how much powder goes into a can | Mines, overheated tanks | ships | `can` |
| Test shot | Sets thickness of the gel and wobble of the bullet, one shot or six distances | Try out weapons and armour | gel | `add_block`, `fire` |

## Cut with your own hand

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| Blade mode | Time nearly stands still; draws strokes across a thing with the mouse, each one a real cut. Pieces can be cut again | Sword fights, rescue tools, salvage | sword | `slice_aim`, `slice_slash` |
| Cutting beam | Holds a laser cutter on something; it cuts through what is in line and sets it on fire | Cut open wrecks, doors and hulls | AK | `gun`, `trigger` |

## On foot, with weapons

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| Walk, run, crouch, jump, look, aim | Moves a person who can't pass through things | Every game with people | AK | `walk`, `look`, `stance`, `jump` |
| Shoot, single or automatic | Holds the trigger; the kick moves arms, body and aim | Control of recoil is a skill | AK | `trigger`, `automatic` |
| Change weapon and bullets | Rifle, submachine gun or laser cutter; steel core or hollow point | The right bullet for wall, tyre or person | AK | `gun`, `load` |
| Throw a grenade | Throws, and has to get away: too close hurts | Risk against reward | AK | `throw` |
| Hurt by your own shot | Stands too close to something hard, and a piece comes back | Teaches distance and angle | AK | |
| Jump to a distance | Goes close to the car, or 100 or 200 m away | Shooting range, quick travel | AK | `teleport` |
| Ride along with a bullet | The camera follows it while time runs 100 times slower (the mouse wheel changes it), and stays a moment to show what it did | Replays, sniping | AK, battle | `follow` |
| See the path of a bullet | Switches lines on | Learn why a shot missed | AK | |
| Fire and smoke on or off | Decides whether things may burn and smoke may hang | Difficulty, slow PCs | AK | `fire`, `fog` |
| New or old physics | Changes at any moment what moves loose things: the library Rapier, which stacks and piles properly, or our own older rules | Comparing, slow PCs | AK, battle | `rapier` |

## In a battle

Works in the city battle, 10 against 10. Everything here also happens to the others.

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| Danger sense | Time slows before a bullet or fragment arrives, and marks show where it comes from. Only for some seconds in a row | A chance to dodge, and still not always | battle | `sense` |
| Dodge | Jumps aside | Quick reactions count | battle | `dodge` |
| Climb | Jumps at a window, barrier or wall and pulls up. Arms, legs, weight of gear and tiredness decide whether it works, and that shows only when you try | New ways in and out, and a bad surprise when wounded | AK, battle | `jump` |
| Get tired | Running and climbing with heavy gear costs strength; rest brings it back, slower after losing blood | Choosing when to run | AK, battle | |
| Run into people and things | Knocks somebody down at a sprint, pushes chairs and boxes aside | Speed is a weapon | AK, battle | |
| Cover without sticking | Walks up to a wall or barrier and is in cover: the head goes down by itself, aiming leans out or over the top, walking away just walks away. It works at every edge, whatever the angle. One key runs to cover where the player looks, up to 14 m and around obstacles | Feels safe and dangerous at once, and never holds you back | battle | `cover` |
| Blind fire | Fires from cover without aiming: only hands and weapon come out, over the top or around the edge. The shots go wide and the recoil is hard to hold. Enemies who are pinned down do it too, the untrained ones most | Keeps heads down without showing your own | battle | |
| Down, knees, up | Lies down, gets up only to the knees, or all the way, with the time a heavy body needs | Small target or quick feet | battle | `prone` |
| Lie down | Crouching and lying take real time | Choosing the moment | battle | `prone` |
| Magazines, heat and jams | Reloads, clears a jam, lets the barrel cool | Counting rounds, tension | battle | `reload` |
| Every weapon to try | Takes any weapon from the rack with one key: rifle, submachine gun, laser, pistol, Barrett .50, sniper rifle; another key changes the bullets. Heavy ones take longer and weigh more, and a weapon that goes back keeps its rounds | Trying what each can do | AK, battle | `gun`, `load` |
| Bolt-action sniper rifle | Every shot needs the hand on the bolt. While the trigger stays pulled the bolt waits, so the shooter can watch the hit; letting go works it | One good shot instead of many | AK, battle | `gun`, `trigger` |
| A scope that lives | The eye goes behind the scope. Breath, steps, the kick, the bolt and a new magazine push the weapon, and the round picture moves with it. Crouching and lying make it calm | Patience and a good place | AK, battle | `stance` |
| Second weapon, and weapons of others | Changes to the pistol, or takes what lies on the ground | Never quite without a chance | battle | `swap`, `take` |
| Soft bullets tear | Hollow points open in the body and tear flesh away, in pieces, and the wound bleeds far more; the hard ones go through and leave a narrow tunnel. A plate stops the soft ones sooner. A .50 takes an arm off | Hard or soft is a real choice | battle | `load` |
| Damaged weapons | A hit can jam or break the weapon in the hands | Surprise, improvising | battle | |
| Fight on while wounded | Arms, legs, eyes, ears, breath and blood each fail in their own way. Broken arms hang, knees give way, a close blast tears limbs off | Every wound tells another story | battle | |
| Every wound its own way | A torn belly bends people and stops them from running, a lung takes breath, stamina and voice, a cut spine takes the legs, an open throat only gurgles, a shaken head makes people reel, a hit thigh gives way for a moment. Some wounds are noticed only after seconds | Seeing what somebody has, and using it | battle | |
| A weapon has weight | The rifle hangs on the shoulder and the arms: steps shake it, it comes round later than the eyes, a kick goes into the chest. At a sprint it lies across the chest and cannot fire | Standing still and resting pays | battle | |
| Loud boots | Running is heard about 15 m away, also through a wall; walking is not | Choosing between quick and quiet | battle | |
| Hear through walls (experiment) | With a button, walls and doors between the ear and a sound make it dull, an open or shot-out window lets it through, and rooms ring. In the house a television plays until somebody shoots it | Hearing where somebody is, and that a wall is gone | AK, battle | |
| Two languages | Soldiers shout in English or Russian what they see, do and feel. They curse when a bullet comes close, and the dying pray, call for their mother or speak of their children. One key changes who speaks which language | Listening tells where enemies are and how they are doing | battle | |
| Trained and untrained | After the same wound one drops the weapon, holds the wound with both hands and screams; the other grits the teeth, reports it, binds it well and goes on. Nerves that give way empty the magazine | Opponents can be broken, not only killed | battle | |
| Nobody is perfect | Soldiers duck before they think, trip over rubble, drop a magazine, turn too far, are startled by somebody close, and in panic hit their own side. Training and fresh legs make it rarer | Mistakes to use, on both sides | battle | |
| Blood tells the way | Arteries spurt with every heartbeat, drops run together to pools, who crawls draws a smear, and boots carry prints away from a pool | Following a wounded enemy, or being followed | battle | |
| Crawl on | With broken legs the arms still pull the body, slowly | Nobody is out of the game at once | battle | |
| First aid | Holds a key to stop bleeding, for oneself or a friend. Not for bones or bleeding inside. A friend who stands in the open walks to cover meanwhile, and the helper goes along with the hands at the wound | Risking yourself for somebody | battle | `aid` |
| Heal at once | Unhurt again with one key, lost limbs and armour too | For trying things out, not for a fair fight | battle | `mend` |
| Throw a live grenade back | Bends down for a grenade that burns at the feet and throws it away with what is left of its fuse. Wounds, load and tiredness cost time, shaking hands let it slip, and it can go off in the hand. Enemies try it too | Brave or stupid, decided in a second | battle | `throw` |
| Aim, cook or put away a grenade | Holds the key and looks where it should go, also through a window or door; nothing shows where it will land. Lets the lever go to cook it, which can't be undone, and only roughly feels how long it burns; or puts it away, even while the arm already swings. Hurry, pain, running and tired arms make throws miss | Patience against risk: nobody knows how long the fuse burns | battle | `grenade` |
| Choose gear | Light: helmet, few magazines. Medium: kevlar vest, a front plate and a kevlar helmet. Heavy: two plates, more magazines and grenades | Every kilogram is felt in every move | battle | `outfit` |
| People who look different | Everybody has their own height, weight, shoulders, head, skin, hair, beard, mask, paint, sleeves, pattern and bags. Tall ones show more behind low cover | Faces to remember | battle | |
| People who differ | Faces opponents and friends with their own strength, stamina, weight, training, gear and temper: bold ones storm forward, careful ones stay back and aim well, loyal ones help the wounded, hotheads empty the magazine, nervous ones break first | Reading who is opposite you pays off | battle | |
| Kick | Kicks what lies in front, a live grenade first. Nobody can aim a hurried kick: where the boot meets it decides where it goes, and it bounces off walls. Needs two legs that work | Faster than picking it up, and less certain | battle | `kick` |
| Everything gets heavier | Weight, tired muscles and lost blood slow reloading, turning, crouching, lying down, getting up, first aid and throwing | Choosing what to carry, and when to rest | battle | |
| Not everybody fights on | Pain, fear, lost limbs and friends who die in front of them break people: some freeze, some run, some give up, some come round again. Training and luck decide how much somebody takes | An enemy is a person, not a number of hits | battle | |
| Seizures and cramps | A hit in the brain, a close blast or fainting can make a body jerk. A cramped hand can hold the trigger: an automatic weapon keeps firing wherever it points, a pistol fires once or a few times | A fallen enemy is still dangerous | battle | |
| No hand, no weapon | Who loses the hand on the grip drops the weapon. With luck the other hand keeps it, badly. Without a working hand nobody shoots | Every wound tells another story | battle | |
| Bodies as cover | Hides behind whoever fell | War is hell | battle | |
| Craters | Explosions dig holes in soil, leave a flat dish in asphalt and only chip concrete | The place remembers the fight | AK, battle | |

## Save the ship

The player is the computer that runs a damaged ship.

| Mechanic | What the player does | Why it is fun, where else it fits | Works in | Command |
|---|---|---|---|---|
| See through the ship | Looks at a straight glass plan of the ship (or, with Outside, at the real bent one), pulls its decks apart with a slider, and picks a system (computers, power, air, water, fuel, cooling) to see its pipes, red where cut | Command games, stations, submarines | ships | `save_ship`, `attack` |
| See every door and hatch | Sees each door and each hatch to space where it is, open or shut; those of the chosen room stand out, and pointing at one says what is behind it | Ships, stations, heists, rescue games | ships | |
| See the damage on the plan | Sees every hole, torn wall, closed hole and bent plate where it really is; pointing at one says where it leads | Ships, stations, rescue and repair games | ships | |
| Watch what flows through the pipes | Chooses air, water, fuel, cooling, power or computer cables: lights run away from the source, and the rest of the ship steps back | Ships, stations, factories, repair games | ships | |
| Turn, zoom and move the view | Turns the ship by dragging, comes closer with the wheel, and moves the view with the arrow keys, the right button, or a button for touchpads. One key brings the ship back to the middle | Every 3D game with a map or a plan | ships | |
| Choose a room, then an order | Clicks a room or a problem; a card shows its state and every order, with what it does. Handles above the ship shut whole bulkheads | Any game with many rooms or machines | ships | `order` |
| Worst problems first | A list of fires, rooms without air and silent sensors; a click jumps there | Anything with too much going on at once | ships | |
| Everything explains itself | Points at rooms, machines, people, signs and pipes to read what they are; the words are content, not code | Every game | ships | |
| What to do, and why | For every problem a card says what is going on, which order helps, why, and what it costs; one key does it. With less help it only says what is wrong, and one key asks for a hint | Learning, easy and hard levels of any game | ships | `order` |
| Sources that contradict each other | Clicks a room and reads what its sensors, its camera and callers on the radio say, apart. They can disagree: sensors break unseen, callers exaggerate, smoke blinds cameras | Doubt and detective work; spy games, bases, submarines | ships | |
| Training | Plays 16 short lessons, each a whole ship with one real problem. The game only checks the result, so every way that works counts. A hint marks the next order | Every game; missions, driving school, flight school | ships | `train`, `look` |
| Wounded and medics | Sees where people bleed or need a bed, and can send the medics there before they hear of it themselves. Others help on the spot, badly. The sick bay has few beds and needs air and power, and the report says who will die of wounds | Care for a crew; hospitals, rescue and war games | ships | `order` |
| Three laws | Plays a computer that may harm nobody, does what people ask, and protects itself. It judges one deed at a time by what its sensors say, so it can refuse the right order and allow a wrong one. The report compares it with a free computer | Dilemmas; robots, butlers, guards, puzzles about rules | ships | `laws` |
| Guided first game | Time stands still while one thing at a time is explained and tried | Every game | ships | `pause` |
| Seal or let out the air | Shuts doors to keep air in, or opens a hatch so that a fire dies, with everyone in that room | Hard choices | ships | `order` |
| Cut off the fuel | Shuts the valve: less fire, but no engine | Hard choices | ships | `order`, `orders` |
| Sprinklers | Puts out a fire with water, which then carries current from cut cables | Hard choices; fire fighting in any building | ships | `order` |
| The crew looks after itself | Medics go to the wounded, damage control to holes and small fires, engineers to cut cables and pipes, all without an order, once they have heard of it: soon by radio, late where the lines are dead. The player can send them at once, or tell them which place comes first | A living crew that the player supports and does not have to run; ships, towns, camps, factories | ships | `order` |
| Pumps | Throws water and spilled fuel out of a room | Takes a danger away before it starts | ships | `order` |
| Current per room | Takes the current from a room with a live cable, and everything in there stops | Safety against a room that works | ships | `order` |
| Reactor | Stops it, or starts it again when it is cool and cooled | A race against empty batteries | ships | `order` |
| Ventilation | Stops the fans, so that one hole does not empty every room and smoke stays where it is | A system that helps until the ship is damaged | ships | `order` |
| Losing control | Rooms stop obeying when their cable or power is gone | Damage changes what you can do | ships | |
| A captain who can be wrong | Watches the captain steer. Captains differ in experience and nerves, see danger late and misjudge it; the next officer takes over when one dies | Trust, doubt, blame; every captain plays differently | ships | `captain` |
| Keep the engine for the dodge | Weighs fire against a captain who cannot steer away from the next hit without fuel, power and cables | Hard choices | ships | `order` |
| Brace for the hit | Sees on a small radar where it will hit, and shuts bulkheads there in time | Tension before the blow; sea ships, submarines | ships | `order` |
| Radio calls | Answers people who ask for something that puts others at risk | A real dilemma, not a written story: people on both sides | ships | `answer` |
| Instruments that lie | Decides on readings that may be missing, old or wrong | Doubt; comparing one room with the next | ships | |
| A crew that acts by itself | Reckons with people who fill holes with foam, balloons or plates, fight fires and turn doors by hand, each with their own training, experience and courage; it can also make things worse | Rescue games, sieges, colony games | ships | |
| Frightened and helpful crew | Reckons with people who freeze, follow others, do stupid things or save someone | Every crew plays differently | ships | |
| Pods that wait | Tells the pods of one bay to leave only when every seat is taken | Hard choices | ships | `order` |
| Pods and oxygen | Lets the pods of one bay wait until full, or feeds oxygen to a room | Hard choices | ships | `order` |
| Report that replays every decision | Sees afterwards how the same game would have ended with other orders | Learning from mistakes, one more try | ships | |
| Abandon ship | Sounds the alarm; people walk to the pods, some by way of spacesuits | Knowing when to give up | ships | `abandon`, `order` |
| Score against doing nothing | Sees people, air and engine saved, next to the same hit without help | Shows that your choices mattered | ships | |
| Let the computer play | Watches an example | Teaches the game | ships | `adviser` |

## Only for tests and films

`tick`, `film` (time passes only when told so) and `wreck` (a grenade goes off at a chosen place).

## Asked for, not built yet

Nothing at the moment. An idea of Claude's: dragging wounded friends and bodies to another place in the battle.
