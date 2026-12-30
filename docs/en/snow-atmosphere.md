# Snow atmosphere

Snow maps can draw with a low sun, soft shadows, moving clouds, corner mist and
drifting snow, using the existing sprites. Turn on **Snow Atmosphere** under
Options, General, or set `SnowAtmosphere=yes` under `[VERA]` in `VERA.INI`. It is
off by default, takes effect at once and works on maps of the snow theater only.
It changes no simulation, save, replay or network data, so players in one match
can choose differently.

## Tuning file

To change the look in a native build, set `VERA20K_SNOW_ATMOSPHERE` to a UTF-8
text file's path before starting the game. `Enabled=true` in it forces the look
onto any map, whatever the box says. With `Enabled=false` the box decides and the
file only sets the values below.

Put one `Key=Value` per line, using plain
numbers without a percent sign. Save edits during play to tune the picture.
The renderer checks for a changed modification time at most twice a second.
A missing file leaves the defaults.
Missing, invalid and non-finite values use their defaults and warn once per key.
Finite values are clamped. Browser builds skip the file.

| Key | Default | Range | Effect |
|---|---:|---:|---|
| Enabled | false | true/false or 1/0 | Force the look onto any map |
| Grade | 100 | 0–100 | Blend in the cold grade, including contrast and saturation |
| Contrast | 118 | 50–150 | Contrast around middle grey, 100 unchanged |
| Saturation | 80 | 0–150 | Colour intensity, 100 unchanged |
| ShadowTint | 100 | 0–100 | Blue tint on the shadows |
| ShadowLength | 75 | 0–128 | How far a shadow is drawn out past the sprite shadow, in world pixels. Cliff shadows grow with it. 0 leaves only the contact shade |
| ShadowStrength | 80 | 0–80 | Shadow darkness |
| CloudStrength | 48 | 0–65 | Maximum cloud dimming on ground |
| CloudScale | 75 | 10–500 | Cloud size relative to 100 |
| CloudSpeed | 200 | 0–500 | Cloud and fog drift relative to 100 |
| SunStrength | 75 | 0–200 | Reflected light intensity |
| SunX | 19 | 0–100 | Streak centre as a percentage from the battlefield's left edge |
| SunWidth | 7 | 0.5–50 | Gaussian width as a percentage of battlefield width |
| Bloom | 50 | 0–150 | Glow gain |
| BloomThreshold | 60 | 0–100 | Peak linear channel threshold with a soft transition |
| Fog | 40 | 0–80 | Maximum corner mist opacity |
| Snow | 100 | 0–200 | Flake intensity relative to 100 |
| SnowSpeed | 100 | 0–500 | Flake drift relative to 100 |
| Balance | 100 | 0–100 | How much of the map's own light is taken out first, so violet and bright blue maps start from the same white snow |
| Exposure | 40 | 10–200 | Brightness before the grade, 100 unchanged |

## What the look estimates

Three snapshots are compared: the ground, the ground with trees and building
bodies, and the finished objects. Matching pixels count as ground. Near-halved
RGB565 colours count as sprite shadows. Those are taken off, and one softened
shadow of the same shape is drawn out along the sprite shadows' own direction,
right and slightly up. The sun streak follows the same direction.

Trees and building bodies never glow. Whatever is drawn after them can, such as
fire, beams, explosions and yellow house-coloured flags.

Cliffs shade the ground behind them from the map's cell levels, and lightly what
stands there. A step of one level is a ramp and casts nothing. Bridge decks count
at their own height. Objects have no height information: shadows that fall on
another building stay as the game draws them, and remembered buildings and cell
overlays can already be in the ground picture. Bright neutral ground stands in
for snow and ice.

Lightning Storms and nuclear flashes are kept: the balance uses the map's light
from before them. Units and buildings carry extra light of their own, so they
lose the map's darkness but only part of its hue. Some keep a slight tint.

The shroud plane and black ground exclude hidden sources and destinations.
Later labels and screen controls stay above the effect. Motion follows the
tactical presentation clock, including holds and exact-step captures.
