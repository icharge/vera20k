# Menu demo battlefield

VERA can play a campaign's first mission behind the main menu, so `0xE2`
shows a live battlefield instead of the RA2TS movie, with the menu's own art
over it. This is VERA's own presentation feature; gamemd has no such backdrop
and stock play is unchanged.

```ini
[VERA]
MenuDemoMap=Allied
```

Values are `Allied`, `Soviet` or `BootCamp` (case-insensitive; `all1`, `sov1`
and `tut1` also name the campaign). An empty value, `Off` or any unknown value
keeps the retail menu and its movie.

## What happens

* Once the splash and any startup movie are over and `0xE2` is at rest with no
  other page or load owning the screen, the game reads the selected campaign's
  first mission through the ordinary campaign loading pipeline. Loading is not
  a separate demo map format: it is the authored mission.
* The mission is read **behind the menu**: `GameScreen::Loading` stays the
  screen that drives the loading stages, but the loading screen is not painted.
  The retail main menu (the boot screen the player is already looking at) stays
  on screen, with no page taking input, until the world is installed.
* The install keeps the world but shows `GameScreen::MainMenu` instead of the
  match. `app::frontend::menu_demo` owns this phase.
* Each menu frame draws the world through the normal in-match renderer
  (`app::presentation::render::render_game`), but as the bare battlefield: the
  sidebar layout floats, so the tactical view is the whole frame, and no
  sidebar art or surface is built. There is no in-game HUD behind the menu.
* The finished battlefield is copied into the window and the `0xE2` page paints
  over it in one pass with its art at 78% opacity
  (`menu_page_render::MENU_DEMO_ALPHA`), so the map reads through the panel and
  buttons. Text and the cursor stay opaque.
* The world is submitted before the page's pass: the demo renders the battle
  into its own submission, then copies it, then the page composes over it. The
  page's pass loads the copied frame, which a copy recorded in the same pass
  did not preserve.
* The demo is not advanced: it is one settled battlefield frame, not a match
  tick. The simulation stays where the load left it, so the menu theme, focus
  and input are the shell's.
* Starting any real match abandons the demo for the rest of the process
  (`begin_loading` calls `MenuDemo::launch_begins`). A failed or rejected demo
  load returns to the ordinary menu instead of a result card.
* Other menu pages (Single Player, Skirmish, Options, ...) keep their retail
  movie and layout. The battlefield shows only on `0xE2`, and only for the
  main-menu route.

## Residuals

* A message box opened over the demo page (the Esc menu, the exit confirm)
  presents the menu-only shell surface over the window, so the battlefield
  disappears under the box until it closes.
* The battlefield is drawn every menu frame. A campaign's opening map has few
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
