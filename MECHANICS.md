# Reusable mechanics

Building blocks that any game can use. Rule: nothing is deleted when a game stops using it.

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
| `range_view.gd` | Flat 2D view | yes, "2D" button |
| `range_3d.gd` | 3D view with a camera you can turn | yes, "3D" button |
| `models.gd` | Low-poly shapes from simple pieces | yes |
| `tube.gdshader` | Draws a changing cavity cheaply | yes |
