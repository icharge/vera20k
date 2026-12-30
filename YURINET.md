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

Release 0.4.2 (VERA20K 0.5.5-yurinet-0.4.2, branch `yurinet/release-0.4.2`, 2026-12-31) is 0.4.1 with upstream
`main` fa022f04b3 merged in and client-folder mods in online rooms (table below). `services/relay` has no code
change since 642df74e03, so the relay stays as it is. When released, no online match had been played with a
client-folder mod.

Release 0.4.1 (VERA20K 0.5.5-yurinet-0.4.1, branch `yurinet/release-0.4.1`, 2026-12-30) is 0.4.0 with upstream
`main` 642df74e03 merged in and no new YuriNET feature. Its upstream code lets a player who drops out while
loading return to the match (PR #7267), which needs a relay built from the same commit or later: update the
relay before the game. The Mods page's Check Files is gone upstream (PR #7164), here too; the mod's files
code stays, because lobbies with `mod_code` and mod rooms read it.

0.4.1 is live since 2026-12-30 on Windows, Linux, both Macs and the web, built from 48ae84ccc9 (Windows from
e03be388e1, which changes only the release workflow). The Windows release links VCRUNTIME statically but uses
Windows' own UCRT: upstream's crash reporter defines `_seh_filter_exe`, which clashes with `libucrt.lib` in a
full `crt-static` build (LNK2005).

Before it, as of 2026-12-28, the release line was `yurinet/release-0.4.0` (VERA20K 0.5.4-yurinet-0.4.0, built from
f27f48a5f6 and live that day on Windows, Linux, macOS and the web): upstream
`main` with everything 0.5.3-yurinet-0.3.8 had, the host's mod rules and the mod client modes and
colours below. The dropship loadout, its **Dropships** box in Game Options (upstream PR #7079) and
the in-match chat box are upstream's own code now. Options › Mods › **Get Mods** (PR #7094) stays: it
reads `/v1/mods/catalog` from the lobby in `VERA20K_LOBBY_URL`, where YuriNET gives an empty list,
because the YuriNET Launcher installs mods.

As of 2026-12-15 `yurinet/main` was upstream `main` 8ce351d531 with these merged on top: room
policy, room roster and its countdown, Yuri's Revenge art by default, lobby country flags,
the spectators caption width fix, the in-match chat box (`feature/in-match-chat-box`, on in
YuriNET matches through the lobby's `chat_box`), the call to the front and the host's Start
nudge (`feature/room-start-nudge`, upstream drafts #6385 and #6390; the nudge needs the
lobby's `start_prompt`), and room ping bars and busy hourglass
(`yurinet/room-member-fields`; needs the lobby's `room_member_fields`). Upstream's edition
playlists (#6362) replaced `yurinet/yr-only-music`. Some rows in the next table are therefore
already merged. Releases come from `yurinet/release-<version>` = `yurinet/main` plus the
release CI and browser-build commits.

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Dropship loadout | Before the battle each player chooses the units their dropships bring (Phobos PR 2270's loadout, in skirmish and online too). Choices travel in lockstep, players on one start choose together, and watchers and replays see the picks. See `docs/en/dropship-loadout.md`. | A map's or rules' loadout keys (`[Basic] StartingDropships=`, `[General] DropshipDelivery=` and the rest in the guide). Off without them. | `feature/dropship-loadout` 432803bad0 | **Merged** upstream as PR #6832 (2026-12-25), with a **Dropships** box in Game Options since PR #7079; this fork carries upstream's copy. |
| Rooms play the host's mod rules | On a lobby that lists `mod_ruleset`, a host whose mod supplies a gameplay INI of the room's mode names the mod's own rules beside the room's options (`OfficialRuleset::for_host_mod`, the same pack a LAN room uses). The lobby pins the room to them and every player's game builds them from its own copy of the mod, refusing other ones. No INI travels. Without the feature, a mod or a changed INI, the lobby picks the rules as before (`docs/en/lobby-protocol.md` "Host mod rules"). | None; follows the server's `mods.roomGuard` | `yurinet/host-mod-rules` (from the 0.3.7 game, 49888c9f60) | YuriNET only. |
| A mod's own modes, maps and lobby colours | A mod run from its external client folder lists its maps and modes in Skirmish even when the client's map catalog has no `[GameModes]` list (the modes its maps name are used). In an Ares game the lobby offers the colours of the mod's `uimd.ini [Colors]` slots, and the picked colour is the one played. Without such a mod nothing changes, the rules digest included. See `docs/en/skirmish-colors.md`. | None (the mod's own files). A `mod.ini` with `[Files]`, `[Archives]` or `[Extensions]` still turns client-folder detection off. | `feature/mod-client-modes-colors` (from `yurinet/release-0.3.0` 93db2f8c2) | Not offered. Generic: a candidate for an upstream PR. |
| Client-folder mods play online | A mod run from its external client folder opens the online lobby: rooms offer its own maps and modes, and its map code applies as in Skirmish. A mod that renames its Rules, Art and AI INIs is offered to the lobby under the original names while every player reads the mod's own files, so the server needs no change. All players need the same build and identical mod folders. LAN stays off for these mods. | None. | `feature/client-mod-online` (from `yurinet/release-0.4.1` 4a0fcd7b8) | YuriNET only (Charge, 31 Dec): not offered. |
| Map picker preview | Shows the map's built-in thumbnail while the HD image renders. Checks the generated PNG before displaying it and avoids repeatedly rendering a failed map. | None | `yurinet/map-picker-preview-integration`, from `fix/upstream-map-picker-preview` `74edb8fe59` | Offered separately to upstream. |
| Browser game fills the window | The browser build's canvas follows the browser window (resizes, full screen, leaving full screen) instead of staying at the size it opened at (1024x768, or 800x600 from a saved shell size). The menus scale to the window with their shape kept, the match view grows with it, and clicks land where the cursor is. Only `tools/wasm/index.html` changes: winit writes the launch size onto the canvas as inline styles, and the page's stylesheet now overrides them. | None | `fix/web-canvas-fills-window` b5878c231 (from `main`'s ancestor f0e5a0ebb, applies to current `main` as is), merged into `yurinet/main` | **Merged** upstream as PR #5842 (2026-12-07); `yurinet/main` now carries upstream's copy. |
| Lobby operator icon | VERA's online lobby list draws only rank badges beside names. A chat-lobby operator without a badge (YuriNET's lobby bot, YuriBOT, and the Quick Match matchbot) now shows the retail list's operator icon, `woloper.pcx` (a lightning bolt), in the badge's place. | None: it shows for any operator the lobby marks (member flags bit 0). | `yurinet/operator-icon` e09217379, merged b19ee1478 | **Merged** upstream as PR #5844 (2026-12-07); `yurinet/main` now carries upstream's copy. |
| This file and the README link | Branch rules, feature list, how to point the game at YuriNET and build web and desktop alike. | None | `yurinet/main` e7a98cb49, 3b9cb13c3, b24535e8b | Fork-only. |

### Built, not merged into `yurinet/main` yet

| Feature | What it does | Setting | Branch / commits | Upstream |
| --- | --- | --- | --- | --- |
| Room policy (server-driven auto-ready) | The game side of the lobby's `room_policy` feature (`docs/room-policy-protocol.md` in the YuriNET repository; `docs/en/lobby-protocol.md` "Room policy" here). The game reads the sign-in's `room_policy_limits` and each room's `policy` (`created`, `joined`, `room_reopened`, `room_policy`). A guest accepts by itself in `auto` rooms (as before), after `ready_delay_s` in `auto_delay` rooms unless the player clicked Not ready, and never in `manual` rooms, where the guest's Accept button (in the host's Start place, gamemd's `GUI:Accept`) and the star on their own row toggle the ready: Accept reads Ready, pressed, once accepted and a second click sends `ready:false`; the star is faint until clicked, and a chat line says so. In `auto` rooms and Quick Match the button only shows Accept or Ready, greyed, as gamemd's guest dialog always has an Accept. A refused `room_policy` is quiet in either lobby's words (YuriNET 403 `not_owner`, 409 `already_started`; VERA 403 `forbidden`, 409 `match_active`, 400 `unknown_operation`/`invalid_request`). The sign-in's `room_policy_limits.kinds` are `custom` and `ranked` only; Quick Match rooms have no policy. `keep_ready` sends a ready again for a new revision: never, after a change the material-change test calls minor, or always; every setting keeps it across the host's final Start revision (Random picks resolved), or a manual room could not start. The host's team bar Auto-ready switches the room between `auto` and `manual` (`room_policy`), greyed with a "server sets it" help while locked or on a lobby without the feature; the host's last choice goes on `create`. On `start_due` for the current revision the host's game runs its Start countdown for the lobby's seconds (a room without the countdown waits them and presses Start). The room list tags rooms Auto-ready or Manual ready. A lobby without room policy that lists `auto_ready_option` (VERA's own lobby) gets the host's Auto-ready as a top-level `auto_ready` in the options instead, as LAN does. LAN: the host's Auto-ready rides in its options as `auto_ready` (sent only while off; missing is on). Strings in all 13 languages, `VERA:LobbyNotReadyReminder` included. Without the feature the game behaves exactly as before. | Online: the lobby's room policy, the host's **Auto-ready** in the room's team bar. LAN: the host's **Auto-ready**. | `yurinet/room-policy` | Not offered: needs the lobby protocol change upstream first. |
| Room ping bars and busy hourglass | VERA's online room draws each member's ping bars and the busy hourglass (In match, Score screen, Joining, Map download) from the lobby's optional member fields `status` and `ping_ms` and live `member_updated` events. The game reports its own Map download and Joining with `member_state`, only to a lobby whose sign-in lists `room_member_fields`. Other lobbies show the room as before. Server side: YuriNET `feat/room-member-fields-v2`. | None (lobby feature `room_member_fields`) | `feature/room-member-fields` 2a39934c, 3122532d (off upstream main f36e3c31); `yurinet/room-member-fields` 0c55e1a5, 03036dfa (+ this row) off `yurinet/main` 45fa0fb1 | Candidate: draft PRs to vera20k and vera20k-services after the YuriNET online test. |
| Yuri's Revenge songs only with Original YR Style | VERA adds Red Alert 2's songs (`THEME.INI`, `theme.mix`) to Yuri's Revenge's playlist; gamemd plays only `THEMEMD.INI`'s. With Original YR Style ticked (the YuriNET default) the menu, online lobby and matches shuffle only YR's songs, over gamemd's own draw range. The RA2 songs stay in the catalog, so map triggers resolve the same for every player; untick the box to hear them again. Takes effect at once. RA2 Mode is unaffected. | `[VERA] YROriginalStyle=` (Options › **Original YR Style**). | `yurinet/yr-only-music` | Not offered: upstream keeps RA2 songs in the YR playlist as a user-requested extension. |
| Yuri's Revenge art by default | A new profile now starts Yuri's Revenge with its own boot image (`GLSLMD.SHP`/`GLSSMD.SHP`), menu movie (`ra2ts_l.bik` from `langmd.mix`) and Skirmish/lobby backgrounds instead of Red Alert 2's. Upstream defaults the box off. RA2 Mode (`-ra2`) still shows RA2's art. A profile that already saved `YROriginalStyle=no` keeps it; tick the box once. | `[VERA] YROriginalStyle=` (Options › **Original YR Style**). Default now on. | `yurinet/yr-style-default` | Not offered: upstream chose RA2's art as the default. |
| Online room roster redesign | VERA's online room follows the approved board (`Shared/room-redesign`, private): yellow text instead of green, the owner-draw two-pixel groove frames on group and team bar boxes (lit on their inner line), 3-sliced dropdown faces on changeable roster cells (single-choice cells stay plain), the full side emblem-and-flag badge inside Side (the non-playable observer insignia stays hidden), a shared left-gutter icon slot (animated amber hourglass while busy, rank badge otherwise), and signal bars after the rank/status icon at compact size or at the name's right end when wide. Separate player locale flags are hidden in the room. The left gutter frees name space, while the wider Side cell shows the full country badge; the Color/Start/Team cells stay wide enough for their values and 12 px swatches. At compact 800x600, the closed Side face abbreviates “Great Britain” to “Britain” so the bitmap letters remain crisp; the dropdown retains the full canonical name. Auto Start and random Color show one centered `?`. Icon slots scale with the row; names stay on one line with an ellipsis when they do not fit, and busy names dim without dimming other text. Each row's line appears in the bottom status bar on hover. Join/Watch/Join Queue/Leave Queue use small MNBTTN buttons with the whole button as the click target; disabled room buttons have a grey face and dim-yellow label. The roster now uses the full room width, leaving its scrollbar at the edge; when each of two columns can retain 400 px, team groups pair up, otherwise one wider frame is shown. The bottom-right chat panel rests at 120 px (the reference image's 96 plus a roster row's worth), then opens upward to about twice that height (never past the roster top) on a press on the panel or editor, or Enter, and closes on a press elsewhere, revealing over 240 ms with ease-out, over an 82% dark backing that dims the roster text behind it instead of hiding it; the transcript keeps showing its newest line through the motion when it was at the bottom (one scrolled up stays put); team controls stay to its left and flush with the editor, with no expand button. The LAN room's chat row is the online room's (same input, with the send key in the online emote button's slot), and guest and host share one chat row. Team headers count their members ("Team B (4)"), and the spectators header counts the players against the places the room has ("Players 6/30": every row while teammates share bases, else the map's seats). A row's status slot before the name shows the busy hourglass, else the game's accepted icon (`wolacpt.pcx`, the host `wolhost.pcx`) as gamemd's room does, and is empty while a player is not ready; the rank badge and ping follow it. The host's team bar shows Auto-ready, checked and greyed until the planned room option lets the host turn it off; a spectator's Side shows the Observer flag (`obsi.pcx`). Every row's bottom-bar line opens "name: rank" (Unranked, or Computer player for AI) and adds Not ready for a person who is not. The host's Start stays grey until everyone is ready; pressing it starts a 5-second countdown: the host's game sends a chat line each second to the whole room ("Game is starting in 5..." down to 1), the button reads Abort to stop it, and the final settings are confirmed and accepted while it counts, so the match starts at 0 (no new network message). Missing server data degrades quietly: no hourglass or grey ping bars. The hourglass frames and ping bars are original pixel art (`src/render/room_icons`). | None | `yurinet/room-chat-hover` | Not offered: a YuriNET room look, on the room's existing status-help path. |
| Lobby country flags | Shows a country flag before a player name in the Classic and Modern lobby lists when the server supplies a supported WOL country. Missing, unknown and non-country locales show the name alone. Square 16x16 flag art, matching the lobby rank badge, is from [Flagpedia](https://flagpedia.net/download). | Automatic on a custom online lobby configured via `VERA20K_LOBBY_URL`. | `yurinet/lobby-country-flags` a7b9fa1c, 9cd6a38b, applied to local `yurinet/lobby-country-flags-integration`. | YuriNET-only. |
| Menu styles | Three looks for the front end. **Classic**: the retail 800x600 shell, no battle. **Classic widescreen**: the button column at the window's right edge and the movie frame spread over the rest of a wide window, with a battle in it. **Modern**: Classic widescreen's layout with the battle inside the RA2TS movie's television (the bezel's black border kept). Applies at once. See `docs/menu-styles.md`. | `[VERA] MenuStyle=Classic\|Widescreen\|Modern` (Options › Extensions › **Menu Style**, also on the in-game General page). Default Classic. | `yurinet/menu-styles` ac311f0b8, 86c933508, 29be20388, 02a4b806e, a2ccb0052, 448c119c6 | None: upstream draws only the retail shell. |
| TV picture | What lies over the battle in Modern's television: the battle alone, faint scanlines, or scanlines and a light red radar grid. | `[VERA] ModernTvPicture=Clear\|Crt\|CrtGrid` (Options › Extensions › **TV Picture**). Default CrtGrid. | `yurinet/menu-styles` a2ccb0052, 448c119c6 | None. |
| Battle behind the menus | A real mission (or a random battle between computer armies, replaced every 12 minutes) plays behind the menus: the world runs at normal pace, takes no input, draws no trigger text or timers, never scrolls, plays its sounds at half volume, reloads itself when lost, unloads when a real match starts and loads again back at the main menu. Other shell pages show it through a 78% page surface. See `docs/menu-demo.md`. | `[VERA] MenuDemoMap=Allied\|Soviet\|BootCamp\|<[Battles] record>\|Random\|Off` (Options › **Battle Behind Menus**). Empty or Off: Allied mission 1 behind Classic widescreen and Modern; Classic never plays one. | `yurinet/menu-styles` 98d61826d … 89d8186cd (rebased from `feature/main-menu-demo-map`) | None: upstream plays the RA2TS movie behind the menu, like gamemd. |
| Menu demo and NPatch in saved settings | The settings list a profile saves includes the battle setting and NPatch. | None | `yurinet/menu-styles` 367734ce5 | Not there (the setting doesn't exist upstream). |
| Audio output device | The game's music and sound follow the system's default output: picking other speakers or headphones in Windows moves them within a second, as a lost device already did. Options › Audio Options has an **Output Device** list above the volume sliders: its first row, "<device> (Default)", follows the default; the rows under it pin one device (Windows' full names in the list). An unplugged pick plays on the default until it is back. A move keeps the song playing and cuts sounds playing at that moment. Not in the browser build. Generic (no YuriNET code). | `[VERA] AudioOutput=` (blank: the default row). | `claude/vera20k-audio-output-settings-023a55` 37ed00e8b, 6c5349136 (from `main` 69f2ed1be) | Not there: upstream reopens only when the device goes away and offers no device list. **Offered** as PR #5416 (2026-11-30), pushed as `claude/project-thread-qwfbtx` on the fork. |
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
| Replay viewer | While a replay plays: speed from 0.5x to 16x, jumps of 10 and 60 seconds, a timeline that the battlefield follows while it is dragged (the last minute also backwards), marks for battles, buildings lost, superweapons and defeats, each player's own view, match statistics and graphs (F1 to F9), and a replay menu on Esc. Full guide: [`docs/en/replay-viewer.md`](https://github.com/icharge/vera20k/blob/feature/replay-speed/docs/en/replay-viewer.md) on its branch. | `[VERA] ReplayBar=Compact\|Large`, `ReplayHideControls=`, `ReplaySpeed=` (Esc in a replay › **Replay options**) | `feature/replay-speed` 0e68004f8 … ff146003c (based on upstream 1dc7e67cf, 2026-12-25) | Upstream has the bar, the timeline and 60-second jumps (PR #6851). The rest is a candidate for a pull request; ask the maintainer about the statistics first, because upstream removed its own panel (PR #6448). |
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
