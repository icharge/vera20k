# VERA20k for YuriNET

This fork carries a few changes for [YuriNET](https://github.com/icharge), the community
service whose lobby server speaks VERA's [lobby protocol v4](docs/lobby-protocol.md). Everything
here is layered on top of the official VERA20k; nothing changes how the game plays against
the official lobby.

## Branches

| Branch | What it is |
| --- | --- |
| `main` | The official VERA20k, unchanged. It only ever fast-forwards to `upstream/main`. |
| `yurinet/main` | YuriNET's integration branch: `main` plus the YuriNET feature branches merged in. YuriNET builds come from here. |
| `yurinet/<feature>` | One YuriNET feature, branched from `main` and merged into `yurinet/main`. |
| `fix/<topic>`, `feature/<topic>` | A change meant for everyone, branched from `main` and offered upstream as a pull request. |

Remotes: `upstream` is the official repository (YuriPlanet/vera20k), `origin` is the fork.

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

## YuriNET features

Add a row here each time a VERA change for YuriNET lands. Features served by the YuriNET server
(YuriBOT and its commands, rank badges, Quick Match pairing and the rest) need no change here; they are
listed in `FEATURES.md` in the YuriNET repository.

| Feature | What it does | Setting | Branch / commits |
| --- | --- | --- | --- |
| Menu styles | Options gets **Menu Style**: Classic (the retail menu, never a battle behind it), Classic widescreen (the button column at the window's right edge, a battle in the movie frame spread over the rest, no logo movie) and Battle TV (the main menu's own art with the battle playing inside the RA2TS television, the wide TV frame as its mask and its black border kept, with Clear, CRT lines, or CRT lines and a radar grid over the battle) and Modern (Generals' way in: the battle fills the window with the game logo in the middle; the first mouse move, click or key slides in the retail column with a metal border and the lower strip, and the menu hides again after a minute alone). docs/menu-styles.md. | `[VERA] MenuStyle=Classic\|Widescreen\|BattleTv\|Modern`, `BattleTvPicture=Clear\|Crt\|CrtGrid`, `ModernHideMenu=Never\|30\|60` (Options, Extensions) | `yurinet/menu-styles` |
| Battle behind the menus | Builds on the menu demo (`feature/generals-menu`): any campaign mission, or a random battle (computer armies of random sides on a random Battle map, the player watching, a new one every 12 minutes), picked in Options as **Battle Behind Menus**. It shows no trigger text or timers, never scrolls from the pointer or keys, gives way to a real match and loads again back at the main menu. docs/menu-demo.md. | `[VERA] MenuDemoMap=Random\|Allied\|Soviet\|BootCamp\|<mission id>`, empty for Allied mission 1 (Options, Extensions) | `yurinet/menu-styles` |
| Frontline menu battle | VERA's own battle for behind the menus, in the spirit of Generals' staged menu battle: a small temperate map built into the game from retail tiles and units, with Allied, Soviet and Yuri outposts and armies already fighting over the crossing between them on the first frame; waves come out of each side's factory and barracks, a slow camera tours the bases, and day turns to dusk, night and dawn. Equal reinforcement waves (armour, infantry, heavy units, Harriers and Kirovs) arrive from both edges, hold the crossing, then fall back off screen, so the fight swings back and forth; the map starts over about every ten minutes. It becomes the default battle (an empty `MenuDemoMap` now plays Frontline instead of Allied mission 1). A second battle, Invasion, has Soviet columns and Conscript paradrops assault an American city to Hell March 2 (`MenuDemoMap=Invasion`). `python -m tools.menu_maps` writes both maps; docs/menu-demo.md, "Frontline" and "Invasion". The menu draws mission-camera pans eased so they glide. The branch also fixes the battle behind the menus: a crash when resizing the window with the Options zoom on, the battle spilling above and below a tall window's page, the blue tint and dark band over it, the campaign save the demo wrote, and the dark wait at startup (the battle now loads under the splash). | `[VERA] MenuDemoMap=Frontline` (or empty), `Invasion`, or a list played in turn such as `Frontline,Invasion,ALL5` (Options, Battle Behind Menus, first rows) | `yurinet/menu-battle-map` (from `yurinet/menu-styles`), not merged into `yurinet/main`; YuriNET only for now |
| Modern menu look | Restyles the **Modern** menu style with YuriNET's Modern art set: the battle fills the window inside a steel and red HUD frame (a psi plate at its bottom left), a red radar sits at the top left, and the game logo stands over the menu panel at the right, headed with the page's name, its buttons glossy red with capital captions and the version under it in yellow. The panel slides in on the first input and hides when idle as before. Single Player and Movies & Credits use the same panel; Skirmish, Options and the online pages get the frame. The art is resampled to the window's size, so it stays smooth at any size and shape; `tools/modern_menu_art.py` cuts the source art for the game. docs/menu-styles.md, "Modern". | `[VERA] MenuStyle=Modern` | `claude/project-thread-5s2r4e` (from `yurinet/menu-battle-map`) |
| Lobby operator icon | VERA's online lobby list draws only rank badges beside names. A chat-lobby operator without a badge (YuriNET's lobby bot, YuriBOT, and the Quick Match matchbot) now shows the retail list's operator icon, `woloper.pcx` (a lightning bolt), in the badge's place. | None: it shows for any operator the lobby marks (member flags bit 0). | `yurinet/operator-icon`, e09217379 |

## Pointing the game at a YuriNET lobby

The game reads its lobby from `VERA20K_LOBBY_URL` (an https origin). The YuriNET desktop
launcher sets it to the YuriNET server it signs in to when it starts VERA. The lobby, relay
grants, rankings, clans, friends, YuriBOT and its chat commands are all served by YuriNET
through the standard protocol, so they need no changes here.

## Playing web against desktop

A browser (wasm) game and a desktop game play together only when both are built from the same commit
with the same features (docs/Networking.md, "Build check"); otherwise the lobby keeps them apart. Build
the desktop game with the browser package's features:

```sh
cargo build --release --bin vera20k -p vera20k --no-default-features --features wasm-net
python tools/wasm/build.py --network
```
