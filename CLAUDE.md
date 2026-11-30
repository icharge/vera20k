# Claude Code on the YuriNET fork of VERA20k

@AGENTS.md

The contract above is the official VERA20k's and applies here as written, except where this
fork's rules below differ. Those rules, the branch layout and the feature list are in
[YURINET.md](YURINET.md); read it before changing anything.

## YuriNET fork rules

- **Commit locally only.** Never `git push`, never open or merge a pull request: the
  maintainer pushes and opens upstream PRs themselves. This overrides AGENTS.md's
  "Integrate promptly" and "merge the validated PR".
- **Branch from `main`, not `origin/main`.** `main` mirrors the official repository
  (`git fetch upstream && git switch main && git merge --ff-only upstream/main`);
  the fork's `origin/main` is stale. Never commit to `main`.
  - YuriNET-only work: `yurinet/<feature>` from `main`, merged into `yurinet/main` with
    `--no-ff`.
  - Work every VERA player wants: `feature/<topic>` or `fix/<topic>` from `main`, written to
    the upstream contract above so it can be offered upstream unchanged.
- **Don't switch the main checkout.** It is often on another task's branch. Work in a
  worktree (`git worktree add <dir> <branch>`); the YuriNET launcher's tests read
  `F:/build/vera20k-yurinet`.
- **Two builds, linked not copied.** Keep only `fast` and `release`, built through
  `tools.cargo_run` with `CARGO_TARGET_DIR` unset; delete `debug`, wasm target caches,
  feature variants and `.exe` copies once their work is done. Where a second worktree or
  test folder needs the same build or files, use a junction or hard link, never a copy
  (YURINET.md, "Workflow"). This sharpens AGENTS.md's Cargo ownership rules.
- **Log every feature in YURINET.md in the same commit:** what it does, its setting or
  flag, its branch and commits, whether it is merged into `yurinet/main`, and its upstream
  status. Update an existing row rather than adding a second list. Server, launcher and
  admin-console features go in `FEATURES.md` in the YuriNET repository.
- **Test end to end, not only with unit tests.** Run the changed path in the game. Online
  changes also pass the YuriNET repository's `pnpm e2e:online` (10 cases, about 25 minutes;
  `--only <ids>`, `--storage sqlite|postgres|mysql`; `VERA_DIR`, `VERA_EXE`,
  `VERA_RELAY_EXE` point it at your builds), and the browser and desktop builds you test
  come from the same commit with the same features (YURINET.md, "Playing web against
  desktop").
- **Keep YuriNET changes small and in their own files** where possible, so merging `main`
  into `yurinet/main` stays painless. With retail settings and the official lobby, the game
  plays exactly as upstream's.
