# Map atmosphere

Maps can draw with soft shadows, moving cloud shadows, corner mist and a light
that fits their theater, using the existing sprites. Turn on **Map Atmosphere**
under Options, General, or set `MapAtmosphere=yes` under `[VERA]` in `VERA.INI`.
It is off by default, takes effect at once and works on maps of every theater.
It changes no simulation, save, replay or network data, so players in one match
can choose differently.

| Theater | Look |
|---|---|
| Snow | Winter light and drifting snow |
| Temperate | Warm afternoon sun |
| Urban, New Urban | Clear daylight |
| Desert | Golden sun and wind-blown dust |
| Lunar | Hard cold light, no clouds or cloud shadows |

Each look dims the map a little and lights part of the view with a streak of sun.
Outside the snow theater a dark map is dimmed less and gets less sun, so a night
map stays as dark as it is. Soft shadows appear on every theater. Moving cloud shadows appear everywhere
except lunar.

## Tuning file

To change the look in a native build, set `VERA20K_MAP_ATMOSPHERE` to a UTF-8
text file's path before starting the game. `Enabled=true` in it forces the look
onto any map, whatever the box says. With `Enabled=false` the box decides and the
file only sets the values below.

Each theater has its own default values. The Default column lists the values for
the snow theater; other theaters use their own. Put one `Key=Value` per line,
using plain numbers without a percent sign. Keys present in the file override the
current theater's values; missing keys keep them. Invalid and non-finite values
warn once per key and keep the theater's value. Finite values are clamped. Save
edits during play to tune the picture. The renderer checks for a changed
modification time at most twice a second. A missing file leaves the defaults.
Browser builds skip the file.

| Key | Default | Range | Effect |
|---|---:|---:|---|
| Enabled | false | true/false or 1/0 | Force the look onto any map |
| Grade | 100 | 0–100 | Blend in the grade, including contrast and saturation |
| Contrast | 118 | 50–150 | Contrast around middle grey, 100 unchanged |
| Saturation | 80 | 0–150 | Colour intensity, 100 unchanged |
| ShadowTint | 100 | 0–100 | Tint on the shadows |
| ShadowLength | 75 | 0–128 | How far a shadow is drawn out past the sprite shadow, in world pixels. Cliff shadows grow with it. 0 leaves only the contact shade |
| ShadowStrength | 80 | 0–95 | Shadow darkness |
| CloudStrength | 48 | 0–65 | Maximum cloud dimming on ground |
| CloudScale | 75 | 10–500 | Cloud size relative to 100 |
| CloudSpeed | 200 | 0–500 | Cloud and fog drift relative to 100 |
| SunStrength | 75 | 0–200 | How bright the sun streak is: a glint on snow, stronger ground colour elsewhere |
| SunX | 19 | 0–100 | Streak centre as a percentage from the battlefield's left edge |
| SunWidth | 7 | 0.5–50 | Gaussian width as a percentage of battlefield width |
| Bloom | 50 | 0–150 | Glow gain |
| BloomThreshold | 60 | 0–100 | Peak linear channel threshold with a soft transition |
| Fog | 40 | 0–80 | Maximum corner mist opacity |
| Snow | 100 | 0–200 | Flake intensity relative to 100 |
| SnowSpeed | 100 | 0–500 | Flake drift relative to 100 |
| Balance | 100 | 0–100 | How much of the map's own light is taken out first, so violet and bright blue maps start from the same base light |
| Exposure | 40 | 10–200 | Brightness before the grade, 100 unchanged |

## What the look estimates

Three snapshots are compared: the ground, the ground with trees and building
bodies, and the finished objects. Matching pixels count as ground. Near-halved
RGB565 colours count as sprite shadows. Those are taken off, and one softened
shadow of the same shape is drawn out along the sprite shadows' own direction,
right and slightly up. The sun streak follows the same direction.

Only the snow theater has a glow. Trees and building bodies never glow. Whatever is drawn after them can, such as
fire, beams, explosions and yellow house-coloured flags.

Cliffs shade the ground behind them from the map's cell levels, and lightly what
stands there. A step of one level is a ramp and casts nothing. Bridge decks count
at their own height. Objects have no height information: shadows that fall on
another building stay as the game draws them, and remembered buildings and cell
overlays can already be in the ground picture. Each theater supplies its own
light and weather: winter light and drifting snow on snow maps, a warm afternoon
sun on temperate maps, clear daylight on urban and new urban maps, a golden sun
and wind-blown dust on desert maps, and hard cold light with no clouds on lunar
maps. Bright neutral ground stands in for snow and ice on snow maps.

Lightning Storms and nuclear flashes are kept: the balance uses the map's light
from before them. Units and buildings carry extra light of their own, so they
lose the map's darkness but only part of its hue. Some keep a slight tint.

The shroud plane and black ground exclude hidden sources and destinations.
Later labels and screen controls stay above the effect. Motion follows the
tactical presentation clock, including holds and exact-step captures.
