# Menu demo battlefield

VERA can play a campaign's first mission behind the front end, so every menu
page shows the same live battlefield instead of its own movie or backdrop.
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

* Once the splash and any startup movie are over and the main menu is at rest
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
* The main menu keeps its own art **opaque**: the right panel, buttons, lower
  strip and the large movie frame stay, and only the video area inside that
  frame is a hole onto the live battlefield. The movie itself is not drawn.
* Every other shell page shares the battlefield as a **semi-transparent**
  backdrop: the page's art and background compose over the map at 78% opacity
  (`shell_pass::MENU_DEMO_ALPHA`), while the right panel, button column and
  lower strip stay opaque. A page's own movie or picture under its art is
  skipped while the demo runs. This covers the family pages and the
  directly-painted shells (Skirmish, Options, LAN, network setup).
* A demo mission that is **lost** reloads itself behind the menu; a won
  mission stays on its last frame.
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

An unavailable campaign or first mission logs the refusal and leaves the retail
menu in place. The setting is presentation only: it is not part of the rules
digest and never reaches the simulation.
