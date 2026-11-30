# Menu styles

VERA can draw its front-end menus three ways. The setting is presentation only: it
never reaches the simulation, the rules digest or an online match, and Classic, the
default, is the retail shell gamemd draws.

```ini
[VERA]
MenuStyle=Classic
```

| Value | What the menus look like |
| --- | --- |
| `Classic` | The retail 800x600 shell, scaled to fit the window at its own shape, over the retail movie. No battle plays behind it. |
| `Widescreen` | The retail shell with its right-hand button column at the window's right edge, scaled to the window's height, and a battle in the movie frame spread over the rest of a wide window. |
| `Modern` | The main menu's own art, laid out as Classic widescreen, with the battle playing inside the RA2TS movie's television where its picture would be. |

An unknown value reads as `Classic`. Options shows the setting as **Menu Style** under
Extensions (and on the General page of the in-game menu), and a pick applies at once.

## What each style covers

* **Classic** is the retail menu: it never plays a battle, whatever `MenuDemoMap`
  says. Picking it in Options stops a battle on screen.
* **Classic widescreen** and **Modern** are drawn over a battle
  (`frontend::menu_demo`), never the RA2TS movie: the setting's battle, or the Allied
  campaign's first mission when it names none. While the battle loads, the menu shows
  its background without the movie (Modern: the television with a black picture);
  only when no battle can play (none loads) does the movie come back. A real match
  replaces the battle, and it loads again back at the main menu.
* **Classic widescreen** spreads the three movie-frame pages: the main menu (`0xE2`),
  Single Player (`0x100`) and Movies & Credits (`0x101`). The battle fills the spread
  frame under the translucent shell background (MNSCRNL), which spreads with it: its
  outer quarters keep their shape and the column where each meets its middle stretches
  over the gap (`shell_paint::spread_quads`). When the movie does show, it keeps its
  shape, centred. The status line keeps its place from the window's left edge. A
  window with no width to spare (4:3 or taller) shows the retail page.
* **Modern** keeps Classic widescreen's layout, art and panel colours
  (`ui::main_menu_shell::compute_modern_layout`) and shows the battle through the
  RA2TS television on the main menu, Single Player and Movies & Credits. The movie
  draws the television's frame; the battle shows only through its picture's opening,
  so the frame is the mask and the black border inside the bezel stays
  (`ui::main_menu_shell::opening_bands`, measured from the movie's frame: the area
  the bezel encloses, less 22 native pixels). The controller, the press sounds and
  every action are the retail page's.

  Two settings shape the television (Options, Extensions; not on the in-game page):

  ```ini
  [VERA]
  ModernTv=Wide          ; Wide | Retail
  ModernTvPicture=CrtGrid ; Clear | Crt | CrtGrid | Radar
  ```

  * `ModernTv`: **Wide** stretches the television over the spread area; its rounded
    sides keep their shape (the outer 22% each side) and its straight top and bottom
    run longer (`shell_paint::three_slice_quads`). **Retail** keeps its own shape,
    centred.
  * `ModernTvPicture`: what lies over the battle in it. **Clear** is the battle
    alone, **Crt** adds faint scanlines, **CrtGrid** (the default) scanlines and a
    light red radar grid, and **Radar** scanlines with the movie's own picture
    faint over the battle.
* Every other page (Skirmish, Options, the online pages and the rest) keeps its own
  layout in all three styles.

## The battle behind the menu

`[VERA] MenuDemoMap=` picks what plays behind the menus (docs/menu-demo.md). Options
shows it as **Battle Behind Menus**: Random battle, or any mission of the
campaign list (`[Battles]`); left empty, it is the Allied campaign's first mission.
Classic widescreen shows it in its spread frame, Modern in its television, and
Classic not at all.

## Residuals

* The lower strip stretches with the spread area rather than being sliced.
