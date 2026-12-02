# The YuriNET server mod

YURINET only. A YuriNET game is built from up to three layers:

1. the original game (the player's Red Alert 2 / Yuri's Revenge folder),
2. the **server mod**, which the YuriNET server publishes for everyone,
3. at most one **player mod**, the mod the player picked (`Mods/<name>`, docs/modding.md).

The YuriNET desktop launcher keeps a copy of the server mod up to date (it checks every file
against the server's SHA-256 manifest and keeps the last good copy when the server cannot be
reached) and hands the game that copy's folder when it starts it:

```
VERA20K_SERVER_MOD=C:\Users\<you>\AppData\Roaming\<launcher>\server-mod\versions\<version>
```

A game started any other way, or a variable that names no folder by a full path, plays without
the server mod. The launcher's side is in the YuriNET repository
(`docs/server-mod.md` there).

## What it carries

For now the server mod carries menu styles (docs/menu-styles.md). Later it may carry other
content; nothing in it reaches the simulation or the rules digest today.

```
<server mod>/
  mod.ini
  menus/
    YuriNET/
      menu.ini
      panel.png
      ...
```

### Its menu style wins

```ini
; mod.ini
[Menu]
Style=YuriNET ; a folder under menus/ that holds a menu.ini, or Modern, Radar, BattleTv, Classic
```

The style `[Menu] Style=` names shows whatever the player picked under Options › Experimental ›
**Menu Style**; Options shows it as the pick. A pick the player makes there is still saved to
`VERA.INI` and shows again in a game started without the server mod. A name that is neither a
built-in style nor a folder of the server mod with a `menu.ini` is logged and ignored, and the
player's pick shows.

The server mod's `menus/<Style>/` folders are asked first, before the selected mod's and the
settings folder's, file by file as docs/menu-styles.md describes: a server picture or `menu.ini`
wins over the player mod's, and a picture the server mod lacks comes from the player mod, then
the settings folder, then the game. Its named styles are listed in Options with the others.

**Edit Style** (F2) does not save over the server mod's `menu.ini`, which the launcher replaces
with the server's own: on such a style there is nowhere to save.

Charge decided on 2026-12-02 that the server's menu wins over the player mod's "for now".

## In the browser

The YuriNET web launcher opens the browser game with `?server-mod=<the YuriNET server>`
(https, or http on this computer's loopback). Before Start, the page (`tools/wasm/host.js`)
fetches the manifest, checks it as the desktop launcher does, checks every file's SHA-256,
keeps the files and the last good manifest in Cache Storage (`yurinet-server-mod`) for when
the server cannot be reached, imports them as the mod folder `YuriNET Server` and names it
with `set_server_mod`. The game then reads it as the desktop game reads its server mod. The
web build plays no other mod (Charge, 2026-12-02). The server answers only its own allowed
origins, so the page must be served from one of them.

Checked on 2026-12-02 in Chrome (COOP/COEP page, local server): the style showed, and again
from the cached copy with the server stopped.
