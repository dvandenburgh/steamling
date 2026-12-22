<!--
Thanks for contributing! Please read CONTRIBUTING.md first, especially
"What your testing should cover" and "What the PR must contain".
"How to test" is required: changes are re-checked on the maintainer's own
hardware before merging, and without steps the PR stalls.
-->

## What

<!-- What changes, and why, in a couple of sentences. -->

## How

<!-- The approach. Call out anything non-obvious, or anything that looks wrong at a glance
     but is deliberate. -->

## Tested

<!-- Device and model (RP6, RP6 TOP-DPAD, Nova), how you installed it (pacman -U a built
     package, hand-copied files, or a fresh image), and what you exercised. -->

- Device / SoC:
- Installed via:
- Exercised:
- **Not** tested (and why):

## How to test  <!-- required -->

<!-- Steps a reviewer can follow on their device, assuming the repo and a build host but no
     knowledge of your change. Give the expected result at each step, any setup needed (a game,
     ROM, emulator, SD card state, hardware), and how to roll back.
     "Docs only, no build needed" is a fine answer for a docs PR. -->

```sh
# build (shared packages land in build/localrepo/shared/, per-SoC ones in build/localrepo/<soc>/)
sudo make packages PKG=""

# install (log in as deck: root can't log in over SSH)
scp build/localrepo/shared/<pkg>-*.pkg.tar.* deck@steamling:/tmp/
ssh -t deck@steamling 'sudo pacman -U /tmp/<pkg>-*.pkg.tar.*'
```

1.
2.
3.

Expected:

Rollback: `sudo pacman -U <previous>.pkg.tar.*`

## Checklist

- [ ] `pkgrel` bumped for every package whose contents changed (or: no package contents changed)
- [ ] Committed build output regenerated and committed (e.g. `steamling-control/dist/` via `npm ci && npm run build`, `npx tsc --noEmit` clean)
- [ ] Survives a reboot / cold boot, where relevant
- [ ] Reaches existing installs through `pacman -U` / `-Syu`, not only a fresh image (or noted as image-only)
- [ ] Degrades quietly on devices without the hardware it drives
- [ ] Gamepad-navigable, if it adds UI to the Steam session
- [ ] Docs that describe what changed (a README, `CONTRIBUTING.md`, `PATCHES.md`, `docs/`) are updated in this PR
- [ ] CI lint is green (it includes `make check`), commits follow `area: summary`
- [ ] AI assistance disclosed, if used
