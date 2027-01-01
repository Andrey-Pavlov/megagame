# Replacing the renderer

Godot only draws and passes on what the player does. It can be swapped for Unreal,
Bevy, an own renderer or anything else without touching the simulation.
`crates/sketch` is a working example in about 1,000 lines: it shows all six scenes
without Godot and without any library.

## What a new screen has to do

1. Start `ship-sim <port> <content folder> <scene>` with a free port number. Scenes:
   `gel`, `crash`, `street`, `battle`, `slice`, `ships`.
2. Connect to that port on `127.0.0.1` (TCP). Try again for a few seconds: reading the
   content takes a moment. The program ends by itself when the connection closes.
3. Read lines of text and draw. Send lines of text for what the player does.
   `protocol/messages.txt` lists all of them: `down` is to the screen, `up` is from it.
4. Ignore lines it does not know. `problem` carries a text for the player.

## Rules for reading

- A line is a name and values with single spaces between. `_` in a name stands for a space.
- "Packed" values are base64 of 4-byte numbers, lowest byte first: decimal numbers, or
  whole numbers where the list says ids, corners or joints. `-` or nothing is an empty list.
- Metres, seconds, radians. y is up, the axes are right-handed, flat ground is at y = 0.
  An engine with other axes (Unreal: z up, left-handed, centimetres) converts on arrival.
- Turns are `x y z w`. A point moves to `place + turn of point`. For a loose body of the
  street (`pose`) the point is first taken from the middle given in `loose`.
- Triangles of the street and of `slice_shape` are clockwise seen from outside. Faces of
  the crash scene (`piece`) are the other way round. Drawing both sides avoids the question.
- Plates of ships and panels of the car have four corners in a ring.
- `slice_place`: corner number 0 to 7 of a box is x + 2y + 4z, with each of them 0 or 1.
- `street` and `battle` send everything once, up to `ready`, and after that only changes.
  After `clear` it starts again.

## Time

- Without anything else the simulation sends its state about 60 times per second.
- `beat <seconds>` once per picture is better: each picture then gets one fresh state.
- For films and tests the screen hands out the time: `film` in the street and battle,
  `tick` in the crash, slice and ships scenes.
- Each report ends with the clock: `clock`, `crash_clock`, `now`, `slice_clock` or `tempo`.
- Slide things between the last two states, so that movement looks smooth.

## What belongs to the screen and has to be made again

Models of weapons, clothing and plants, the colours of the ground and the sky, light,
smoke and fire as pictures, sounds, menus, on-screen text, key settings, camera
movement, and the spoken lines of fighters. The simulation names what happens; each
screen chooses how that looks and sounds.

## What is checked automatically

`crates/server/tests/replaceable.rs`: the second screen shows all six scenes, the
simulation never mentions a graphics engine, the Godot screen does no physics and reads
no content files, and every command it sends is in the message list.
