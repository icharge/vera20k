# Menu demo battlefield

VERA can play a battle behind the front end, giving the menu
a Generals-inspired live battlefield in place of the menu's movie. The
main menu and Single Player show a static game logo over the battlefield;
Movies & Credits keeps the original RA2TS video as a faint moving layer.
This is VERA's own presentation feature; gamemd has no such backdrop and stock
play is unchanged.

```ini
[VERA]
MenuDemoMap=Frontline
```

Values (case-insensitive):

* `Frontline`: VERA's own menu battle (below).
* `Invasion`: VERA's second, a Soviet invasion of an American city (below).
* In RA2 Mode (docs/ra2-mode.md), both play **Heartland** (below) instead:
  they use Yuri's Revenge units, which RA2 Mode does not have.
* A comma-separated list of any of these (`Frontline,Invasion,ALL5`, up to
  16): each time the battle on screen starts over (a VERA battle's ten-minute
  restart, a lost mission, a random battle's twelve minutes), the next one in
  the list takes its place, and after the last the first again. Empty and
  `Off` entries are left out. Options offers Frontline + Invasion as a row
  and keeps any other saved list as its own row.
* `Allied`, `Soviet` or `BootCamp`: that campaign's first mission.
* A campaign record of `[Battles]`, such as `ALL5` or `SOV3`: that mission.
* `Random`: a battle between computer armies. Up to four armies of random sides
  and colours, Hard, take random starts on a random Battle map the player has,
  and the player watches (an observer). After 12 minutes another random
  battle takes its place. The observer's house counts as beaten from the start,
  so no outcome marks the battle's end; the clock does.
* Empty or `Off`: Frontline behind Classic widescreen and Battle TV;
  Classic never plays a battle.

A record the campaign list lacks logs the refusal and keeps the retail menu.
Options shows the setting as **Battle Behind Menus** on the Experimental page (Frontline, Random battle,
then every mission of the campaign list; an empty setting shows as Frontline). A pick
there starts the next time the main menu is at rest. Which menus show the battle is
the menu style's (docs/menu-styles.md): Classic never plays one, and Classic
widescreen and Battle TV play Frontline when the setting is empty or `Off`.

## Frontline

Frontline is a small temperate mission built into the game
(`src/map/bundled/vera-menu-frontline.map`, about 110 KB, so the browser build
has it too). It is made only from retail tiles, structures and units, and it
loads through the campaign pipeline under the Allied campaign's first record,
which lends only its campaign identity; it is not in the Skirmish map list.

* **Layout:** three outposts round a crossing: Allied on the left (Prism
  towers, pillboxes, Patriots, war factory, barracks, airforce command),
  Soviet on the right (Tesla coils, sentry guns, flak cannons, war factory,
  barracks, radar) and Yuri at the top (Gattling cannons, Psychic towers,
  war factory, barracks), with a village to the south.
* **Camera:** it opens centred on the crossing (the map jumps the view there
  on its first frame, at the window's size). For now a repeating trigger
  only pans it back to the crossing every 30 game seconds
  (`CAMERA_TOUR_ON` in the map's script turns the tour below back on). The
  tour is a chain of triggers, each enabling the next, round the field: the Allied base, a sweep to the Yuri
  base, down to the crossing, the Soviet base, a sweep to the village, back
  to the crossing, and round again. Pans use FocusOn's slowest rate; the
  sweeps between bases the next.
* **Day and night:** another trigger chain loops day (two minutes), dusk,
  night (two minutes) and dawn, about six minutes at the menu's speed. Each
  phase sets the ambient light the game fades to (action 73) and steps the
  light's colour there over a few seconds (actions 142 to 144): warm at
  dusk, dark blue at night.
* **Bases:** each outpost has power plants enough for its defences, and its
  production buildings and power plants are tougher than retail's (the
  map's own `[GAWEAP] Strength=` and so on), so a breakthrough does not end
  the show. Every building is AI Repairable (`[Structures]` field 15) and the
  armies hold money for repairs, so a damaged base mends itself.
* **Action at once:** tanks and infantry of all three sides start in contact
  on the crossing, hunting (mission `Hunt`).
* **Keeps going:** repeating triggers send equal waves from each side
  (armour and infantry every 35 game seconds, heavy units every 70, aircraft
  every 90 to 130: Harriers, Black Eagles, two Kirovs, Siege Choppers and
  Floating Discs). Ground waves arrive from off screen behind each base and
  aircraft fly in from the edge, so nothing appears in view. Each wave goes
  to the crossing, then hunts (team script Attack, quarry 1: anything) for as
  long as it lives, so the fighting spreads into the bases' defences.
* **Base guards:** every minute each side sends a guard (three tanks and
  five infantry) to its own base; it guards the base a while, then joins
  the hunt, so the next guard keeps the base manned.
* **Watching:** the player's house owns nothing and is allied to no army, so
  EVA never reports an ally under attack; the battlefield is revealed on the
  first frame. A campaign has no automatic
  defeat, so the house never loses.
* **Starts again:** after 1200 game seconds (about ten minutes at the menu's
  speed) the map announces the player's defeat, and the demo reloads it.

## Invasion

Invasion (`src/map/bundled/vera-menu-invasion.map`) is an original urban map:
city blocks of offices, apartments and warehouses round a central plaza.
An American base holds the east of the city (Prism towers, pillboxes,
Patriots, war factory, barracks); Soviet columns of Rhinos, Flak tracks and
Conscripts march in from the west along a boulevard and the northern
streets, Conscripts parachute onto the plaza and in front of the American
line (a `Droppod=yes` team: the plane flies in from the team's
`TransportWaypoint` and drops at its Reinforcement waypoint), Kirovs and V3s
come in behind, and Harriers and Black Eagles answer. American waves arrive
from off screen behind their base; every wave, and the paratroopers where
they land, hunts as Frontline's do, the American base gets a guard every
minute, its buildings repair themselves, and the camera tours the
boulevard, the plaza, the northern streets and the American base.

Its opening trigger plays Hell March 2 (action 20 with the theme name
`HM2`, from RA2's theme list, which VERA appends to the playlist). A battle
whose map plays music keeps it: the main menu's INTRO theme gives way to it
until the battle ends or a match starts (`MenuDemo::owns_music`).

## Heartland

Heartland (`src/map/bundled/vera-menu-heartland.map`) is RA2 Mode's battle,
made only from Red Alert 2's tiles, structures and units. An Allied base
(Prism towers, pillboxes, Patriots, war factory, barracks, airforce command)
and a Soviet base (Tesla coils, sentry guns, flak cannons, war factory,
barracks, radar) face each other across farmland, with a farm to the north
and a hamlet to the south. It follows Frontline's rules: the armies start in
contact and hunt, waves (armour, infantry, heavy units, Harriers, Black
Eagles and Kirovs) arrive from off screen behind each base, each base gets a
guard every minute, its buildings repair themselves and its power plants
keep the defences firing, the watching house is allied to no army, and the
camera stays on the field (a repeating trigger eases it back every 30 game
seconds). It plays no music of its own and has no day-night cycle.

`python -m tools.menu_maps <frontline|invasion|heartland> <out.map>` writes any map
(`tools/menu_maps/`); change a layout, waves or timings there and regenerate
the map rather than editing it.

## What happens

* At startup, once the startup movie has played, the battle loads under the
  splash, and the splash stays up until it is ready (beyond its usual six
  seconds only when the load takes longer), so the menu opens on the battle
  with no dark wait. Without a splash it starts on the first usable
  boot-menu pass, with no other page or load owning the screen. It reads the
  mission through the ordinary campaign loading pipeline: it is the authored
  mission, not a separate demo format.
* The mission is read **behind the menu**: `GameScreen::Loading` stays the
  screen that drives the loading stages, but the loading screen and its
  progress frames are not painted. The retail main menu (the boot screen the
  player is already looking at) stays on screen, with no page taking input,
  until the world is installed.
* The install keeps the world but shows `GameScreen::MainMenu` instead of the
  match. `app::frontend::menu_demo` owns this phase.
* The world **advances at the normal pace**: the simulation, AI, triggers and
  animations run as in a match. The screen is the shell, so the match's input
  poll is not active: the mouse and keyboard belong to the menu and never reach
  the battlefield. The pointer never hovers or selects a unit.
* The battlefield's own effects and voices play at **30%** of the profile's
  `SoundVolume`/`VoiceVolume` (`menu_demo::DEMO_SOUND_SHARE`), so the menu stays
  in front. The menu's music and interface sounds keep their settings. They fade
  out over 0.6 s while a movie or the credits play, and in the Modern style while
  a page in the traditional layout shows, and back in after.
* The battle **holds still** while a movie or the credits play over the menus,
  and carries on from where it was afterwards rather than catching up.
* The demo draws no battlefield strings: no message list, trigger text,
  objective lines, chat or tooltip text over the map, and no timer lines (the
  mission's countdown and the superweapons').
* Nothing scrolls the demo's view: the pointer at a window edge, the arrow keys
  and a right drag belong to the menu (`advance_in_game_runtime_mode` turns the
  pass's scrolling off while the demo runs).
* The world is painted as the bare battlefield: the sidebar layout floats, so
  the tactical view is the whole frame, and no sidebar art or surface is built.
  There is no in-game sidebar behind the menu.
* The main menu and its family pages keep the movie frame, but the area inside
  it reveals the battlefield. Main Menu and Single Player hide the movie and
  show the transparent `Resources/yrlogo.png` from the player's game install
  when available; Movies & Credits plays RA2TS at 28% opacity. The whole
  movie window is the battlefield (the RA2TS bevel belongs to the movie, not
  the frame); the page's own art around it, the right sidebar, the lower
  strip, controls, captions and cursor draw opaque in their retail colours.
  The battlefield shows only on the page, left of the sidebar: a window too
  tall or narrow to spread the page keeps the retail page with black bars,
  as Classic does, and the battle stays inside it.
* Mission-camera pans (`FocusOn`) move the battle's view in whole-pixel
  steps once per game frame, which at the menus' slow pans reads as a
  shake; the menu draws the view eased toward those steps
  (`MenuDemo::eased_view`, presentation only), and a jump or a new battle
  is shown at once.
* The battle's camera is centred on the window: the sidebar it does not
  show floats for its camera as well as its picture (it is part of the
  sidebar spec while the demo loads or runs), and a resize keeps the
  middle of the view in the middle.
* Modern's battle fills the window before its menu comes in; as the menu
  comes in, the battle's foot rises to the lower strip, so a window taller
  than the menu's frame shows no battle below it.
* The battle draws at the window's size and never through the match's
  Options zoom, whose frame can be a pixel narrower than the window.
* Other shell pages (Skirmish, Options, LAN, the online pages) keep their
  page at its fitted size, since their controls reach its edges; the battle
  fills the whole window and shows in the bars around the page instead of
  black, inside a steel frame along the window's four edges
  (`main_menu_shell_render::window_frame`). The sidebar spec drops the strip under the battlefield as well as
  floating the sidebar, so the battle reaches the window's foot.
* Other shell pages share the battlefield as a **semi-transparent** backdrop:
  their page surface composes over the map at 90% opacity
  (`shell_pass::MENU_DEMO_ALPHA`) to the left of the opaque right sidebar. Page
  movies and pictures without the family video frame are skipped while the demo
  runs. Campaign selection keeps its faction emblems and difficulty control.
  This covers Skirmish, Options, Keyboard Options, LAN and network setup.
* A demo mission that is **lost** reloads itself behind the menu; a won
  mission stays on its last frame. The restart follows the house's published
  defeat, before any mission-failed banner can cover the menu.
* The world is submitted before the page's pass: the demo renders the battle
  into its own submission, then copies it, then the page composes over it. The
  page's pass loads the copied frame, which a copy recorded in the same pass
  did not preserve.
* A demo writes no save: a campaign's opening save is for a mission the
  player started, and the demo leaves that one-shot save to the next real
  campaign start.
* Starting any real match ends the demo: its world gives way to the match's
  (`begin_loading` calls `MenuDemo::launch_begins`). Back at the main menu, the
  demo loads again once the menu is at rest. A failed or rejected demo load
  returns to the ordinary menu instead of a result card.

## Residuals

* A message box opened over the demo (the Esc menu, the exit confirm) paints
  over the current page and battlefield, so the map stays behind it.
* The battlefield is drawn every shell frame. A campaign's opening map has few
  objects, so this is cheap; a demo of a 20,000-unit battle would not be.

## Debugging

The game log names the mission it loads:

```
Menu demo: loading ALL01T.MAP (all1) behind the main menu
Menu demo battlefield is up: Allied
```

An unavailable campaign, failed map load or battlefield draw returns to the
ordinary menu and opens a notice with the failure and a recovery step. The
setting is presentation only: it is not part of the rules digest and never
reaches the simulation.
