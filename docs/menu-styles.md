# Menu styles

VERA can draw its front-end menus several ways. The setting is presentation only: it
never reaches the simulation, the rules digest or an online match, and Classic, the
default, is the retail shell gamemd draws.

```ini
[VERA]
MenuStyle=Classic
```

| Value | What the menus look like |
| --- | --- |
| `Classic` | The retail 800x600 shell, scaled to fit the window at its own shape, over the retail movie. No battle plays behind it. |
| `BattleTv` | **Battle TV**: the main menu's own art, its right-hand button column at the window's right edge and its movie frame spread over the rest of a wide window, with the battle playing inside the RA2TS movie's television where its picture would be. |
| `Modern` | The way C&C Generals opens: the battle fills the window with the game logo in the middle, and the first mouse move, click or key brings in the retail main menu over it. |
| `Radar` | Modern's menu over an animated radar instead of a battle: a neon map, a turning sweep, blips that flash as it passes and pulse rings, with the game logo at the radar's middle. |

An unknown value reads as `Classic`; `Widescreen`, the Classic widescreen style earlier
builds had, reads as `BattleTv`, which keeps its layout and battle. Options shows the setting as **Menu Style** on the
**Experimental** page (the styles are made for modders for now; the in-game menu does
not offer them), and a pick applies at once.

## What each style covers

* **Classic** is the retail menu: it never plays a battle, whatever `MenuDemoMap`
  says. Picking it in Options stops a battle on screen.
* **Battle TV** and **Modern** are drawn over a battle
  (`frontend::menu_demo`), never the RA2TS movie: the setting's battle, or the Allied
  campaign's first mission when it names none. While the battle loads, the menu shows
  its background without the movie (Battle TV: the television with a black picture);
  only when no battle can play (none loads) does the movie come back. A real match
  replaces the battle, and it loads again back at the main menu.
* **Battle TV** spreads the three movie-frame pages: the main menu (`0xE2`),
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
  Battle TV keeps the retail art and panel colours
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

  **TV Picture** (Options, Experimental) picks what lies over
  the battle in it: **Clear** is the battle alone, **Crt** adds faint scanlines, and
  **CrtGrid** (the default) scanlines and a light red radar grid.

  ```ini
  [VERA]
  BattleTvPicture=CrtGrid ; Clear | Crt | CrtGrid
  ```
* Every other page (Skirmish, Options, Campaign, the online pages, the score pages
  and the rest) keeps its own layout. In Battle TV and Modern those pages always take
  a wide window's whole width, as upstream's **Widescreen Menus**
  (`[VERA] WideMainMenu=`) lays them out, the battle under them and no black at the
  sides (`MenuStyle::wide_menus`); in Classic they do when that option is on. The
  main menu, Single Player and Movies & Credits keep the menu style's own layout.

* **Modern** (`app::frontend::modern_intro`, `app::frontend::modern_menu_render`)
  opens on the battle alone: it fills the window inside a red steel frame, the
  game's logo (Yuri's Revenge's, or in RA2 mode Red Alert 2's, with a drop
  shadow; built into the game, `src/render/modern_menu/logo_*.png`) sits in the middle and a line under
  it asks for the mouse or a key. The first real pointer move, click, wheel or key
  reveals the menu over 0.65 s: the logo glides to the top right, the menu panel
  headed with the page's name (**MAIN MENU**) slides in from the window's right edge
  under it with the page's buttons in capitals. Two lights run round the frame's red
  grid, lighting only its lines, and a chase runs along the digital bar by the psi
  plate.
  The status help shows above the frame's psi plate at the bottom left and the
  version under the panel. A click or key that reveals the menu only
  reveals it, so it never presses a button the player has not seen. Left alone, the
  menu hides again and the logo comes back:

  ```ini
  [VERA]
  ModernHideMenu=60 ; Never | 30 | 60 (seconds without input)
  ```

  Options shows it as **Hide Menu** on the Experimental page. Back from a page, a box or a
  match the menu shows at once. Single Player and Movies & Credits show the same
  way, their buttons on the panel under the logo. Moving between these pages, the
  panel slides out to the right over the page's exit and the next page's panel
  slides in, while the logo glides to its new place (it never jumps: every move,
  the reveal's and a resized window's too, eases in over about a tenth of a
  second); Skirmish, Options, the online pages
  and the rest keep their own layout: the frame fades out as one opens (and back
  in on returning to a Modern page), the battle shows only
  through the page itself (black at its sides), and its sound fades out while such a
  page shows and back in on the Modern pages.

  Modern's art is YuriNET's Modern menu set (frame, panel and buttons), cut
  for the game by `tools/modern_menu_art.py` (which also turns the frame's red
  into a fine HUD grid over a slightly see-through red, so the battle shows
  through it) and embedded
  (`render::modern_menu`);
  none of it is retail art. The panel's heading is the game's text, so each page
  shows its own name. The layout
  (`ui::main_menu_shell::modern_panel_layout`) scales from a 1280x720 design to any
  window: the panel takes at most 46% of the width and fits the window's height, and
  the logo drops out where there is no room for it. The art is
  resampled to the window's scale whenever that changes, so it stays sharp.

* **Radar** (`render::radar_menu`) is Modern without the battle and without its
  frame: a neon red map of north-eastern North America covers the window, and a
  radar (rings, spokes, compass ticks and bearings) lies over it with the game
  logo at its middle. The sweep turns clockwise once every 4.5 s; each blip
  lights as the sweep's leading edge reaches it and fades over the next 1.6 s,
  and a pulse ring ripples out from it. Its panel is narrower than Modern's (300 design pixels, not 380) with slightly
  shorter buttons, and drawn see-through: dark red glass with thin red radar
  lines (`radar_menu/panel.png` and `button_*.png`, cut to Modern's geometry). It
  fades in where it stands rather than sliding. Everything else is Modern's: the logo
  and hint at rest, the first input bringing in the panel from the right, the
  hide timer (`ModernHideMenu=`), Single Player and Movies & Credits on the
  panel, and the other pages in their own layout (with neither battle nor
  movie behind them). Its panel stands in the middle of the window, over the
  radar's middle, and as it comes in the logo rises from the middle into the
  room above it. No battle loads (`MenuDemoMap=` is ignored) and the RA2TS
  movie does not play.

  The art is the radar set made for YuriNET, prepared by
  `tools/radar_menu_art.py` and embedded; none of it is retail art. The batch
  draws no rotated quads, so the sweep is turned on the CPU: its art is read
  once into polar form, and each frame a quarter-size picture of the radar
  looks each pixel's angle and radius up in it, drawn scaled with linear
  filtering.

## Your own pictures

A mod, or a player without one, can replace any picture of the **Modern** and **Radar**
styles. Put a PNG with the built-in picture's name in a `menus/<Style>/` folder:

```
Mods/
  My Mod/
    mod.ini
    menus/
      Modern/
        frame.png
        panel.png
        button_normal.png
      Radar/
        map.png
```

The game asks the selected mod's folder first, then `menus/<Style>/` in the settings
folder beside `VERA.INI` (for a player with **No mod**), and uses the picture built into
the game where neither has one. In a game the YuriNET launcher starts, the YuriNET server mods'
`menus/<Style>/` are asked before all of them (the last-loaded first), and the style
they name shows over the player's pick (docs/server-mod.md). It does this file by file, so a pack can replace one
picture and keep the rest. The pictures only change what one player sees: they are not
part of the rules a match compares.

| Style | File names |
| --- | --- |
| `Modern` | `frame.png`, `frame_grid.png` (the frame's grid lines, white on clear, which the scan lights show through), `panel.png`, `button_normal.png`, `button_hover.png`, `button_pressed.png`, `button_disabled.png` |
| `Radar` | `map.png`, `grid.png`, `sweep.png`, `blip.png`, `pulse.png`, `panel.png` and the four `button_*.png` |
| Both | `logo_yr.png`, and for RA2 mode `logo_ra2.png`: the game logo over that style's menu, at any size. Without one, the logo built into the game shows |

The built-in pictures are in `src/render/modern_menu/` and `src/render/radar_menu/`;
start from a copy of them.

* A picture must have the size the style's layout measures it at: `frame.png` and
  `frame_grid.png` the `[Frame] Size=`, `panel.png` the `[Panel] ArtWidth=` (at any
  height), a button the `[Buttons] ArtHeight=` (at any width). Without a `menu.ini` of
  your own those are the built-in pictures' sizes. Radar's `grid.png`, `sweep.png`,
  `blip.png` and `pulse.png` keep the built-in sizes, and its `map.png` covers the
  window at any size.
* A picture of another size, one that does not decode, or one over the client art
  limits (4096 pixels a side) is skipped with a line in the game log naming the file,
  and the next source is used. A mistake never stops the menu.
* While the menu shows, the game looks at the folder again about once a second: a
  saved picture or `menu.ini` shows without a restart.

Battle TV keeps the built-in logo, and Classic is never restyled.

### Where the layout comes from

Modern's and Radar's layout is data, not code: two INI files built into the game,
[`menu_modern.ini`](../src/ui/main_menu_shell/menu_modern.ini) and
[`menu_radar.ini`](../src/ui/main_menu_shell/menu_radar.ini), which
`ui::main_menu_shell::style_spec` reads. Radar's file is written over Modern's, so it
holds only what differs: a narrower panel in the window's middle, shorter buttons and a
centred logo.

| Section | Keys |
| --- | --- |
| `[Style]` | `Design` (the window size the lengths are written for), `Reveal` (the logo and panel between rest and the menu), `Battle` (the battle behind the style's menus; see [A style's own battle](#a-styles-own-battle)) |
| `[Frame]` | `Size`, `Slice` (left, top, right, bottom), `Band`, `Plate`, `Grid`, `Bar`, `Stripes`, `Show` (`yes` or `no`), `Fade` (out over a page in its own layout, and back in) |
| `[ScanLights]` | `Count` (0 for none), `Period` (one round), `Length` (a share of the window's side), `Color` |
| `[BarChase]` | `Period` (one run), `Segments`, `Trail` |
| `[Panel]` | `Hold` (`Left`, `Middle` or `Right`), `X` and `Y` (how far it stands from where its hold puts it, right and down; a minus sign for left or up), `Enter` (`Slide` or `Unfold`), `PageTime` (a newly opened page's panel coming in), `Width`, `MaxWidth` (a share of the window, `46%`), `Margin`, `Pad`, `ArtWidth`, `Slice`, `Heading`, `Column` |
| `[Buttons]` | `RowHeight`, `Gap`, `ArtHeight` |
| `[Logo]` | `Hold` (`OverPanel` or `Centre`), `X` and `Y` (an offset, as the panel's), `Room`, `Gap`, `Widen`, `MaxWidth`, `Rest` (how far down the window it rests while the menu is hidden), `Glide` (settling on a new place) |
| `[Text]` | `LineHeight`, and the colours `Caption`, `Disabled`, `Status`, `Heading` |
| `[Radar]` | For a style that starts from Radar. `Turn` (one turn of the sweep), `Blips` (each `x,y` on the radar's 1920x1080 canvas, spaces between them, 32 at most), `BlipSize`, `PulseSize`, `BlipFade`, `Pulse`, `BlipRest`, how bright the `Map`, the `Grid` and the `Sweep` are drawn (`85%`), and for a `sweep.png` of your own the bearings `Edge` and `Peak` (degrees, 0 up, clockwise) of its sharp side and its brightest ray |

Times are milliseconds, at least 1. A colour is red, green and blue, each 0 to 255:
`Heading=255,214,64`.

Lengths under `[Panel]`, `[Buttons]`, `[Logo]` and `[Text]` are pixels of the design
window and scale with the player's window; the rest are pixels of the picture they
describe. Capitals don't count in sections and keys. A value a key does not take (a
word for a number, a negative length, a share over 100%) keeps the value under it and
is reported; a mistake never stops the menu. The menu shows the first mistake in a
line at its top left, a wrong picture size too, and the game log has them all. Fix the
file and save it: the line goes when nothing is wrong.

### Your own layout

Put a `menu.ini` in the style's folder, beside its pictures, and write only what you
change. It is read over the built-in file, so every key you leave out keeps its value.
The selected mod's `menu.ini` is used, or else the one in the settings folder; the two
are not mixed.

```ini
; menus/Modern/menu.ini: Modern with a narrower panel in the middle of the window
[Panel]
Hold=Middle
Width=300

[Logo]
Hold=Centre
MaxWidth=60%
```

A picture of another size goes with its numbers: a 2000x1100 `frame.png` needs
`[Frame] Size=2000,1100` and its own `Slice=`, `Band=`, `Plate=`, `Grid=` and `Bar=`.
A file over 64 KB is skipped.

### A style of your own

A folder under `menus/` with a name of your own and a `menu.ini` is a new style. It
shows in Options, Experimental, **Menu Style**, under the built-in styles.

```ini
; menus/Steel/menu.ini
[Style]
Base=Modern
Name=Blue steel
```

| Key in `[Style]` | Meaning | Left out |
| --- | --- | --- |
| `Base` | The built-in style it starts from: `Modern` or `Radar` | `Modern` |
| `Name` | Its row in Options, up to 48 characters | The folder's name |

Every other key and every picture works as in the sections above: the file is read over
the base style's built-in layout, and a picture the folder lacks is the base style's.
[`docs/examples/menus/Steel`](examples/menus/Steel/menu.ini) is a sample to copy.

* The folder's name is letters, digits, spaces, `-` and `_`, up to 32 characters, and
  not a built-in style's name. Other folders are not listed.
* The game lists the selected mod's styles and those in the settings folder; of two
  with one name, the mod's is used. At most 32 are listed.
* The pick is saved as two keys, so that a game without the style still shows its
  base:

  ```ini
  [VERA]
  MenuStyle=Modern
  MenuStylePack=Steel
  ```

  A pack whose folder is gone (its mod is not selected) draws as its base style and
  keeps its row in the list under its folder's name.

### Edit a style in the game

On the Modern or Radar main menu, with the menu showing, press **F2**. A line at the
top left says the edit is on.

1. Drag the menu panel or the logo with the left mouse button. It follows the cursor.
   When you let the panel go it holds to the third of the window you left it in (left,
   middle or right), so it keeps its place in a window of another size.
2. Press **Enter** to save. **R** puts both back where the built-in style has them, and
   **Esc**, or F2 again, ends without saving.

While the edit is on, the mouse only moves parts and the menu's buttons take no input.

Enter writes `[Panel] Hold=`, `X=`, `Y=` and `[Logo] X=`, `Y=` into the style's
`menu.ini` and leaves every other line of the file as it was. It writes to the
`menu.ini` the game is using for the style: a mod's own if the selected mod has one,
else one in the settings folder beside `VERA.INI`, which it makes if there is none.
The menu shows where it saved. Other numbers (sizes, slice lines, times, colours) are
not dragged: write them in the file, which the game reloads as you save it.

### A style's own battle

A style can say which battle plays behind its menus:

```ini
[Style]
Battle=Invasion
```

`Battle=` takes what `[VERA] MenuDemoMap=` takes: `Frontline`, `Invasion`, `Random`, a
campaign mission such as `ALL5`, or several with commas between them, played in turn.
It also takes a map of your own, written `Map:` and the file's name:

```ini
[Style]
Battle=Map:steel-battle.map
```

The game finds that file as it finds any map: in the selected mod's folder or in the
player's Maps folder, not in the style's folder. It plays the way Frontline does, under
no campaign. The name may not hold a folder, and it ends in `.map`, `.mpr` or `.yrm`.

The player's own pick under **Battle Behind Menus** wins. The style's battle plays when
they picked none, and Frontline when neither names one. Radar draws no battle, so the
key does nothing in a style that starts from it.

### A module for your style

A style can carry a small program, `menu.wasm`, in its folder beside `menu.ini`. It is
a client module, the kind a mod's `ui.wasm` is ([Wasm modules](wasm-modules/guide.md)),
written with the same SDK in Rust or TypeScript and run in the same sandbox: it has no
files, no network and no clock, and a limit on how much it may compute each frame. The
game calls it once for every frame the menu draws.

```
menus/
  Steel/
    menu.ini
    menu.wasm
    badge.png
```

On the menu a module can:

| Do | With |
| --- | --- |
| Add texts, pictures and buttons of its own | `Ui::create_with(NodeKind::Text, ...)`, `Image`, `Button`; `set_label`, `set_art` |
| Place them | `Hold` (0 top left to 8 bottom right, 4 the middle), `X`, `Y`, `Width`, `Height`, in pixels of the style's design window |
| Hear of a click on one of its buttons | the `Click` event |
| Move the style's panel and logo, for motion the keys above don't have | `Ui::find("Panel")` or `"Logo"`, then `X` and `Y`: how far it stands from where the style puts it |
| Show and hide its parts | `set_visible` |
| Keep a few bytes between runs | `Storage` |
| Write a line to the game log | `client::log` |

A picture is a PNG in the style's folder, named without a path (`badge.png`). A button
is drawn in the style's own button pictures. A module holds at most 64 parts and 16
pictures.

What belongs to a match is not there on the menu: reading units, sending orders or
messages, the camera, sounds and hotkeys answer "not found", "refused" or "unsupported".
A module made for a match therefore loads on the menu and simply finds nothing. A menu
module cannot press the menu's own buttons or open a page.

[`sdk/examples/menu-swap`](../sdk/examples/menu-swap/src/lib.rs) is a sample: a line of
text, a button that glides the panel to the other side of the window and remembers the
side, and a logo that bobs. Build it and copy the result into a style's folder:

```sh
cd sdk/examples/menu-swap
cargo build --release
cp target/wasm32-unknown-unknown/release/menu_swap.wasm "<a style's folder>/menu.wasm"
```

* The module loads with the style and again whenever its file is saved, like `menu.ini`.
* A module that cannot be loaded, or that crashes or runs past its limit, is switched
  off. The menu shows a line saying so and carries on without it.
* While Edit Style is on, what the module does to the panel and the logo waits.
* A `menu.wasm` over 8 MB is skipped.

### In the browser

The browser game reads styles only from the mod it plays: put the folder at
`menus/<Style>/` inside the mod's files (`import_mod_file(mod, "menus/Steel/menu.ini",
bytes)` and so on, then `set_mod(mod)` before Start). The style then appears under
Options with its name, and its pictures, layout and `menu.wasm` work as on the
desktop.

### Check a style without starting the game

`asset menu-check <folder>` reads a style's folder the way the game does and prints what
is wrong with it: a key of `menu.ini` that takes no such value, a picture of the wrong
size or one that is no PNG, a file no style reads, a folder name the game would not
list, and a layout whose buttons do not fit their panel. It needs no game files.

```sh
asset menu-check "Mods/My Mod/menus/Steel"
```

It prints one JSON object. `ok` is `true` when the folder is sound and `problems` lists
what is not; the tool exits with an error code when there are any, so a mod's build
script can stop on it.

## The battle behind the menu

`[VERA] MenuDemoMap=` picks what plays behind the menus (docs/menu-demo.md). Options
shows it as **Battle Behind Menus**: Random battle, or any mission of the
campaign list (`[Battles]`); left empty, it is the Allied campaign's first mission.
Battle TV shows it in its television, Modern across the window, and
Classic not at all.

## Residuals

* The lower strip stretches with the spread area rather than being sliced.
