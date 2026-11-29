# Menu demo battlefield

VERA can play a campaign's first mission behind the front end, giving the menu
a Generals-inspired live battlefield with a translucent blue shell. The
main menu and Single Player show a static game logo over the battlefield;
Movies & Credits keeps the original RA2TS video as a faint moving layer.
This is VERA's own presentation feature; gamemd has no such backdrop and stock
play is unchanged.

```ini
[VERA]
MenuDemoMap=Allied
```

Values are `Allied`, `Soviet` or `BootCamp` (case-insensitive; `all1`, `sov1`
and `tut1` also name the campaign). An empty value, `Off` or any unknown value
keeps the retail menus.

## What happens

* On the first usable boot-menu pass, after the splash and any startup movie,
  with no other page or load owning the screen, the game reads the selected
  campaign's first mission through the ordinary campaign loading pipeline.
  Loading is not a separate demo map format: it is the authored mission.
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
* The battlefield's own effects and voices play at **half** the profile's
  `SoundVolume`/`VoiceVolume`, so the menu stays in front. The menu's music and
  interface sounds keep their settings.
* The demo draws no battlefield strings: no message list, objective lines,
  chat or tooltip text over the map.
* The world is painted as the bare battlefield: the sidebar layout floats, so
  the tactical view is the whole frame, and no sidebar art or surface is built.
  There is no in-game sidebar behind the menu.
* The main menu and its family pages keep the movie frame, but the area inside
  it reveals the battlefield. Main Menu and Single Player hide the movie and
  show the transparent `Resources/yrlogo.png` from the player's game install
  when available; Movies & Credits plays RA2TS at 28% opacity. Their parent
  art blends over the map at 72%. The battlefield stops at the right sidebar;
  that column has an opaque base and its art draws at full page opacity. The
  blue-tinted panel and lower strip use 120% of their authored opacity, capped
  at opaque; controls, captions and cursor remain opaque.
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
* Starting any real match abandons the demo for the rest of the process
  (`begin_loading` calls `MenuDemo::launch_begins`). A failed or rejected demo
  load returns to the ordinary menu instead of a result card.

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
