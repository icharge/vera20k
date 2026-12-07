# The YuriNET server mods

YURINET only. A YuriNET game is built from layers:

1. the original game (the player's Red Alert 2 / Yuri's Revenge folder),
2. the **server mods**, which the YuriNET server publishes for everyone, in a set order (its admin
   console manages them), each for both editions or one,
3. at most one **player mod** (desktop only; the web build plays none), the mod the player picked
   (`Mods/<name>`, docs/modding.md).

The YuriNET desktop launcher keeps a copy of the server mods up to date (it checks every file
against the server's SHA-256 manifest and keeps the last good copy when the server cannot be
reached) and hands the game that copy's folder when it starts it:

```
VERA20K_SERVER_MOD=C:\Users\<you>\AppData\Roaming\<launcher>\server-mod\versions\<version>
```

A `stack.ini` there lists the mods' folders in the order they load, with the editions each plays
for (empty for both):

```ini
[Stack]
0=01-yurinet,
1=02-ra2-look,ra2
```

A folder without `stack.ini` is one server mod for both editions. The game uses the mods for the
edition it plays (`ra2` in RA2 Mode, else `yr`). A game started any other way, or a variable that
names no folder by a full path, plays without server mods. The launcher's side is in the YuriNET
repository (`docs/server-mod.md` there).

## What they carry

For now the server mods carry menu styles (docs/menu-styles.md) and text (below). Later they may
carry other content; nothing in them reaches the simulation or the rules digest today.

```
<server mod>/
  mod.ini
  menus/
    YuriNET/
      menu.ini
      panel.png
      ...
```

### Their text

A server mod can carry a `strings.ini`, and a `strings.<language>.ini` for one language (such as
`strings.th.ini`), in its folder itself, as a player mod can (docs/en/modding.md, "Changing the
game's text"). Each changes single labels of the game's string table or VERA's own text:

```ini
[Strings]
GUI:ExitGame=Exit to YuriNET
```

Each server mod's text is a layer over everything below it: the player mod's (whose file
replaces the game folder's) and earlier server mods'. A label a server mod names wins over that
label in any file below, so its `strings.ini` beats a player mod's `strings.<language>.ini` too
(Charge, 2026-12-07: the server's text loads on top of everything); a label it doesn't name keeps
theirs. Within one layer, `strings.<language>.ini` wins over `strings.ini` for the language in
use. The game reads these from the server mod folders themselves, not from the merged files. The
texts only change what a player sees: no pre-match check compares them.

### Their menu style wins

Not in the `yurinet/launch` build: it has no menu styles yet, so `[Menu] Style=` is ignored there.

```ini
; mod.ini
[Menu]
Style=YuriNET ; a folder under menus/ that holds a menu.ini, or Modern, Radar, BattleTv, Classic
```

A mod loaded later wins. The style named by the last-loaded mod that names one shows whatever the
player picked under Options › Experimental › **Menu Style**; Options shows it as the pick. A pick
the player makes there is still saved to `VERA.INI` and shows again in a game started without the
server mods. A name that is neither a built-in style nor a folder of that mod with a `menu.ini` is
logged and ignored.

The server mods' `menus/<Style>/` folders are asked first, the last-loaded one first, before the
selected mod's and the settings folder's, file by file as docs/menu-styles.md describes: a server
picture or `menu.ini` wins over the player mod's, and a picture no server mod has comes from the
player mod, then the settings folder, then the game. Their named styles are listed in Options with
the others.

**Edit Style** (F2) does not save over a server mod's `menu.ini`, which the launcher replaces with
the server's own: on such a style there is nowhere to save.

Charge decided on 2026-12-02 that the server's menu wins over the player mod's "for now", and that
server mods stack in their list order, each for both editions or one.

## In the browser

The YuriNET web launcher opens the browser game with `?server-mod=<the YuriNET server>` (https, or
http on this computer's loopback). Before Start, the page (`tools/wasm/host.js`) fetches the
manifest, checks it as the desktop launcher does, checks every file's SHA-256, keeps the files and
the last good manifest in Cache Storage (`yurinet-server-mod`) for when the server cannot be
reached, imports each mod as the mod folder `YuriNET <id>` and names them, in order with their
editions, with `set_server_mods`. The game then reads them as the desktop game reads its server
mods. The web build plays no other mod (Charge, 2026-12-02). The server answers only its own
allowed origins, so the page must be served from one of them.
