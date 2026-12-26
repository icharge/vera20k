---
layout: default
title: "Replay viewer"
lang: en
---

# Replay viewer

What you can do while you watch a replay. The original game has no replays.
Open one from the Replays page, from Load Replay in the replay menu, or with
`vera20k --replay <replay> --ra2-dir <retail-directory>`. [Networking](Networking.md)
says which matches have a replay and where the files are.

Watching changes nothing in the recorded match: the viewer simulates it again
from its commands, and no control here sends one.

## Controls

The buttons are in the command bar. Point at one to see its name and key.

| Key | What it does |
|---|---|
| Space | Play or pause |
| `[` and `]` | 10 seconds back or forward |
| Page Up and Page Down | 60 seconds back or forward |
| Home and End | The start or the end of the match |
| `,` and `.` | One frame back or forward |
| `-` and `=` | Slower or faster: 0.5x, 1x, 2x, 4x, 8x, 16x |
| 0 | The observer's view, with the whole map |
| 1 to 8 | That player's view |
| Tab | The next player's view |
| F1 to F9 | [Match statistics](#match-statistics) |
| Esc | Open or close the [replay menu](#the-replay-menu) |

Sounds stay off above 2x.

## The timeline

Click the timeline to go to a time, or drag it to wind the match.

- **Within a minute** of the time shown, the battlefield follows the pointer at
  once, also backwards: units, smoke, fire, shots, lasers and radar dots. These
  are pictures that the game kept while it played, so there is nothing to follow
  on a side that has not been played yet. A long or very busy match may keep
  less than a minute.
- **Farther away**, the battlefield shows the world at the dragged time as soon
  as it is ready.

After a replay opens, the game plays it through in the background, which is what
makes far jumps fast. A jump past the part it has reached takes longer.

While you drag within that minute, craters, crates, fog, the clock at the top, a
player's money and the pictures in the statistics keep showing the time before
the drag. They are right again when you let go.

The marks on the timeline show what happened. Point at one to read it. A click
on it goes to 3 seconds before.

- **Big battle:** all players together lost 10 or more units within 10 seconds.
- **Buildings lost**, in the colour of the player who lost them.
- **A superweapon** was launched, in its owner's colour.
- **A player was defeated**, in that player's colour.

The marks appear as the background pass reaches them, so they give away how the
match goes on. The browser version has no background pass: it has no marks, and
its far jumps are slower.

## Whose view

A replay opens on the observer's view: the whole map and a card for each player.
Click a card, or press the player's number, to see the match as that player did,
with their sidebar, radar and fog. EVA speaks only in a player's view.

A LAN or online replay can show every human player. A skirmish replay can show
only the player who recorded it, because an offline world depends on whose view
it is. A computer player has no view of its own.

The Diplomacy button opens its page to look at, not to change.

## Match statistics

The small button at the top left of the battlefield opens a list of tables and
graphs. The keys work without the list:

| Key | Shows, for each player |
|---|---|
| F1 | Nothing: closes the table |
| F2 | Basic: cash, power, kills, losses, value destroyed and lost, score, built |
| F3 | Economy: cash, income, assets, earned, spent, harvesters, derricks |
| F4 | Production: what is being built, and the time left |
| F5 | Superweapons: their countdowns |
| F6 | Combat: value destroyed and lost, units and buildings killed and lost, army value, map explored |
| F7 | Army: units by type |
| F8 | Economy graph: income, cash, assets, earned, spent, harvesters or derricks. Click the figure above the graph, or press F8 again for the next one |
| F9 | Army value graph |

In a replay, the figures and graphs follow the timeline, also while you drag it.
The panel is there too when you watch a live match, or sit in one as an
observer: a room's spectator, a LAN observer or Observer in Skirmish. The graphs
of a live match begin when you began to watch and go by the match clock. Income is what came in over the
last minute. Map explored is counted for human players only. An item in
production is on hold when its player paused it or cannot pay for it.

The tables follow the observer panel of [OpenRA](https://www.openra.net/).

## The replay menu

Esc pauses the replay and opens its menu. Esc again, or Resume Replay, goes back.

- **Load Replay** lists your replays with their date, type, map and length. The
  one that you are watching comes first and cannot be chosen.
- **Leave Replay** goes back to where you opened it.
- **Game Controls** is the page of a normal match.

| Option | Saved in `VERA.INI` under `[VERA]` |
|---|---|
| Replay bar: Compact puts everything in the command bar. Large has bigger buttons, with the timeline and player names above them. | `ReplayBar=Compact` (default) or `Large` |
| Hide controls while playing: the bar comes back when you move the mouse or pause. | `ReplayHideControls=no` (default) or `yes` |
| Speed when a replay opens | `ReplaySpeed=1x` (default), or `0.5x` to `16x` |
| Team colours, as with Alt+T | see [Relation colours](relation-colours.md) |
| Superweapon timers, as with Ctrl+Alt+T | `SuperweaponBuildingTimers` |

On a narrow window the bar leaves out the least needed buttons. Their keys still
work.

## In the code

- `src/sim/replay/seek.rs` makes the jumps, and `ahead.rs` beside it plays the
  match through in the background. It keeps one compressed world every 5 seconds,
  or fewer when they pass 160 MiB.
- `src/sim/replay/events.rs` finds the marks, and `tally.rs` counts the figures.
- `src/app/presentation/replay_history.rs` keeps the last minute as pictures: 15
  moments a second, at most 128 MiB.
- `src/app/match_diagnostics/` has the bar and its controls,
  `src/ui/shell/replay_menu.rs` the menu, and `src/app/observer_stats/` the
  statistics.
