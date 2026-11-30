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
| `BattleTv` | **Battle TV**: the main menu's own art, laid out as Classic widescreen, with the battle playing inside the RA2TS movie's television where its picture would be. |
| `Modern` | The way C&C Generals opens: the battle fills the window with the game logo in the middle, and the first mouse move, click or key brings in the retail main menu over it. |

An unknown value reads as `Classic`. Options shows the setting as **Menu Style** under
Extensions (and on the General page of the in-game menu), and a pick applies at once.

## What each style covers

* **Classic** is the retail menu: it never plays a battle, whatever `MenuDemoMap`
  says. Picking it in Options stops a battle on screen.
* **Classic widescreen**, **Battle TV** and **Modern** are drawn over a battle
  (`frontend::menu_demo`), never the RA2TS movie: the setting's battle, or the Allied
  campaign's first mission when it names none. While the battle loads, the menu shows
  its background without the movie (Battle TV: the television with a black picture);
  only when no battle can play (none loads) does the movie come back. A real match
  replaces the battle, and it loads again back at the main menu.
* **Classic widescreen** spreads the three movie-frame pages: the main menu (`0xE2`),
  Single Player (`0x100`) and Movies & Credits (`0x101`). The battle fills the spread
  frame under the translucent shell background (MNSCRNL), which spreads with it: its
  outer quarters keep their shape and the column where each meets its middle stretches
  over the gap (`shell_paint::spread_quads`). When the movie does show, it keeps its
  shape, centred. The status line keeps its place from the window's left edge. A
  window narrower than 4:3 keeps the page at the window's full height too
  (`ShellScale::filling_height`): the page's left part runs past the
  window's left edge, the movie frame and lower strip are cut to the window
  (their edges keep their shape), and the button column stays whole at the
  right, up to 45% of the window's width; past that the page stops growing
  and bars return above and below.
* **Battle TV** keeps Classic widescreen's layout, art and panel colours
  (`ui::main_menu_shell::compute_modern_layout`) and shows the battle through the
  RA2TS television on the main menu, Single Player and Movies & Credits. The movie
  draws the television's frame; the battle shows only through its picture's opening,
  so the frame is the mask and the black border inside the bezel stays
  (`ui::main_menu_shell::opening_bands`, measured from the movie's frame: the area
  the bezel encloses, less 22 native pixels). The controller, the press sounds and
  every action are the retail page's. The television stretches over the spread
  area: its rounded sides keep their shape (the outer 22% each side) and its straight
  top and bottom run longer (`shell_paint::three_slice_quads`). In a tall window it
  grows down its height the same way: its rounded top and bottom keep their shape (the
  outer 43% each, `TV_EDGE_V`) and its straight sides run longer, the picture's
  opening and the radar grid following (`tv_y`).

  **TV Picture** (Options, Extensions; not on the in-game page) picks what lies over
  the battle in it: **Clear** is the battle alone, **Crt** adds faint scanlines, and
  **CrtGrid** (the default) scanlines and a light red radar grid.

  ```ini
  [VERA]
  BattleTvPicture=CrtGrid ; Clear | Crt | CrtGrid
  ```
* Every other page (Skirmish, Options, the online pages and the rest) keeps its own
  layout in all three styles.

* **Modern** (`app::frontend::modern_intro`) opens on the battle alone: it fills
  the window, the installed game's logo (`Resources/yrlogo.png`) sits in the middle
  and a line under it asks for the mouse or a key. The first real pointer move, click,
  wheel or key reveals the menu over 0.65 s: the logo lifts to the top left at half
  its size, the right column slides in from the window's edge with the retail
  button slide-in and its sound, and a metal border (cut from the RA2TS movie's own
  frame) and the lower strip frame the battle. A click or key that reveals the menu
  only reveals it, so it never presses a button the player has not seen. Left alone,
  the menu hides again and the logo comes back:

  ```ini
  [VERA]
  ModernHideMenu=60 ; Never | 30 | 60 (seconds without input)
  ```

  Options shows it as **Hide Menu** under Extensions. Back from a page, a box or a
  match the menu shows at once. Modern's layout is Classic widescreen's, and the
  pages it opens show as Classic widescreen.

## The battle behind the menu

`[VERA] MenuDemoMap=` picks what plays behind the menus (docs/menu-demo.md). Options
shows it as **Battle Behind Menus**: Random battle, or any mission of the
campaign list (`[Battles]`); left empty, it is the Allied campaign's first mission.
Classic widescreen shows it in its spread frame, Battle TV in its television, and
Classic not at all.

## Residuals

* The lower strip stretches with the spread area rather than being sliced.
