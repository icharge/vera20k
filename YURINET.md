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
| `yurinet/launch` | The launch build: `yurinet/main` plus the server mods' game files, INI merge, mod stack, browser loading, destroy-anim house colours and the save fixes, without the menu branch. The "YuriNET VERA20K release" workflow (`.github/workflows/yurinet-vera20k-release.yml`) builds it and publishes it to `icharge/yurinet-release` (release `vera20k-v<version>`, and the newest manifests on the rolling `vera20k` release), which the launcher reads through `https://thaira2.com/download/vera20k/<file>`. |
| `yurinet/<feature>` | One YuriNET feature, branched from `main` and merged into `yurinet/main`. |
| `fix/<topic>`, `feature/<topic>` | A change meant for everyone, branched from `main` and offered upstream as a pull request. |

Remotes: `yuriplanet` is the official repository (YuriPlanet/vera20k), `icharge` is the fork
(icharge/vera20k). The fork's `origin/main` is not kept current: branch from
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
| YuriNET server mods (launch build) | The server mod code from `yurinet/server-mod` (04e8f7728) without the menu branch it was built on: the launcher's `VERA20K_SERVER_MOD` folder with its `stack.ini`, each mod for both editions or one (`util::server_mods`); their top-level files load last over the game and the player's mod, and their INIs merge key by key (`util::ini_text_merge`, `AssetManager::apply_server_mods`); Quick Match's changed-files checks look under them; saves keep the art fingerprint without them; the browser page fetches, checks and caches them (`?server-mod=`, `set_server_mods`). Leaves out `[Menu] Style=` (needs the menu styles): a server mod's menu style is ignored until the menus land. docs/server-mod.md. | `VERA20K_SERVER_MOD` | `yurinet/launch` | Not there (YuriNET only, kept private). |
| Gateway from the page (launch build) | The browser build sends game traffic and the built-in lobby through the gateway named by the page's `?gateway=wss://<host>` instead of the compiled `WS_PROXY_URL`, so one wasm serves any YuriNET deployment and a domain change needs no rebuild. The YuriNET launcher passes its own (`VITE_VERA_GATEWAY_URL`). Only `tools/wasm/network.js` and `lobby.js` change (not `src/`), so the build fingerprint and web/desktop cross-play stay as they were. An external launch's own match service still wins for the lobby; anything but a `wss://` origin (`ws://` on loopback) is ignored, and so is a host other than the compiled gateway's, the page's own or YuriNET's (`service.thaira2.com`, `gateway.thaira2.com`), since the lobby's requests carry the player's sign-in token. | page `?gateway=` | `yurinet/web-gateway-param` (from `yurinet/launch` af8d2ae3f) | Not there: upstream bakes the origin at build time. |
| Destroy anims in house colours | `YuriNET.HouseRemap=yes` on a building's art draws its DestroyAnim in its house colours. | art INI `YuriNET.HouseRemap=` | `yurinet/launch` (from `yurinet/destroy-anim-remap` a70e95c80) | Not there. |
| Browser game fills the window | The browser build's canvas follows the browser window (resizes, full screen, leaving full screen) instead of staying at the size it opened at (1024x768, or 800x600 from a saved shell size). The menus scale to the window with their shape kept, the match view grows with it, and clicks land where the cursor is. Only `tools/wasm/index.html` changes: winit writes the launch size onto the canvas as inline styles, and the page's stylesheet now overrides them. | None | `fix/web-canvas-fills-window` b5878c231 (from `main`'s ancestor f0e5a0ebb, applies to current `main` as is), merged into `yurinet/main` | Not there: upstream's browser build stays at its launch size. Generic: a candidate for an upstream PR (not offered yet). |
| Game files from the launcher | The browser page opened with `?game-files=launcher` mounts the game files the YuriNET web launcher (same site) already wrote into the page's private storage folder `vera20k-game-files`, in the layout the page's own import uses, and never shows its folder picker, drop zone or remembered folder. Without `ra2.mix` and `ra2md.mix` there it goes back to the launcher's setup address (`?setup=`, same site only, `/` by default). Without the parameter the page works as before. Only `tools/wasm/host.js` changes, so the network build check (files under `src/`) and web/desktop pairing stay the same. | `?game-files=launcher`, `?setup=` | `yurinet/launch-0.1.1` (from `yurinet/web-gateway-param` 3ffbe1f6b) | Not there. YuriNET only. |
| Lobby operator icon | VERA's online lobby list draws only rank badges beside names. A chat-lobby operator without a badge (YuriNET's lobby bot, YuriBOT, and the Quick Match matchbot) now shows the retail list's operator icon, `woloper.pcx` (a lightning bolt), in the badge's place. | None: it shows for any operator the lobby marks (member flags bit 0). | `yurinet/operator-icon` e09217379, merged b19ee1478 | Not there: an operator without a rank badge shows nothing. YuriNET-only for now; could be offered upstream. |
| This file and the README link | Branch rules, feature list, how to point the game at YuriNET and build web and desktop alike. | None | `yurinet/main` e7a98cb49, 3b9cb13c3, b24535e8b | Fork-only. |

### Built, not merged into `yurinet/main` yet

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Menu styles | Three looks for the front end. **Classic**: the retail 800x600 shell, no battle. **Classic widescreen**: the button column at the window's right edge and the movie frame spread over the rest of a wide window, with a battle in it. **Modern**: Classic widescreen's layout with the battle inside the RA2TS movie's television (the bezel's black border kept). Applies at once. See `docs/menu-styles.md`. | `[VERA] MenuStyle=Classic\|Widescreen\|Modern` (Options › Extensions › **Menu Style**, also on the in-game General page). Default Classic. | `yurinet/menu-styles` ac311f0b8, 86c933508, 29be20388, 02a4b806e, a2ccb0052, 448c119c6 | None: upstream draws only the retail shell. |
| TV picture | What lies over the battle in Modern's television: the battle alone, faint scanlines, or scanlines and a light red radar grid. | `[VERA] ModernTvPicture=Clear\|Crt\|CrtGrid` (Options › Extensions › **TV Picture**). Default CrtGrid. | `yurinet/menu-styles` a2ccb0052, 448c119c6 | None. |
| Battle behind the menus | A real mission (or a random battle between computer armies, replaced every 12 minutes) plays behind the menus: the world runs at normal pace, takes no input, draws no trigger text or timers, never scrolls, plays its sounds at half volume, reloads itself when lost, unloads when a real match starts and loads again back at the main menu. Other shell pages show it through a 78% page surface. See `docs/menu-demo.md`. | `[VERA] MenuDemoMap=Allied\|Soviet\|BootCamp\|<[Battles] record>\|Random\|Off` (Options › **Battle Behind Menus**). Empty or Off: Allied mission 1 behind Classic widescreen and Modern; Classic never plays one. | `yurinet/menu-styles` 98d61826d … 89d8186cd (rebased from `feature/main-menu-demo-map`) | None: upstream plays the RA2TS movie behind the menu, like gamemd. |
| Menu demo and NPatch in saved settings | The settings list a profile saves includes the battle setting and NPatch. | None | `yurinet/menu-styles` 367734ce5 | Not there (the setting doesn't exist upstream). |
| Audio output device | The game's music and sound follow the system's default output: picking other speakers or headphones in Windows moves them within a second, as a lost device already did. Options › Audio Options has an **Output Device** list above the volume sliders: its first row, "<device> (Default)", follows the default; the rows under it pin one device (Windows' full names in the list). An unplugged pick plays on the default until it is back. A move keeps the song playing and cuts sounds playing at that moment. Not in the browser build. Generic (no YuriNET code). | `[VERA] AudioOutput=` (blank: the default row). | `claude/vera20k-audio-output-settings-023a55` 37ed00e8b, 6c5349136 (from `main` 69f2ed1be) | Not there: upstream reopens only when the device goes away and offers no device list. **Offered** as PR #5416 (2026-11-30), pushed as `claude/project-thread-qwfbtx` on the fork. |
| Mod text files | A mod's, a server mod's or the game folder's `strings.ini` changes single labels of the game's string table or VERA's own (`GUI:ExitGame=Exit to YuriNET`); `strings.<tag>.ini` (`strings.th.ini`) only while that language is in use, over `strings.ini`. They win over the CSF and VERA's language files, not over Show String Keys. Read with the string table (`i18n::load_mod_strings` in `loading::init::load_csf`): the game folder's or player mod's through the asset manager without the server mods, then each server mod folder's as a layer on top, so a server mod's label wins over the player mod's in any of its files (Charge, 2026-12-07) (`ini_text_merge` now keeps a `;` after a value and skips a UTF-8 mark). VERA's Mods page leaves out the server mod folders the browser page imports into `Mods` (`mods::installed`). Not compared before a match (`mod_files::uncompared`), not INI additions. docs/en/modding.md "Changing the game's text", docs/server-mod.md "Their text". | Files in the mod or server-mod folder | `yurinet/mod-strings` (from `yurinet/release-0.2.0` 4af455add) 6a3c19f78, f91b75732, and this docs commit; not merged | Not there. Generic apart from the server-mod layering: could be offered upstream. |
| Focus the window on start | The game window is shown and focused when it opens, so a launch from the YuriNET launcher, a console or an editor comes to the front. | None | `yurinet/menu-styles` 4b604a520, 9a019b090 | Not there. Generic: a candidate for an upstream PR. |

`feature/generals-menu` (8cb99c24e, worktree under `.codex`) is the same battle-behind-menus work
kept as a generic branch from a newer `main`, with a few later fixes (an installed game's logo over
the battle, a static logo on Single Player, isolated battlefield audio, recovery from a failed demo
load, readable panels). It is the candidate for an upstream pull request; it has not been offered yet.
`feature/main-menu-demo-map` is its first version and is superseded by both.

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
