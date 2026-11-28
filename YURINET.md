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

| Feature | What it does | Setting | Branch / commits |
| --- | --- | --- | --- |
| Lobby operator icon | VERA's online lobby list draws only rank badges beside names. A chat-lobby operator without a badge (YuriNET's lobby bot, YuriBOT, and the Quick Match matchbot) now shows the retail list's operator icon, `woloper.pcx` (a lightning bolt), in the badge's place. | None: it shows for any operator the lobby marks (member flags bit 0). | `yurinet/operator-icon`, e09217379 |

## Pointing the game at a YuriNET lobby

The game reads its lobby from `VERA20K_LOBBY_URL` (an https origin). The YuriNET desktop
launcher sets it to the YuriNET server it signs in to when it starts VERA. The lobby, relay
grants, rankings, clans, friends, YuriBOT and its chat commands are all served by YuriNET
through the standard protocol, so they need no changes here.
