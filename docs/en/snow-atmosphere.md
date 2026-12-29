# Snow atmosphere demo

This optional renderer effect uses the existing sprites. It defaults to off.
For a native build, set `VERA20K_SNOW_ATMOSPHERE` to a UTF-8 text file's path
before starting the game. Pick a snow map. The demo applies to any battlefield
while enabled. It changes no simulation, save, replay or network data.

Start the file with `Enabled=true`. Put one `Key=Value` per line, using plain
numbers without a percent sign. Save edits during play to tune the picture.
The renderer checks for a changed modification time at most twice a second.
Set `Enabled=false` to compare the original. A missing file disables the effect.
Missing, invalid and non-finite values use their defaults and warn once per key.
Finite values are clamped. Browser builds skip file loading and start disabled.

| Key | Default | Range | Effect |
|---|---:|---:|---|
| Enabled | false | true/false or 1/0 | Run the demo |
| Grade | 100 | 0–100 | Blend in the cold grade, including contrast and saturation |
| Contrast | 105 | 50–150 | Contrast around middle grey, 100 unchanged |
| Saturation | 78 | 0–150 | Colour intensity, 100 unchanged |
| ShadowTint | 100 | 0–100 | Blue tint on native and projected shadows |
| ShadowLength | 40 | 0–128 | March height in world pixels, 0 disables projection |
| ShadowStrength | 43 | 0–80 | Projected shadow darkness |
| CloudStrength | 24 | 0–65 | Maximum cloud dimming on ground |
| CloudScale | 100 | 10–500 | Cloud size relative to the default |
| CloudSpeed | 100 | 0–500 | Cloud and fog drift relative to the default |
| SunStrength | 55 | 0–200 | Reflected light intensity |
| SunX | 19 | 0–100 | Streak centre as a percentage from the battlefield's left edge |
| SunWidth | 5 | 0.5–50 | Gaussian width as a percentage of battlefield width |
| Bloom | 25 | 0–150 | Glow gain |
| BloomThreshold | 65 | 0–100 | Peak linear channel threshold with a soft transition |
| Fog | 16 | 0–40 | Maximum corner mist opacity |
| Snow | 100 | 0–200 | Flake intensity relative to the default |
| SnowSpeed | 100 | 0–500 | Flake drift relative to the default |

## What the demo estimates

Two snapshots bracket the object draws. Matching pixels count as ground.
Near-halved RGB565 colours count as native shadows. Other changes can cast
shadows, including effects, selection marks and some early status graphics.
Remembered buildings and cell overlays can already be in the ground picture.
Bright neutral areas stand in for snow and ice, so pale roofs can catch glare.
The projection has no height, contact point or material information. Aircraft,
cliffs, water, bridges and tall buildings can give implausible shadows.

The shroud plane and black ground exclude hidden sources and destinations.
Later labels and screen controls stay above the effect. Motion follows the
tactical presentation clock, including holds and exact-step captures.
