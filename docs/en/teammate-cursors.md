# Teammate cursors

A VERA feature; the original game never shows where another player points.

In an online or LAN match, the players on your side show on the battlefield as
the game's own arrow in their House colour, with their name in a
tooltip box beside it. It works
for allies and for players who [share one start](spawn.md) and so one base.

Untick **Teammate Cursors** on the UI Options page to turn it off. That hides
the others' cursors and also stops sending yours. It is on by default, takes
effect at once and is saved with your other options (`[VERA] TeammateCursors=`
in `VERA.INI`).

## Who sees it

- Only players who share your House or are allied with you both ways. Breaking
  the alliance ends it at once, in both directions.
- Enemies are never sent your cursor.
- A defeated player neither sends one nor sees one.

A cursor disappears when its player points at the sidebar, opens the in-game
menu, leaves the window or has not been heard of for two and a half seconds.

## Notes

- The position goes out at most ten times a second as a small message outside
  the lockstep, the way chat does. It cannot put a match out of sync, and it
  is not in replays or saved games.
- Lost messages are not sent again, and cursors wait while chat, beacons or
  votes are queued.
