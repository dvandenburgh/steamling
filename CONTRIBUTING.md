# Contributing to Steamling

Contributions are very welcome. Steamling is maintained by one person with a small pile of
hardware, so the most valuable things a PR can bring are **evidence it works on a real device**
and **steps that let me reproduce that on mine**.

Questions and ideas go in [GitHub issues](https://github.com/Steamling/steamling/issues). For
anything large (a new device family, a new session, a kernel bump, a new packaging approach), open
an issue first so we can agree on the shape before you spend the time.

**Especially welcome:**

| Contribution | Needs |
|---|---|
| **Reports from the Nova**, even just "it booted" ([docs/devices.md](docs/devices.md)) | A Retroid Pocket Nova |
| **Emulator configs** you've dialled in on a device | A device |
| **Governor features and fixes** | Node; a device to test |
| **Docs corrections** | Nothing: no hardware, no build |

## Contents

- [Ground rules](#ground-rules)
- [Where changes go](#where-changes-go)
- [Building](#building)
- [Testing on a device](#testing-on-a-device)
- [What your testing should cover](#what-your-testing-should-cover)
- [What the PR must contain](#what-the-pr-must-contain)
- [Package rules](#package-rules)
- [Requesting a package](#requesting-a-package)
- [Commits and PR hygiene](#commits-and-pr-hygiene)
- [AI assistance](#ai-assistance)
- [Review and merge](#review-and-merge)

## Ground rules

1. **One topic per PR.** A fix, a feature or a config set, not three.
2. **Test on hardware, or say plainly that you couldn't.** Untested is fine when declared and
   explained ("no RP6 to hand"). Silently untested isn't.
3. **Tell me how to test it.** Every PR has reproduction steps I can follow on my device. This is
   required; see [What the PR must contain](#what-the-pr-must-contain).
4. **Bump `pkgrel`** when you change what a package ships, or handhelds updating from a new build
   ([docs/building/updating-from-your-pc.md](docs/building/updating-from-your-pc.md)) or the
   package repo never get your change.
5. **Put fixes where they last.** A change that only survives until the next `make sync`, session
   restart or reboot isn't a fix. See [Where changes go](#where-changes-go).

## Where changes go

| Path | What lives there |
|---|---|
| `packages/shared/<pkg>/` | SoC-neutral packages, built once for every device. Most contributions land here. |
| `packages/shared/steamlingd/` | Steamling's always-running helpers (the power log, the motion server, the volume rocker, the power profiles daemon, the power button in game mode) and what runs before every game and around sleep, as one Rust program with a subcommand each. Their systemd units ship in `steamling-bsp-common`. A new helper of either kind goes here as another subcommand, not as a separate script. |
| `packages/soc/<pkg>/` | Packages built per SoC family (GPU stack, emulators, kernels); a `socs` file names the families or says `all`. |
| `devices/<soc>/` | Per-SoC-family and per-board facts: `profile.conf`, compiler tuning, the device metapackage, BSP package, InputPlumber configs. `devices/README.md` says where a new file goes. |
| `kernel/<soc>/` | Committed kernel inputs: pinned version, patch series, config, dts. See `kernel/README.md`. |
| `kernel/common/patches/` | Our SoC-neutral kernel patches, applied to every SoC. |
| `scripts/` | The build harness: `build-*.sh` does the work, `lib.sh` and its `lib-*.sh` parts hold what they share, `check*` is `make check`, and `stage-repo.sh` and `publish-*.sh` handle the package repo. |
| `overlay/` | Image-only seeds no package can own: the deck user's home files and `/etc/plymouth/plymouthd.conf` (plymouth's own file). Programs, units, hooks and system config go in a package. |
| `config/` | Global build config: `steamling.conf`, the compiler flags every package gets (`makepkg.conf.in`), base package lists (`config/packages/`). |
| `tests/` | Tests `scripts/check.sh` runs. `tests/device/` runs the handheld scripts that wipe or flash against a fake system; a change to one of those comes with a test there. |
| `docs/` | User-facing guides. |
| `recovery/` | Ready-made recovery files the guides link to, such as the OpenABL 1.2 kit in `docs/recovering-the-bootloader.md`; each is reproducible from a script in `scripts/`. |
| `.github/` | Issue and PR templates, the CI workflow. |
| `.githooks/` | Git hooks; `pre-commit` runs the doc check. |
| `build/` | Build output (gitignored): rootfs, images, `localrepo/<soc>` and `localrepo/shared`. |
| `vendor/` | **Do not edit.** Regenerated wholesale by `make sync` from ROCKNIX. |

**Rules that catch most first-time contributors:**

| Rule | Why |
|---|---|
| **Kernel config changes go in a delta:** `kernel/<soc>/config-delta` for one chip, `kernel/common/config-delta` for all. An option that must stay built in (`=y`) also goes in the matching `config-assert`. | `kernel/<soc>/config` is a synced ROCKNIX snapshot that `make sync` overwrites. The assert fails the build if a later sync drops the option. |
| **Fixes for existing installs go in a package** with a bumped `pkgrel`. If it truly can't, say so in the PR. | `overlay/` and the image scripts only reach people who reflash; `pacman -Syu` never sees them. |
| **Re-assert runtime state where it sticks** (a systemd unit, the session launch path). | State set once at install time gets clobbered by sessions and services. |
| **A new Arch Linux ARM package needs hosting in the frozen base.** List it in `config/packages/base-extras.list` and say so in the PR; I host it with `make extend-base` (its dependencies must already be in the base) or at the next base cut. | Installs are locked to `[steamling-base]`, so `pacman -S <name>` fails until it's hosted. |

## Building

You don't need a full image to contribute. Build the smallest thing that covers your change:

| Change | Host | Commands |
|---|---|---|
| Anything (checks only) | Any: macOS, x86 Linux, no root | `make check`, `make help` |
| Governor frontend | Any host with Node | See below |
| A single package | Linux with root: aarch64, or x86_64/WSL2 through qemu-user ([docs/building/](docs/building/README.md)) | `sudo make packages PKG="steamling-decky"` |
| A full image | The same; the first build takes a few hours ([space and time](docs/building/advanced.md#space-and-time)) | `./build.sh` |

Once per clone, turn on the doc check before each commit:

```sh
git config core.hooksPath .githooks
```

**Governor frontend:**

```sh
cd packages/shared/steamling-decky/steamling-control
npm ci
npm run build         # regenerates dist/index.js - this IS committed, see Package rules
npx tsc --noEmit      # must be clean
```

**Packages and images:**

```sh
sudo make packages PKG="steamling-decky"    # -> build/localrepo/shared/ (per-SoC packages: build/localrepo/<soc>/)
./build.sh              # every step, asking sudo once -> build/image/<soc>/ (--ssh: SSH on)
```

- This tree builds one SoC family, `sm8550`: the Retroid Pocket 6 (the reference board) and the
  Nova. `STEAMLING_EMULATION=1` (`--emulation`) bakes the emulation layer into the image.
- Packages compress as `.pkg.tar.zst` (older ones `.pkg.tar.xz`), so glob `*.pkg.tar.*`.
- Handhelds update from Steamling's package repo on GitHub
  ([docs/building/publishing.md](docs/building/publishing.md)). To try your changes, update a
  handheld from your own build ([docs/building/updating-from-your-pc.md](docs/building/updating-from-your-pc.md)).

## Testing on a device

The normal loop: **build the package, copy it over, `pacman -U`, exercise it.** No reflash needed.
SSH is off by default: turn on **Allow SSH Logins** in Governor's **Files** tab or in Steamling
Tools, or build with `--ssh`. Log in as `deck`; root can't log in over SSH.

```sh
# on the build host
scp build/localrepo/shared/steamling-decky-*.pkg.tar.* deck@steamling:/tmp/

# on the device (default password for root and deck is 'root')
sudo pacman -U /tmp/steamling-decky-*.pkg.tar.*
sudo systemctl restart <the-unit-you-touched>      # if applicable
journalctl -b -u <the-unit-you-touched>            # check it came up clean
```

For several packages, serving the whole build and running `sudo pacman -Syu` is quicker: see
[docs/building/updating-from-your-pc.md](docs/building/updating-from-your-pc.md).

**Keep a rollback.** Images don't carry every package, so keep the old one: copy it out of
`build/localrepo/` before rebuilding, or build your test image with `STEAMLING_IMAGE_PKG_CACHE=1`
so every installed package stays in `/var/cache/pacman/pkg/`. `pacman -U <old-file>` puts it back.
A reboot into a known-good state beats debugging a wedged session.

**Notes that save an hour:**

| Note | Details |
|---|---|
| **The session runs as `deck` (uid 1001)** | Not root. Poking at session state over SSH needs `XDG_RUNTIME_DIR=/run/user/1001`. |
| **Never `scp` over a running script** | Bash re-reads the file by offset and resumes mid-way through the new contents. Copy to `/tmp` and `mv` into place. |
| **`scp` doesn't install dependencies** | Install them separately, and declare any new one in the `PKGBUILD` before submitting. |
| **Governor without a package** | Copy your plugin directory over `/home/deck/homebrew/plugins/SteamlingControl` (`chown -R deck:deck` it) and reload the plugin; don't restart the Decky loader mid-session. `steamling-decky-sync.service` restores the shipped plugin from `/usr/share/decky-plugins` at every boot, so the final check must be from an installed package. |
| **No device or Linux host?** | Submit anyway. Docs and configs need neither. For code, say what you couldn't test and I'll run it. |

## What your testing should cover

Cover what's relevant, and say which items you skipped.

1. **The happy path, on named hardware:** which device, which SoC family, and how you installed
   it (`pacman -U`, hand-copied files, or a fresh image).
2. **Cold boot:** reboot and confirm it survives, state restores, and the unit starts clean in
   `journalctl -b`. A feature that only works until power-off isn't done.
3. **The update path:** confirm the change arrives via `pacman -U` on an existing install with the
   bumped `pkgrel`. If it's image-only, say so.
4. **Absent hardware:** a driver can fail to bind, or a node can be missing from a devicetree
   revision. Probe for it and degrade quietly; never error the session. If you can't test that on
   hardware, show the code path that handles it.
5. **Failure paths:** no network, missing config, service disabled, permission denied. Anything
   behind Decky or the network can be late or never arrive, so it shouldn't be the only thing
   restoring important state.
6. **Neighbouring features:** exercise the rest of the tab, service or script you touched.
7. **Game mode reality:** anything in the Steam session must be **fully gamepad-navigable**,
   readable at handheld distance, and must not steal focus from the game.
8. **Performance claims need numbers:** before and after, same scene, same settings, from MangoHud
   or an fps counter. Two traps: `ps` `%CPU` is a **lifetime average**, and a paused or menu scene
   hides jitter.
9. **Kernel changes:** boots on real hardware, no new `dmesg` errors, suspend and resume still
   work, and the series applies to a clean tree.
10. **Emulator configs:** emulator version, the exact title tested, before and after, and any CPU
    pinning (`taskset`) it needed.

## What the PR must contain

Four sections; `.github/PULL_REQUEST_TEMPLATE.md` sets them up.

| Section | Contents |
|---|---|
| **What** | What changes and why, in a couple of sentences |
| **How** | The approach, and anything a reviewer would otherwise have to work out. Call out choices that look wrong at a glance. |
| **Tested** | Device, SoC family, install method, and what you exercised (from the list above). What you **couldn't** test, and why. |
| **How to test** | **Required.** Steps I can follow on my device, assuming I have the repo and a build host but know nothing about your change. |

**How to test** must include:

- the exact build command (or "docs only, no build");
- the install and restart commands;
- what to click, run or launch, in order;
- **what I should see** if it works, and what the old behaviour looked like;
- any setup it needs (a game, ROM, emulator, SD card state, hardware, network condition);
- how to get back to a known-good state.

For example:

```markdown
## How to test

    sudo make packages PKG="steamling-decky"
    scp build/localrepo/shared/steamling-decky-*.pkg.tar.* deck@steamling:/tmp/
    ssh -t deck@steamling 'sudo pacman -U /tmp/steamling-decky-*.pkg.tar.* && sudo reboot'

1. Boot to game mode, open the QAM, Governor -> Controller -> Stick Lights.
2. Move the Brightness slider to ~10%. Expected: the rings dim smoothly and stay the
   chosen colour. Before this change the bottom third of the slider was nearly dead and
   0% lost the colour permanently.
3. Reboot. Expected: the rings come back at the same colour and brightness.

Rollback: `pacman -U steamling-decky-<old>.pkg.tar.*` (the package I was on before)
```

"It works on my device" without these steps is the biggest single reason a PR stalls.

## Package rules

- **Bump `pkgrel`** whenever a package's contents change. Without it, `pacman -Syu` from a new
  build does nothing on an existing handheld. Bump `pkgver` only for an upstream version change,
  and reset `pkgrel=1` then.
- **Never ship different contents under an existing version.** A handheld that has that version
  won't take the new one. Always bump; never quietly rebuild.
- **Declare everything a package needs** in its own `depends=()`: linked libraries, commands its
  scripts run, QML and Python modules it imports. Something only there because another package
  pulls it in vanishes when that package goes. `make check-depends` checks this, and runs after
  every package build, at `make stage` and before a base snapshot ships.
  - A truly optional need (the script checks first, or the feature only exists in a layer that
    brings it) goes in `config/packages/depends-ok.list` with its reason.
  - A gap whose fix would force a long rebuild can wait in `config/packages/depends-pending.list`
    until the package is rebuilt anyway; `make check` says when.
- **A download has a checksum, or a full commit in its address.** With a commit and `SKIP`, the
  saved file name carries the pin too (`name-${_commit:0:12}.zip::https://...`): the download cache
  reuses files by name, so without it a new commit is never downloaded. `make check` catches both.
- **Committed build output must be reproducible.**
  `packages/shared/steamling-decky/steamling-control/dist/` is committed, and I rebuild it from
  your sources in review; it must come out byte-identical with the pinned toolchain
  (`npm ci && npm run build`), with `npx tsc --noEmit` clean. Commit `dist/index.js`,
  `dist/index.js.map` and `dist/.src-hash` with the `src/` change; `make check` uses the hash to
  catch a `src/` change nobody rebuilt.
- **Patch series:** numbered files in the package directory, in `source=()` with checksums,
  applying cleanly to the pinned base. If the component has a row in `PATCHES.md`, update it: what
  it carries now, plus anything deliberately not taken (one-clause reason). A dropped patch gets
  no entry beyond its number on the row's retired list (kept when the PKGBUILD says numbers are
  never reused) and, only where a sync or rebase would bring it back, a one-clause "stays dropped"
  note; the commit message says why.
- **License:** a package authored for Steamling declares `license=('GPL-2.0-or-later')`. One that
  repackages third-party content keeps the upstream license and names it in a comment on the same
  line (`license=('zlib')   # Valve's DXVK build, repackaged`). `make check` enforces both.
- **New dependencies** come from the Arch Linux ARM repos or this tree. Flag anything large: image
  size matters on a handheld.
- **A new package name needs a `depends=` edge** from the layer metapackage that owns it
  (`steamling-core`, `steamling-{steam,desktop,emulation}-full`) or from
  `steamling-device-<soc>`, in the same PR. `pacman -Syu` never installs a name nothing depends on.
  Renaming needs `replaces=` and `conflicts=` for the old name, or handhelds end up with both.
- **`replaces=` or `conflicts=` in a `packages/shared/` PKGBUILD** acts on every SoC's devices in
  one update (`replaces=` uninstalls the old package on `-Syu`), so each entry gets a row with its
  reason in `scripts/shared-conflicts.allow` (`<package dir> :: <field>=<entry> :: <reason>`).
  `make check` fails on an entry without a row, and a row whose entry is gone.
- **A device.conf consumer's fallback** (`${STEAMLING_<key>:-<value>}`) is the RP6 value for a key
  devices/README.md marks required, and 0 or empty for an optional one. Exceptions get a row with
  a reason in `scripts/fallbacks.allow` (`<key> :: <reason>`). `make check` fails on a fallback
  breaking the rule without a row, and on a row matching no fallback.
- **Don't touch `vendor/`.** `make sync` regenerates it.

## Requesting a package

The locked base is a curated snapshot, not a mirror of Arch. Hosting a package means keeping it
resolvable at every base cut and answering bug reports about it, so requests are judged on what
the package does for the device as a handheld. Use the **Package request** issue form.

| The package is... | Answer | Examples |
|---|---|---|
| In Arch Linux ARM, its dependencies already in the base, and serves the handheld | Hosted as an opt-in extra at the next base cut; `pacman -S <name>` then works on a locked device | `tailscale`, `samba` |
| Not in Arch Linux ARM, or needs patches | Only if it's part of what Steamling does: games, emulation, the two sessions, the device itself | `mesa`, `fex-emu` |
| Anything else | Install it yourself, unsupported: Flatpak via Discover, `pacman -U` from the Arch Linux ARM mirror, `makepkg` from the AUR (`base-devel` and `git` are in the base), or `sudo steamling-base rolling` for live Arch Linux ARM | Editors, toolchains, AUR helpers |

AUR helpers (`yay`, `paru`) aren't hosted: AUR recipes mostly target x86_64, self-built packages
break silently when the base rotates, and a tool that updates everything works against the locked
base.

## Commits and PR hygiene

- **Subject:** `area: concise summary`, lowercase after the colon, under about 65 characters.
  Areas in use: `build`, `kernel`, `image`, `sd-image`, `steam`, `desktop`, `emulation`, `input`,
  `audio`, `wifi`, `suspend`, `perf`, `gamescope`, `mesa`, `fex-emu`, `bsp`, `devices`, `repo`,
  `ci`, `docs`, `cleanup`, or a package name.
- **Milestone granularity.** Squash "try X", "revert X" and "fix typo" before submitting. A commit
  is a complete, verified change.
- **Rebase on `main`** instead of merging it in, and re-test after.
- **Code comments: 2 to 4 lines, and only the why.** Status, plans and validation stories don't
  belong in comments or commit bodies. A comment may point at a file in this repo, never outside
  it. `make check` enforces the mechanical part (`scripts/check-comments.py`): paths a comment
  names must exist, and comments carry no lineage or validation wording, no version, pkgrel,
  commit hash or date, and no pointer outside the repo. An exception whose number or path *is* the
  mechanism goes in `scripts/check-comments.allow` (`<glob> :: <regex>` or
  `<glob> :: <kind> :: <regex>`, one per line).
- **CI must be green.** Three quick jobs run on every push:

  | Job | Checks | Same thing on your machine |
  |---|---|---|
  | `lint` | The docs and comments against the tree, every package, board and device script | `make check` |
  | `steamlingd` | Rust formatting, and no linter warnings | `cargo fmt` and `cargo clippy` in `packages/shared/steamlingd` |
  | `governor` | Types, and that `dist/` is what the sources build | `npx tsc --noEmit` and `npm run build` |

  In the docs, every path and `make` target named has to exist, layout blocks match their dirs, and
  structural READMEs carry no versions or counts (a line that must keep one carries
  `docs-check: allow`). A doc describing what you changed moves in the same PR.
- **No unrelated reformatting.** It makes the real change unreviewable.

## AI assistance

Using an AI assistant is fine; the maintainer uses one too. Three conditions:

- **Say so in the PR.** It helps me target the review.
- **Understand what you submit:** the code, what it changes on the device, and what else it might
  affect. If you can't answer "why this way?", it isn't ready.
- **Test it on hardware.** Plausible code that has never run is worse than no PR.

## Review and merge

I read every PR. Device-testable changes merge **after I've run them on my own hardware**, so
expect a few days, and specific review comments: `pkgrel` bumps, per-device coverage, whether a
fix lives somewhere durable. If a requested change is outside your comfort zone (systemd wiring,
packaging, the kernel), say so and I'll do that part. A PR doesn't have to be perfect to be worth
merging.

Merged changes ship as a package update in the next release, or in the next image if image-only.

Steamling is [GPL-2.0-or-later](LICENSE.md). By contributing, you agree your work ships under the
same license.
