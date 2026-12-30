# Reusable mechanics

Building blocks that any game can use. Rule: nothing is deleted when a game stops using it.

## Simulation (`crates/mechanics`)

| Part | What it does | Could also be used for | Used now |
|---|---|---|---|
| `solid` | Weight balance and push of a material, worked out from an object's outline | shells, debris, dropped cargo | yes |
| `flight` | Flight through air with drag and gravity, and aiming | thrown tools, missiles, falling cargo | yes |
| `cavity` | A hole in soft material that opens and springs shut | wounds, soft armour, mud | yes |
| `tumble_simple` | Quick tumbling from a few measured numbers | crowds of small debris | no, kept |
| `datafile` | Reads content from text files and explains mistakes | parts, rooms, trucks, weapons | yes |
| `fingerprint` | One number that shows two runs are identical | multiplayer checks, replays | yes |
| `math` | Sine, angle and logarithm that are equal on every PC | everything | yes |

`crates/server/src/session.rs` holds automatic slow motion and "fewer steps when the PC is slow".

## Screen (`client`)

| Part | What it does | Used now |
|---|---|---|
| `link.gd` | Starts the simulation and talks to it | yes |
| `state.gd` | Remembers what was last reported | yes |
| `range_view.gd` | Flat 2D view | yes, "2D" button |
| `range_3d.gd` | 3D view with a camera you can turn | yes, "3D" button |
| `models.gd` | Low-poly shapes from simple pieces | yes |
| `tube.gdshader` | Draws a changing cavity cheaply | yes |
