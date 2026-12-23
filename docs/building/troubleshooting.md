![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Build troubleshooting

The errors a build is most likely to hit, by the message you see. Search this page for words from
your error (Ctrl+F) and follow its fix.

> [!TIP]
> Run `make check` in the `steamling` folder before building. Any line that doesn't say `ok`
> points at the problem.

| Section | Covers |
|---|---|
| [Host setup](#host-setup) | Packages, qemu, Rust, filesystems, memory |
| [Firmware and kernel](#firmware-and-kernel) | Patches, ROCKNIX sync, the kernel package |
| [Packages](#packages) | Long compiles, the build chroot, stale packages, the Arch archive |
| [SD image](#sd-image) | Loop devices, root |

## Host setup

### `Package 'qemu-user-static' has no installation candidate`

**Cause:** On Ubuntu 26.04 and later it's only a placeholder name, so apt refuses the whole command
(which is why `make check` then also reports the cross compiler missing).

**Fix:** Update this checkout and run `make host-setup` again; it installs `qemu-user-binfmt`
instead. By hand, use the apt line in [linux-host.md](linux-host.md#1-host-packages) with
`qemu-user-binfmt` in place of `qemu-user-static`.

### `sudo: effective uid is not 0, is /usr/bin/sudo on a file system with the 'nosuid' option set ...`

Also: `error binfmt qemu-aarch64 has flags 'POF', without C: sudo in the build chroot cannot gain root.`

**Cause:** The qemu-aarch64 registration lacks the `C` flag, so `makepkg`'s `sudo` can't become
root in the ARM build chroot. Debian and Ubuntu (WSL included) register it that way.

**Fix:** [The qemu binfmt C flag](linux-host.md#3-the-qemu-binfmt-c-flag-x86_64-hosts).

### `error no enabled aarch64 binfmt handler on x86_64`

Also: `error cross-building on x86_64 needs /usr/bin/qemu-aarch64-static, the qemu the aarch64 binfmt handler runs`

**Cause:** qemu-user isn't installed, or isn't registered with the kernel.

**Fix:** Install your distro's qemu package from [linux-host.md](linux-host.md#1-host-packages)
(on Arch, `qemu-user-static-binfmt` registers it; on Ubuntu 26.04 and later, `qemu-user-binfmt`).
`systemd-binfmt` registers it at boot, so on WSL make sure
[systemd is running](wsl.md#1-install-wsl-and-ubuntu).

### `error cross-building on x86_64: need aarch64-linux-gnu-gcc (or set CROSS_COMPILE)`

**Cause:** `make kernel` needs the aarch64 cross compiler on an x86_64 host.

**Fix:** Install it from [linux-host.md](linux-host.md#1-host-packages). A toolchain with another
prefix works with `CROSS_COMPILE=<prefix>-`.

### `error missing required tool: pahole` (or another tool)

**Fix:** Install your distro's host packages. The less obvious ones:

| Tool | Package |
|---|---|
| `pahole` | `dwarves` (`pahole` on Arch) |
| `sgdisk` | `gdisk` (`gptfdisk` on Arch) |
| `bsdtar` | `libarchive-tools` on Debian/Ubuntu |

### `no Rust toolchain for the kernel` or `the kernel can't use this Rust toolchain`

**Cause:** Since Linux 7.4, Waydroid's binder driver is written in Rust, so `make kernel` needs
rustc, the Rust library source and bindgen.

**Fix:** Run `make host-setup`, or install the Rust packages in
[linux-host.md](linux-host.md#1-host-packages). To see exactly what the kernel objects to:
`make -C build/kernel/sm8550/linux-src O=../linux-obj ARCH=arm64 rustavailable`.

### `this kernel failed its boot test`

**Cause:** Before a kernel is packaged, `make kernel` starts it in a virtual machine with the
handheld's own boot options and loads its modules. This one hung, crashed or had a module that
doesn't fit it. On a handheld it would have stopped at the maker's logo. The last lines it printed
are above the error, and the kernel is kept in `build/kernel/<soc>/out.failed`.

**Fix:** Undo the last change under `kernel/` and build again. To run the test on its own:
`scripts/test-kernel.sh IMAGE "BOOT OPTIONS"`.

### `checkout filesystem v9fs: build from a Linux filesystem instead`

Shown by `make check`; the filesystem name varies.

**Cause:** The checkout is on a Windows drive (`/mnt/c/...`) or another filesystem without Unix
permissions.

**Fix:** Clone again under your Linux home (`~/steamling`). See
[wsl.md](wsl.md#3-clone-inside-linux-not-on-c).

### `btrfs (make sd-image) MISSING in this kernel`

Shown by `make check`.

**Fix:** `make sd-image` formats the root partition as btrfs. Try `sudo modprobe btrfs`; on WSL,
run `wsl --update` and `wsl --shutdown` in PowerShell.

### `gcc: fatal error: Killed signal terminated program cc1`

**Cause:** The host ran out of memory.

**Fix:** Close other programs, add swap, or lower the kernel build's parallelism
(`sudo JOBS=4 make kernel`). On WSL, raise the limits in
[`.wslconfig`](wsl.md#2-give-wsl-enough-memory-and-disk).

## Firmware and kernel

### `error patch failed to apply: .../kernel/<soc>/patches/...`

**Cause:** `make kernel` applies every file under `kernel/<soc>/patches/`, tracked or not. Changes
git doesn't know about are usually left by an older `make sync` that pulled ROCKNIX's newer patch
stack into `kernel/`.

**Fix:** Restore the committed tree and build again:

```sh
git checkout -- kernel/sm8550 && git clean -fd kernel/sm8550
make image
```

### `error ROCKNIX device dir not found: ...`

**Cause:** Your own ROCKNIX checkout (`../distribution` or `DISTRIBUTION_DIR`) lacks this SoC's
device dir.

**Fix:** Add `projects/ROCKNIX/devices/<SOC>` to its sparse checkout, or move it aside so
`make sync` fetches the pinned commit into `vendor/distribution` itself.

### `error could not fetch https://github.com/ROCKNIX/... at ...`

**Cause:** `make sync` can't reach GitHub, or a proxy is in the way.

**Fix:** Check with `git ls-remote https://github.com/ROCKNIX/distribution`. No build step needs
`make sync`, so an image still builds without it.

### Many changes under `kernel/` after `make sync`

**Cause:** `make sync` ran with `STEAMLING_SYNC_SCOPE=all` and moved the committed kernel to what
the ROCKNIX checkout holds.

**Fix:** `git checkout -- kernel/` (and `git clean -fd kernel/` for added files), then a plain
`make sync`.

### `error linux-steamling-<soc> not in [steamling] — run 'make kernel' first`

**Fix:** `make build` packages `make kernel`'s output. Run `sudo make kernel`, then
`sudo make build`.

## Packages

### `make pending` lists `mesa`, `gamescope`, an emulator or another big package

Not an error. `make build` will compile it, and under qemu that can take hours. On a first build,
every package the repo doesn't have at your checkout's version is listed (for a chip with nothing
published, all of them). Later, it means the version changed: a `git pull` brought a newer recipe,
or you changed it. It compiles once per version.

### `error still mounted under .../build/pkgbuild-root-<soc>, not wiping it`

**Cause:** An interrupted build left the package chroot's mounts in place, including a bind mount
of the host's `/dev`.

**Fix:** Reboot (on WSL, `wsl --shutdown`), check `findmnt | grep pkgbuild-root` prints nothing,
and build again.

> [!CAUTION]
> Never delete anything under `build/` while those mounts are there: `rm -rf` follows the `/dev`
> bind mount and removes the host's device nodes. `make clean` refuses for the same reason.

### `error chroot base upgrade failed — refusing to build against a stale base`

**Cause:** The build chroot couldn't reach the frozen base on
[Steamling/base](https://github.com/Steamling/base) (or Arch Linux ARM's mirrors, on a live base
build).

**Fix:** Run it again when the network is back.

### `STALE ARTIFACT WILL SHIP` at the end of `make packages`

**Cause:** A package failed to build, and an older copy is still in `build/localrepo/`, so the image
or update would ship that older version with no other error.

**Fix:** Scroll up to the package's first error and fix it, or rebuild it alone with
`sudo make packages PKG=<name>`.

### A download from `archive.archlinux.org` hangs or fails

**Cause:** fex-emu, fex-rootfs and steamling-turnip-x86 are built from old x86 Arch packages only
the Arch Linux Archive keeps. The build uses Steamling's own copies first
([publishing.md](publishing.md#copies-of-the-arch-linux-archive-files)), so this only happens for a
file not saved there yet, usually right after a version pin moved.

**Fix:** If the archive is down, ship the copies you already built: add this to `config/local.conf` <!-- docs-check: allow -->

```sh
STEAMLING_KEEP_PKGS="fex-emu fex-rootfs steamling-turnip-x86"
```

Remove it once the archive answers, and run
`sudo make packages PKG="fex-emu fex-rootfs steamling-turnip-x86"`.

### `make packages` lists the packages, then `make: *** [Makefile:...: packages] Error 2`

**Cause:** Older checkouts failed this way when `build/localrepo/<soc>/` or `shared/` was empty,
even though every package built.

**Fix:** Update your checkout. The built packages are fine.

## SD image

### `error loop partitions /dev/loopNp1/p2 did not appear`

**Cause:** The kernel made no partition devices for the image's loop device. This happens in
containers (Docker, Podman, systemd-nspawn) that don't pass `/dev` through.

**Fix:** Build on the host itself, or directly in WSL2. On a host, load the loop module
(`sudo modprobe loop`).

### `error must run as root (chroot/mount needed): try 'sudo make <target>'`

**Fix:** `packages`, `build` and `sd-image` need root, and the docs run `kernel` with `sudo` too, so
everything under `build/` has one owner. `check`, `pending` and `sync` don't.
