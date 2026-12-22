![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Building Steamling: the details

How the build works, every option, and building single packages. For a first build, start with the
[step-by-step guide](README.md).

| Guide | Covers |
|---|---|
| [linux-host.md](linux-host.md) | Setting up an x86_64 or aarch64 Linux host (Ubuntu/Debian, Fedora, Arch) |
| [wsl.md](wsl.md) | Building on Windows with WSL2, and flashing the result |
| [troubleshooting.md](troubleshooting.md) | Common errors and their fixes |

## x86_64 or aarch64

Steamling is an aarch64 (64-bit ARM) system, but you don't need an ARM computer to build it:

| Step | aarch64 host | x86_64 host (PC, WSL2) |
|---|---|---|
| Kernel (`make kernel`) | Native | Cross-compiled at native speed; needs `aarch64-linux-gnu-gcc` |
| Packages and rootfs (`make packages`, `make build`) | Native ARM chroot | The same chroot through qemu-user: several times slower |
| SD image (`make sd-image`) | Native | Native: partitioning and copying |

The slow part on x86_64 is compiling big packages under qemu (Mesa, gamescope, FEX, emulators).
The build avoids it where it can: it downloads every package already published for your chip at
your checkout's version and compiles only the rest. For the Snapdragon 8 Gen 2 that leaves little;
for a chip with nothing published, the first build compiles everything. After that, only packages
whose recipe changed are rebuilt.

An aarch64 host (an Arch or Fedora VM on Apple Silicon, an ARM cloud server) needs no emulation and
is the fastest way to build everything from source.

## What a build does

| Step | Target | What happens |
|---|---|---|
| 1. Published packages | `make seed` | Downloads the packages the repo already has at this checkout's versions into `build/localrepo/` (`--no-seed` skips it) |
| 2. Kernel | `make kernel` | Builds the committed kernel (`kernel/<soc>/`) into a boot image |
| 3. Packages | `make build` | Builds every package not already in `build/localrepo/` at its current version |
| 4. Root filesystem | `make build` | Installs the Arch Linux ARM base and the packages into `build/rootfs/`, with the ARM Steam client preinstalled so the first start works offline |
| 5. Image | `make sd-image` | Makes the flashable `build/image/<soc>/steamling-<soc>-sd.img` |

`make help` lists every target. `make check` validates the tree and reports what the host is
missing.

## Quick start

`./build.sh` builds the SM8550 image used by the Retroid Pocket 6 and Nova:

```sh
git clone https://github.com/Steamling/steamling && cd steamling
./build.sh                                   # -> build/image/sm8550/steamling-sm8550-sd.img
```

- `./build.sh` (or `make image`) is the whole build. Run it as yourself; it asks for `sudo` once.
- On a fresh host it runs `make host-setup` first (`--no-host-setup` lists the packages and stops
  instead).
- The kernel and packages skip themselves when current, so after an interruption or a change it
  redoes only what it must. The rootfs and image are always rebuilt.

```sh
./build.sh --ssh                             # SSH on in the image (make image SSH=1)
./build.sh --ssh --wifi MyNet --wifi-psk secret --wifi-country US
./build.sh --no-sd-image                     # stop at the finished rootfs (make rootfs)
./build.sh --update                          # only the changed packages, to update a handheld (make update)
./build.sh --help                            # every option
```

The same steps, one target at a time:

```sh
make check                                   # host lines must say ok (make host-setup fixes most)
sudo make seed                               # download what's already published
sudo make kernel
make pending                                 # what `make build` would still compile
sudo make build
sudo make sd-image                           # -> build/image/sm8550/steamling-sm8550-sd.img
```

Flash the image with balenaEtcher, Rufus or `dd`, then follow the [install guide](../install.md).

**Firmware** is a package like any other (`steamling-firmware-sm8550`, fetched at a pinned commit
and checked by sha256). `make sync` only refreshes ROCKNIX reference material in `vendor/`, which
no build reads.

**Your own ROCKNIX checkout** at `../distribution` (or in `DISTRIBUTION_DIR`) is read by
`make sync` instead of the pinned commit. With `STEAMLING_SYNC_SCOPE=all` it also refreshes the
committed kernel inputs in `kernel/<soc>/`: that's how the kernel moves to a newer ROCKNIX.

### Check `make pending` before `make build`

`make pending` lists what `make build` would compile: on a first build, everything not published at
your version; after that, packages whose recipe changed since your last build, plus the kernel
package (`linux-steamling-<soc>`, repackaged from `make kernel`'s output). An unexpected `mesa`,
`gamescope` or `dolphin-emu` means a `git pull` moved its version. Under qemu that takes hours.

### Build options

Pass them to `./build.sh` as flags, or set the variable on the `make` command line or in your
environment (`make image SSH=1`, `export SSH=1`, or `sudo SSH=1 make sd-image`). Switches take
`on`/`off`, `1`/`0`, `yes`/`no` or `true`/`false`.

**Image contents**

| Flag | Variable | Effect |
|---|---|---|
| `--ssh` / `--no-ssh` | `SSH=1` (or `SD_SSH=on`) | SSH in the image. The root and `deck` password is `root` unless you set one; test images only. |
| `--password PW` | `SD_ROOT_PASSWORD=PW` | The root and `deck` password |
| `--wifi SSID --wifi-psk PSK --wifi-country US` | `SD_WIFI_SSID= SD_WIFI_PSK= SD_WIFI_COUNTRY=` | Wi-Fi set up in the image |
| `--emulation` | `STEAMLING_EMULATION=1` | Bake in the emulation layer (ES-DE and emulators) |
| `--cores` | `STEAMLING_CORES=1` | Build the NES, SNES, Game Boy/Color, GBA, Genesis family, 32X, Saturn, TurboGrafx-16, Neo Geo Pocket and Arcade cores from source, tuned for the chip, instead of using prebuilt ones. Works with `--update`. |
| | `STEAMLING_IMAGE_PKG_CACHE=1` | Keep every installed package in `/var/cache/pacman/pkg` (several GB; for rolling packages back offline on test devices) |
| | `STEAMLING_NOEXTRACT=` | Keep package documentation (left out by default; the value is pacman's `NoExtract` list) |
| | `STEAMLING_FIRMWARE_SKIP=` | Keep firmware for every Qualcomm platform (by default, about 430 MB for platforms no Steamling board uses is left out, now and on updates) |
| | `STEAMLING_FIRMWARE_SKIP_OTHER=` | Keep firmware a Snapdragon handheld can't load: desktop GPUs, Intel Wi-Fi, cameras, NPU and network cards, and Qualcomm PCIe and router Wi-Fi other than the WCN7850 (about 400 MB, left out by default, now and on updates) |

**Build behavior**

| Flag | Variable | Effect |
|---|---|---|
| `--jobs N` | `JOBS=N` | Parallel jobs for the kernel build (default: all cores) |
| | `STEAMLING_CCACHE=off` | Compile packages without the ccache in `build/cache/ccache-pkg` (`STEAMLING_CCACHE_SIZE` sets its limit, 20G by default) |
| `--no-sd-image` | `SD_IMAGE=off` | Stop at the finished rootfs (`make rootfs`) |
| `--update` | `STEAMLING_UPDATE=1` | Build only the kernel and changed packages, no rootfs or image (`make update`); see [updating a handheld from your own build](updating-from-your-pc.md) |
| `--publish` | `STEAMLING_PUBLISH=1` | Afterwards, publish every package newer than the repo, both trees (`make publish-changed`; see [publishing.md](publishing.md#every-release-after-that)). Run as yourself, usually with `--update`. |
| `--clean` | | Delete the SM8550 build (packages, kernel, image, build chroot) and stop. Shared packages and the download cache stay; `make clean` removes all build output. |
| `--no-seed` | `STEAMLING_SEED=off` | Compile every package instead of downloading published ones first |
| `--no-host-setup` | `STEAMLING_HOST_SETUP=off` | Stop when host packages are missing instead of installing them |
| `--no-status-bar` | `STEAMLING_STATUS_BAR=off` | Plain output, without the status line |

**Base**

| Flag | Variable | Effect |
|---|---|---|
| | `STEAMLING_BASE_SNAPSHOT=live` | Build from Arch Linux ARM's live repos and latest tarball instead of the frozen base. Nothing to host, but every build gets whatever ALARM has that day. Put it in `config/local.conf` to keep it. | <!-- docs-check: allow -->
| `--build-base` | | Cut your own frozen base, upload it, then build against it ([own-base.md](own-base.md)). Without it, builds use the pinned base. |

### Watching a build

The bottom row of the terminal shows the step, what it's doing (which package is compiling), the
time so far, and an estimate of time left and finish time. The terminal title shows the same, for
other tabs. From another shell in the checkout:

```sh
make status                                  # every step: its time, or its estimate
make watch                                   # the same, redrawn every 2 s until the build ends
```

Estimates come from how long each step and package took last time on this machine (kept in
`build/progress/`), and from the same checks steps use to skip work. The first build's estimate is
a rough guess, and says so; from the second build on it's close.

## Building just a package

Test a change without a full image: build the package, copy it over, install it.

```sh
sudo make packages PKG="steamling-branding"                  # -> build/localrepo/<soc|shared>/
scp build/localrepo/shared/steamling-branding-*.pkg.tar.* deck@steamling:/tmp/
ssh -t deck@steamling 'sudo pacman -U /tmp/steamling-branding-*.pkg.tar.*'
```

- Log in as `deck`; root can't log in over SSH.
- A package that needs other Steamling packages to build (`steamling-steam` needs `gamescope`)
  finds them in `build/localrepo/`, so build those first. After one full build they're all there.
- To send everything you rebuilt at once, see
  [Updating a handheld from your own build](updating-from-your-pc.md).
- [CONTRIBUTING.md](../../CONTRIBUTING.md) covers testing and submitting a change.

## Space and time

Rough times on a recent 8-core x86_64 PC, with about **100 GB free**:

| Step | First time | After that |
|---|---|---|
| `make kernel` | 20–40 minutes | Nothing if `kernel/<soc>/` is unchanged; a few minutes for a small patch |
| `make build` | 1–3 hours under qemu with packages published (many more hours compiling everything for a new chip) | Only changed packages, using ccache |
| `make sd-image` | 10–20 minutes | The same |

An aarch64 host is faster for the package and rootfs steps.

| Cache | Where | Notes |
|---|---|---|
| Kernel objects | `build/kernel/<soc>/linux-obj` | Kept between builds. `make trim` deletes them and the source trees to free space; the next kernel build compiles everything. |
| Package ccache | `build/cache/ccache-pkg` | Up to 20 GB. Comes from the base, which carries ccache; on an older base without it, the build says so and compiles without it. |

## Upstream mirrors (optional)

`make mirrors` keeps bare clones of the upstreams this tree patches or tracks (Mesa, gamescope, the
kernel, ROCKNIX and the rest of `config/mirrors.list`) in `build/mirrors/`, refreshed on every run.
No build reads them; they're for rebasing patches and seeing what upstream changed. On a Windows
checkout, run `scripts/mirrors.ps1` instead.
