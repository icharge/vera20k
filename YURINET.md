# VERA20k for YuriNET

This fork carries a few changes for [YuriNET](https://github.com/icharge), the community
service whose lobby server speaks VERA's [lobby protocol v4](docs/lobby-protocol.md). Everything
here is layered on top of the official VERA20k; nothing changes how the game plays against
the official lobby, and every YuriNET feature is off or invisible with retail settings.

## Branches

| Branch | What it is |
| --- | --- |
| `main` | The official VERA20k, unchanged. It only ever fast-forwards to `upstream/main`. |
| `yurinet/main` | YuriNET's integration branch: `main` plus the YuriNET feature branches merged in. YuriNET builds come from here. |
| `yurinet/<feature>` | One YuriNET feature, branched from `main` and merged into `yurinet/main`. |
| `fix/<topic>`, `feature/<topic>` | A change meant for everyone, branched from `main` and offered upstream as a pull request. |

Remotes: `upstream` (and its alias `github.com`) is the official repository (YuriPlanet/vera20k),
`origin` is the fork (icharge/vera20k). The fork's `origin/main` is not kept current: branch from
`main` after fast-forwarding it to `upstream/main`, never from `origin/main`.

### Workflow

```sh
# Follow the official VERA20k
git fetch upstream
git switch main && git merge --ff-only upstream/main

# A YuriNET feature
git switch -c yurinet/my-feature main
# ...commit...
git switch yurinet/main && git merge --no-ff yurinet/my-feature

# Bring yurinet/main up to date with the official VERA20k
git switch yurinet/main && git merge main

# A fix for everyone: branch from main, open a pull request against upstream
git switch -c fix/my-fix main
```

Keep YuriNET-only changes small and in their own files where possible, so merging
`main` into `yurinet/main` stays painless, and keep this file as the list of them.

Rules for anyone (person or agent) working on this fork:

* **Commit locally, never push.** The maintainer reviews and pushes every branch and opens
  every upstream pull request themselves.
* **Pick the branch by who the change is for.** Only YuriNET needs it (talks to the YuriNET
  server, YuriNET's look or behaviour): `yurinet/<feature>`. Every VERA player would want it:
  `feature/<topic>` or `fix/<topic>` from `main`, written to the upstream contract in
  [AGENTS.md](AGENTS.md) so it can go upstream as is. A generic change YuriNET needs before
  upstream takes it can also be merged into `yurinet/main`.
* **Use a worktree.** The main checkout is often on someone else's branch; don't switch it.
  YuriNET work happens in its own worktree (`git worktree add <dir> yurinet/<feature>`); the
  YuriNET launcher's online tests read the one at `F:/build/vera20k-yurinet`.
* **Keep two builds: `fast` and `release`.** `fast` is for playing and captures, `release`
  is the production build (and the relay). Build through `python -m tools.cargo_run` with
  `CARGO_TARGET_DIR` unset, so every worktree's cache sits in one place, the main checkout's
  `target/owned-worktrees/`. Don't keep `debug` (a test run makes it; delete it when the
  tests are done), wasm target caches (`target/wasm-dist` is what the browser needs), feature
  variants, labelled builds or numbered `.exe` copies after their work is done. Clean up by
  the runner (`python -m tools.cargo_run --trim-cache`) where it can.
* **Link, don't copy.** Where a second place needs the same build, game folder or
  dependencies, link it: a junction for a folder (`cmd /c mklink /J <link> <folder>`), a hard
  link for a file (`New-Item -ItemType HardLink`). The online tests' `host-game` and
  `guest-game` in `F:/build/vera-e2e` are junctions to `watch-game`.
* **Log every feature here**, in the same change: what it does, the setting or flag that
  controls it, and its branch and commits. Mark it merged into `yurinet/main` or not, and its
  upstream status. Server, launcher and admin-console features are logged in `FEATURES.md` in
  the YuriNET repository instead.
* **Test it for real.** Unit tests are not enough: a feature is done when it has run in the
  game. Anything that touches online play also passes the YuriNET launcher's end-to-end suite
  (`pnpm e2e:online` in the YuriNET repository: 10 cases, about 25 minutes, both engines,
  native and browser builds against a real server and relay; `--only <ids>` for a subset,
  `--storage sqlite|postgres|mysql` for the server's storage). Point it at your builds with
  `VERA_DIR`, `VERA_EXE` and `VERA_RELAY_EXE`.
* **Build web and desktop alike.** A browser game and a desktop game play together only when
  both come from the same commit with the same features (see below).

## YuriNET features

Every change this fork carries or has carried, newest first within each group. "Upstream"
compares it with the official VERA20k (`upstream/main`, checked 2026-11-30 at 69f2ed1be).

### In YuriNET builds (`yurinet/main`)

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Browser game fills the window | The browser build's canvas follows the browser window (resizes, full screen, leaving full screen) instead of staying at the size it opened at (1024x768, or 800x600 from a saved shell size). The menus scale to the window with their shape kept, the match view grows with it, and clicks land where the cursor is. Only `tools/wasm/index.html` changes: winit writes the launch size onto the canvas as inline styles, and the page's stylesheet now overrides them. | None | `fix/web-canvas-fills-window` b5878c231 (from `main`'s ancestor f0e5a0ebb, applies to current `main` as is), merged into `yurinet/main` | Not there: upstream's browser build stays at its launch size. Generic: a candidate for an upstream PR (not offered yet). |
| Lobby operator icon | VERA's online lobby list draws only rank badges beside names. A chat-lobby operator without a badge (YuriNET's lobby bot, YuriBOT, and the Quick Match matchbot) now shows the retail list's operator icon, `woloper.pcx` (a lightning bolt), in the badge's place. | None: it shows for any operator the lobby marks (member flags bit 0). | `yurinet/operator-icon` e09217379, merged b19ee1478 | Not there: an operator without a rank badge shows nothing. YuriNET-only for now; could be offered upstream. |
| This file and the README link | Branch rules, feature list, how to point the game at YuriNET and build web and desktop alike. | None | `yurinet/main` e7a98cb49, 3b9cb13c3, b24535e8b | Fork-only. |

### Built, not merged into `yurinet/main` yet

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Menu styles | Three looks for the front end. **Classic**: the retail 800x600 shell, no battle. **Battle TV**: the button column at the window's right edge, the movie frame spread over the rest of a wide window, the battle inside the RA2TS movie's television (the bezel's black border kept). **Modern**: YuriNET's own Modern art over the battle (see Modern menu look). The traditional pages always take a wide window's whole width in Battle TV and Modern, as upstream's Widescreen Menus lays them out. (Classic widescreen was removed; a saved `Widescreen` reads as Battle TV.) Applies at once. See `docs/menu-styles.md`. | `[VERA] MenuStyle=Classic\|BattleTv\|Modern` (Options › Experimental › **Menu Style**; not in the in-game menu). Default Classic. | `yurinet/menu-styles` ac311f0b8, 86c933508, 29be20388, 02a4b806e, a2ccb0052, 448c119c6 | None: upstream draws only the retail shell. |
| TV picture | What lies over the battle in Modern's television: the battle alone, faint scanlines, or scanlines and a light red radar grid. | `[VERA] ModernTvPicture=Clear\|Crt\|CrtGrid` (Options › Experimental › **TV Picture**). Default CrtGrid. | `yurinet/menu-styles` a2ccb0052, 448c119c6 | None. |
| Battle behind the menus | A real mission (or a random battle between computer armies, replaced every 12 minutes) plays behind the menus: the world runs at normal pace, takes no input, draws no trigger text or timers, never scrolls, plays its sounds at half volume, reloads itself when lost, unloads when a real match starts and loads again back at the main menu. Other shell pages show it through a 78% page surface. See `docs/menu-demo.md`. | `[VERA] MenuDemoMap=Allied\|Soviet\|BootCamp\|<[Battles] record>\|Random\|Off` (Options › Experimental › **Battle Behind Menus**). Empty or Off: Allied mission 1 behind Classic widescreen and Modern; Classic never plays one. | `yurinet/menu-styles` 98d61826d … 89d8186cd (rebased from `feature/main-menu-demo-map`) | None: upstream plays the RA2TS movie behind the menu, like gamemd. |
| Frontline menu battle | VERA's own battle for behind the menus, in the spirit of Generals' staged menu battle: a small temperate map built into the game from retail tiles and units, with Allied, Soviet and Yuri outposts and armies already fighting over the crossing between them on the first frame; waves come out of each side's factory and barracks, a slow camera tours the bases, and day turns to dusk, night and dawn. Equal reinforcement waves (armour, infantry, heavy units, Harriers and Kirovs) arrive from both edges, hold the crossing, then fall back off screen, so the fight swings back and forth; the map starts over about every ten minutes. It becomes the default battle (an empty `MenuDemoMap` now plays Frontline instead of Allied mission 1). A second battle, Invasion, has Soviet columns and Conscript paradrops assault an American city to Hell March 2 (`MenuDemoMap=Invasion`). `python -m tools.menu_maps` writes both maps; docs/menu-demo.md, "Frontline" and "Invasion". The menu draws mission-camera pans eased so they glide. The branch also fixes the battle behind the menus: a crash when resizing the window with the Options zoom on, the battle spilling above and below a tall window's page, the blue tint and dark band over it, the campaign save the demo wrote, and the dark wait at startup (the battle now loads under the splash). | `[VERA] MenuDemoMap=Frontline` (or empty), `Invasion`, or a list played in turn such as `Frontline,Invasion,ALL5` (Options, Battle Behind Menus, first rows) | `yurinet/menu-battle-map` (from `yurinet/menu-styles`), not merged into `yurinet/main`; YuriNET only for now | Not there. YuriNET-only for now. |
| Modern menu look | Restyles the **Modern** menu style with YuriNET's Modern art set: the battle fills the window inside a steel and red HUD frame (a psi plate at its bottom left), the game logo stands over the menu panel at the right, headed with the page's name, its buttons glossy red with capital captions and the version under it in yellow. The panel slides in on the first input and hides when idle as before. Single Player and Movies & Credits use the same panel; Skirmish, Options and the online pages get the frame. The art is resampled to the window's size, so it stays smooth at any size and shape; `tools/modern_menu_art.py` cuts the source art for the game. docs/menu-styles.md, "Modern". | `[VERA] MenuStyle=Modern` | `claude/project-thread-5s2r4e` (from `yurinet/menu-battle-map`) | Not there. YuriNET-only for now. |
| Radar menu style | A fifth **Menu Style**, **Radar**: Modern's menu panel, buttons, logo animation and hide timer over an animated radar instead of a battle. A neon red map covers the window under radar rings, spokes, ticks and bearings; the sweep turns, blips flash as it passes them and pulse rings ripple out. The game logo (each edition's own, from the install, as Modern) sits at the radar's middle; when the menu comes in, a narrower panel slides into the middle and the logo rises above it. No frame, no battle and no movie. Art: Charge's radar set (neon terrain map and redrawn radar layers), cut for the game by `tools/radar_menu_art.py` into `src/render/radar_menu/`; the reference wallpaper and its logos are not in the repo. docs/menu-styles.md, "Radar". | `[VERA] MenuStyle=Radar` (Options › Experimental › **Menu Style**) | `claude/project-thread-gt7owv` (from `claude/project-thread-5s2r4e`) | Not there. YuriNET-only for now. |
| RA2 Mode menu battle | In RA2 Mode no battle played behind the menus: Frontline and Invasion use Yuri's Revenge units. **Heartland** is a battle made only from Red Alert 2's tiles, buildings and units: an Allied base (Prism towers, pillboxes, Patriots) and a Soviet base (Tesla coils, sentry guns, flak cannons) facing each other across farmland, armies already fighting between them. Both houses hunt; waves (armour, infantry, heavy units, Harriers, Black Eagles, Kirovs) arrive from off screen behind each base; each base gets a guard every minute; buildings repair themselves and power plants keep the defences firing. The watching house is allied to nobody, so EVA stays quiet; no trigger text or timers, no edge scrolling, and the camera stays on the field. `python -m tools.menu_maps heartland` writes the map; docs/menu-demo.md, "Heartland". | None: in RA2 Mode, `MenuDemoMap=Frontline` (or empty) and `Invasion` play Heartland. | `claude/project-thread-2c0unr` (from `claude/project-thread-5s2r4e`) | Not there. YuriNET-only for now. |
| Combined menu branch | Every menu branch in one place, for testing together and as the base of the Menu SDK (style packs: a folder of pictures and a `menu.ini` in place of a hard-coded style). Merges Modern with the Classic widescreen removal and the embedded HD logos (`claude/project-thread-5s2r4e` 0599ac2d4), Radar (`claude/project-thread-gt7owv` c2d886349), the RA2 Mode battle (`claude/project-thread-2c0unr` 7db17054f) and Battle TV's tall-window television (`yurinet/menu-battle-map` 6f9406820). The styles are Classic, Battle TV, Modern and Radar. One change of its own: the traditional pages (Skirmish, Options, online) take a wide window's whole width under Radar too, as under Battle TV and Modern, so no style but Classic leaves black at the sides. Checked in a 1600x900 window on 2026-12-02: each style's main menu, Options under Radar, and Heartland with the Red Alert 2 logo in RA2 Mode. | None of its own. | `claude/project-thread-81meev` (from `yurinet/main` 0a5775ea3), local only: not merged into `yurinet/main` and not pushed | Not there. YuriNET-only for now. |
| Menu style pictures (Menu SDK, step 1) | A mod, or a player without one, replaces any picture of the Modern and Radar styles with a PNG of the same name and size in `menus/<Style>/`: the selected mod's folder first, then the settings folder beside `VERA.INI`, then the picture built into the game, file by file. A picture of the wrong size or one that does not decode is skipped with a log line. Radar's `map.png` may be any size. Presentation only; not in the rules digest. docs/menu-styles.md, "Your own pictures". The logo, a `menu.ini` for layout and animations, and styles of a mod's own name come in later steps. | None: the folder is enough. | `claude/project-thread-81meev` 203470f50 (local only) | Not there. YuriNET-only for now. |
| Menu style layout as data (Menu SDK, step 2a) | Modern's and Radar's layout (where the panel, buttons and logo sit, the pictures' slice lines) is read from two INI files built into the game, `src/ui/main_menu_shell/menu_modern.ini` and `menu_radar.ini` (written over Modern's), in place of constants and `if Radar` branches. Nothing looks different: the files give the rectangles the constants gave (checked in 120 window cases, then in the game). A pack's own `menu.ini` is not read yet. docs/menu-styles.md, "Where the layout comes from". | None. | `claude/project-thread-81meev` 8dc716b98 (local only) | Not there. YuriNET-only for now. |
| Menu style's own layout and live reload (Menu SDK, step 2b) | A `menu.ini` in a style's `menus/<Style>/` folder is read over the built-in layout (the selected mod's, or else the player's): a pack moves the panel to the middle, changes its width, the buttons' rows or the logo's place, and gives the slice lines and size of its own pictures, which may then differ from the built-in ones. While the menu shows, the folder is looked at again about once a second, so a saved picture or `menu.ini` shows without a restart. A value a key does not take is logged and the rest of the file holds. docs/menu-styles.md, "Your own layout". A pack's own `logo_yr.png` or `logo_ra2.png` stands in for the built-in logo over Modern and Radar, at any size. Not yet: animations as keys, a pack of a mod's own name, problems shown on screen. | None: the file is enough. | `claude/project-thread-81meev` 98029df7a, c993730e9 (local only) | Not there. YuriNET-only for now. |
| Menu style motion as data (Menu SDK, step 3) | The Modern and Radar menus' motion and colours are keys of the style's `menu.ini`, built-in and a pack's own: the reveal time, whether the frame is drawn and how fast it fades, the panel sliding in or unfolding, the scan lights (how many, how fast, how long, what colour), the bar chase, where the logo rests and how fast it settles, and the text colours. Radar is now Modern with `[Frame] Show=no`, `[Panel] Enter=Unfold` and a few numbers; the renderer no longer asks which style it is for any of these. Nothing looks different with the built-in files. docs/menu-styles.md, "Where the layout comes from". | None: the file is enough. | `claude/project-thread-81meev` 74a5dc45f (local only) | Not there. YuriNET-only for now. |
| Menu styles of a mod's own (Menu SDK, named styles) | A folder under `menus/` with a name of its own and a `menu.ini` is a new menu style, listed in Options › Experimental › **Menu Style** under the built-in ones by its `[Style] Name=`. `[Style] Base=Modern\|Radar` picks the built-in style it starts from; its file and pictures are read over that style's. The selected mod's styles and the settings folder's are listed (32 at most). A name that could be a path is refused where it is read. `docs/examples/menus/Steel` is a sample. docs/menu-styles.md, "A style of your own". | `[VERA] MenuStylePack=<folder>` beside `MenuStyle=<base>`, so a game without the pack shows the base style. | `claude/project-thread-81meev` 16c804fe2, 063fc2d16 (local only) | Not there. YuriNET-only for now. |
| Menu style mistakes on screen, Radar's scene as keys | A key of a style's `menu.ini` that could not be used, or a picture of the wrong size, shows as a line at the top left of the Modern and Radar menus (the first, with how many more the log has) until the folder is fixed. Radar's sweep time, blips, their sizes and times and each layer's brightness are `[Radar]` keys. docs/menu-styles.md. | None. | `claude/project-thread-81meev` a0c3a4035 (local only) | Not there. YuriNET-only for now. |
| `asset menu-check` | Checks a menu style's folder the way the game reads it, without the game or its files: `menu.ini`, each picture's size, the folder's name and that the buttons fit their panel. Prints a JSON report and exits with an error code when something is wrong. docs/menu-styles.md, "Check a style without starting the game". | None. | `claude/project-thread-81meev` 6c3185582 (local only) | Not there. YuriNET-only for now. |
| Modern menu in the browser build | The Modern menu read the desktop clock on every input and frame, which stops the browser build at start ("time not implemented on this platform") in every menu style. It now uses the client's own clock. Checked in Chrome 157: the game starts and Modern draws over its battle. | None. | `claude/project-thread-81meev` 6c3185582 (local only) | Not there: upstream has no Modern menu. |
| Edit Style | On the Modern or Radar main menu, F2 lets the player drag the menu panel and the logo; Enter saves where they stand to the style's `menu.ini` (`[Panel] Hold=`, `X=`, `Y=`, `[Logo] X=`, `Y=`), R resets, Esc ends without saving. A panel holds to the third of the window it is left in. docs/menu-styles.md, "Edit a style in the game". | None: F2 on the menu. | `claude/project-thread-81meev` ac035471c (local only) | Not there. YuriNET-only for now. |
| Menu style modules (`menu.wasm`) | A menu style can carry a Wasm client module, the kind a mod's `ui.wasm` is, written with the same SDK and run in the same sandbox. On the Modern and Radar menus it adds texts, pictures and buttons of its own, hears clicks on its buttons, moves the style's panel and logo each frame, keeps bytes in storage and logs. Calls that need a match answer NotFound, Refused or Unsupported, so a match module does not fault there. Works in the browser build from a mod's `menus/<Style>/` folder (checked in Chrome on 2026-12-02). A module that fails to load or faults is switched off with a line on the menu. `sdk/examples/menu-swap` is a sample. docs/menu-styles.md, "A module for your style". | None: the file in the style's folder is enough. | `claude/project-thread-81meev` 804482b6f, 1d6e975c3 (local only) | Not there: upstream's client modules run in a match only. |
| A menu style's own battle | `[Style] Battle=` in a style's `menu.ini` names the battle behind its menus, as `MenuDemoMap=` writes one, and `Map:<file>` plays a map of the mod's or the player's own (found in the mod's folder or the Maps folder). `MenuDemoMap=Map:<file>` works for the player too. The player's own pick wins; the style's plays when they picked none. docs/menu-styles.md, "A style's own battle". | `[Style] Battle=` in `menu.ini`; `[VERA] MenuDemoMap=Map:<file>` | `claude/project-thread-81meev` 0c72c7c3f (local only) | Not there. YuriNET-only for now. |
| Style names Vanilla and Steel | The built-in styles Classic and Modern are now **Vanilla** and **Steel**, in Options and in `[VERA] MenuStyle=`; `Classic` and `Modern` still read as before, and `[Style] Base=Modern` as `Base=Steel`. Steel's pictures folder is `menus/Steel/` (one named `menus/Modern/` needs renaming), and the sample style moved to `docs/examples/menus/Blue`. docs/menu-styles.md. | `[VERA] MenuStyle=Vanilla\|BattleTv\|Steel\|Radar` | `claude/project-thread-81meev` (local only) | Not there. |
| Planned: YuriNET server mod | Not built. A layer the YuriNET launcher keeps up to date and the game loads between the original game and at most one player mod, first of all to carry YuriNET's menu style. Decided by Charge on 2026-12-02: offline play uses the last copy, files come only from the server and are checked by hash, and the launcher stores it in its own folder. Open: whose menu wins, the server's or the player's mod's, and whether it may change the game itself. | - | - | - |
| Menu demo and NPatch in saved settings | The settings list a profile saves includes the battle setting and NPatch. | None | `yurinet/menu-styles` 367734ce5 | Not there (the setting doesn't exist upstream). |
| Audio output device | The game's music and sound follow the system's default output: picking other speakers or headphones in Windows moves them within a second, as a lost device already did. Options › Audio Options has an **Output Device** list above the volume sliders: its first row, "<device> (Default)", follows the default; the rows under it pin one device (Windows' full names in the list). An unplugged pick plays on the default until it is back. A move keeps the song playing and cuts sounds playing at that moment. Not in the browser build. Generic (no YuriNET code). | `[VERA] AudioOutput=` (blank: the default row). | `claude/vera20k-audio-output-settings-023a55` 37ed00e8b, 6c5349136 (from `main` 69f2ed1be) | Not there: upstream reopens only when the device goes away and offers no device list. **Offered** as PR #5416 (2026-11-30), pushed as `claude/project-thread-qwfbtx` on the fork. |
| Focus the window on start | The game window is shown and focused when it opens, so a launch from the YuriNET launcher, a console or an editor comes to the front. | None | `yurinet/menu-styles` 4b604a520, 9a019b090 | Not there. Generic: a candidate for an upstream PR. |

`feature/generals-menu` (8cb99c24e, worktree under `.codex`) is the same battle-behind-menus work
kept as a generic branch from a newer `main`, with a few later fixes (an installed game's logo over
the battle, a static logo on Single Player, isolated battlefield audio, recovery from a failed demo
load, readable panels). It was archived on 2026-12-02: its last commit is the tag `archive/generals-menu`, the branch and its
worktree are gone, and the atmospheric lighting work left uncommitted in that worktree is the branch
`archive/codex-atmospheric-lighting` (d0de9a87a). Both are local only, not on any remote.
`feature/main-menu-demo-map` is its first version and is superseded by both.

### Menu SDK: what goes public

Decided by Charge on 2026-12-02. Upstream (`YuriPlanet/vera20k`) gets, as pull requests from `upstream/main`, each merged before the next: the battle behind the menus with the Frontline map; the menu engine (Vanilla and Battle TV built in, Steel and Radar as bases), picked by `VERA.INI` keys or a mod; and the SDK (`menu.ini`, live reload, the mistakes line, Edit Style, `asset menu-check`, `menu.wasm` support, a style's own battle, docs/menu-styles.md) with example styles and the `menu-swap` sample module. YuriNET keeps: its own style mods (the Steel and Radar looks), the Options › Experimental › Menus page, its own custom `menu.wasm` modules, this file and the server mod. Pictures go public only if Charge made them and is free to give them; none cut from EA's art. No branch or pull request made yet.

### Offered upstream

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Thai language | Thai interface text (`vera20k.th.ini`) and Thai movie subtitles. | Options › Language | `i18n/th-lang` a64048ecb … a3d5955f8 | **Merged** as PR #4335 (2026-11-12). The branch is kept only as history. |
| String Keys developer option | Options › Developer › **Show String Keys** shows every label as its string-table key; Ctrl+Alt+K swaps keys and texts in place; language files in the settings folder or `src/i18n` reload within a second while it is on. | `[VERA] ShowStringKeys=` | `feature/i18n-devtool` cd1fdbfbd, 256d691ab | **Merged** as PR #4090 (2026-11-08). |

### Built, not offered or merged anywhere

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Replay upload after a lobby match | After a lobby match's finish is acknowledged, the game uploads the replay to `POST /v1/matches/{id}/replay` with its bearer (up to four attempts, at most 16 MiB). Only the online match's own replay can go up. The YuriNET server already accepts these uploads. | None | `feat/lobby-replay-upload` c31c1e799, befeb3716 (based on the Thai branch; 2,795 commits behind `main`) | Not in upstream's lobby protocol. A protocol addition: it needs a `docs/lobby-protocol.md` change if offered upstream, or a rebase onto `main` as `yurinet/replay-upload`. |
| Random map Save As | Save a generated random map as a Yuri's Revenge map file from the random map dialog, keeping the generated data on reload. | None | `feature/random-map-save-as` 348e132ef … 2f09c73a9 (2,838 behind) | Upstream has since added its own **Save Map** button to the random map page; check it before reviving this branch. |
| Random map WASM package | `vera20k-rmg-wasm` 0.2.0: VERA's random map generator as a TypeScript/WASM package (used by FA2Web), with the Lunar theater at index 5 and `VERA_URBAN_RULES` exported. | None | `feature/random-map-wasm-package` 98cc18540 … 049d3c1c3 (2,553 behind) | No package upstream, and upstream's generator has no Lunar theater. |

## What YuriNET serves without a VERA change

The game reads its lobby from `VERA20K_LOBBY_URL` (an https origin). The YuriNET desktop
launcher sets it to the YuriNET server it signs in to when it starts VERA. Accounts and sign-in,
relay grants, maps, the ladder and leaderboard, friends, clans and mutes shared with WOL players,
YuriBOT and its `/` commands, rank badges, watching matches, Quick Match (paired only with the
same build) and the match log are all served by YuriNET through the standard protocol, so the
official game gets them too. They are listed in `FEATURES.md` in the YuriNET repository.

## Playing web against desktop

A browser (wasm) game and a desktop game play together only when both are built from the same commit
with the same features (docs/Networking.md, "Build check"); otherwise the lobby keeps them apart. Build
the desktop game with the browser package's features:

```sh
cargo build --release --bin vera20k -p vera20k --no-default-features --features wasm-net
python tools/wasm/build.py --network
```
