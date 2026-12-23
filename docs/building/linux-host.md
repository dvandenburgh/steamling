![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Building on a Linux host

Any recent x86_64 or aarch64 Linux works as a build host. On Windows, use [wsl.md](wsl.md), which
builds on this page.

| Requirement | Why |
|---|---|
| **Root** | The build uses chroots and loop devices. |
| **About 100 GB free** | Sources, packages and images |
| **The packages below** | Compilers, image tools, and qemu on x86_64 |

## 1. Host packages

**Quickest:** `make host-setup`. It installs everything below on Debian/Ubuntu, Fedora or Arch
family distros (using `sudo`), and on x86_64 applies the [qemu flag fix](#3-the-qemu-binfmt-c-flag-x86_64-hosts)
when needed. To install by hand:

**Ubuntu / Debian:**

```sh
sudo apt install build-essential bc flex bison python3 git rsync patch dwarves libssl-dev libelf-dev \
  cpio zstd xz-utils curl libarchive-tools parted gdisk dosfstools btrfs-progs ccache jq shellcheck \
  gcc-aarch64-linux-gnu qemu-user-static qemu-system-arm rustc-1.97 rust-1.97-src bindgen-0.71 libclang-dev
```

**Fedora:**

```sh
sudo dnf install make gcc bc flex bison python3 git rsync patch dwarves openssl-devel elfutils-libelf-devel \
  cpio zstd xz curl bsdtar parted gdisk dosfstools btrfs-progs ccache jq ShellCheck \
  gcc-aarch64-linux-gnu qemu-user-static-aarch64 qemu-system-aarch64-core rust rust-src bindgen-cli clang-devel
```

**Arch Linux:**

```sh
sudo pacman -S --needed base-devel bc python git rsync pahole cpio zstd xz curl libarchive \
  parted gptfdisk dosfstools btrfs-progs ccache jq shellcheck aarch64-linux-gnu-gcc qemu-user-static qemu-user-static-binfmt \
  qemu-system-aarch64 rust rust-src rust-bindgen clang
```

**Notes by distro and host:**

| Case | What to change |
|---|---|
| **Rust (all)** | The kernel needs Rust for Waydroid's binder driver: any rustc from 1.85 and bindgen from 0.71. |
| **Ubuntu 24.04** | Its plain `rustc` and `bindgen` are too old, so the command uses the versioned packages. If apt can't find them, `apt search rustc-1.` lists what your release has. |
| **Ubuntu 26.04 and later** | There's no versioned bindgen: use `bindgen` in place of `bindgen-0.71`. `qemu-user-static` is only a placeholder there: use `qemu-user-binfmt`. |
| **aarch64 hosts** | Leave out the cross compiler and the `qemu-user` packages; everything runs natively. |
| **`qemu-system` (all)** | `make kernel` starts every kernel once in a virtual machine and won't package one that doesn't start. |
| **Optional** | `ccache` makes `make kernel` recompile only what changed. `jq` and `shellcheck` are only for `make check`, which skips their tests without them. |

`make host-setup` handles all of these cases for you.

## 2. Check the host

```sh
make check
```

Besides checking the tree, it reports what an image build needs from this host:

```
  host arch                                    x86_64 (kernel cross-compiles, chroots run under qemu-user)
  cross compiler                               aarch64-linux-gnu-gcc ok
  qemu aarch64 binfmt                          POCF ok
  kernel boot test                             qemu-system-aarch64 ok
  checkout filesystem                          ext2/ext3 ok
  btrfs (make sd-image)                        ok
```

Fix any `MISSING` or `lacks C` line before building.

## 3. The qemu binfmt `C` flag (x86_64 hosts)

On x86_64, the ARM chroot's programs run through qemu-user, registered with the kernel's
`binfmt_misc`. In the package-build chroot, `makepkg` installs dependencies with `sudo`, which can
only become root if that registration has the **`C`** (credentials) flag. **Debian and Ubuntu
register qemu-aarch64 without it** (`POF`), and the build stops with:

```
error binfmt qemu-aarch64 has flags 'POF', without C: sudo in the build chroot cannot gain root.
```

`make host-setup` fixes this. By hand, re-register it with `C` added. A file in `/etc/binfmt.d/`
named like the distro's file in `/usr/lib/binfmt.d/` replaces it, across reboots and updates:

```sh
src="$(grep -l ':qemu-aarch64:' /usr/lib/binfmt.d/*.conf | head -n 1)"; echo "${src}"
sed 's/:\([A-Z]*\)$/:\1C/' "${src}" | sudo tee "/etc/binfmt.d/$(basename "${src}")"
sudo systemctl restart systemd-binfmt
grep flags /proc/sys/fs/binfmt_misc/qemu-aarch64      # flags: POCF
```

> [!WARNING]
> Only do this when `make check` says `lacks C`. On a registration that already has it, the `sed`
> adds a second `C`.

## 4. Build

See the [Quick start](advanced.md#quick-start). In short:

```sh
./build.sh                                   # -> build/image/<soc>/steamling-<soc>-sd.img
```

`make image` does the same, and `./build.sh --help` lists the options. Step by step:

```sh
sudo make seed && sudo make kernel && make pending
sudo make build && sudo make sd-image
```

## Notes

- **Keep the checkout on a Linux filesystem** (ext4, btrfs, xfs). The chroots need Unix owners,
  modes and device nodes, and the kernel tree needs case-sensitive names. `make check` flags a
  checkout on NTFS, FAT or a Windows drive.
- **Your own ROCKNIX checkout** at `../distribution` is used by `make sync` instead of the pinned
  commit, and `STEAMLING_SYNC_SCOPE=all make sync` also refreshes the committed kernel inputs in
  `kernel/<soc>/` from it. That's how the kernel pin moves; a normal build needs neither.
- **The build chroot** (`build/pkgbuild-root-<soc>/`) is made once, reused, and remade when the
  pinned base changes. If it breaks, check nothing is mounted inside it (`findmnt | grep
  pkgbuild-root` prints nothing; on WSL, `wsl --shutdown` clears leftovers), then remove only it:
  `sudo rm -rf build/pkgbuild-root-<soc>`. `make clean` removes much more: the kernel build and
  every package in `build/localrepo/`.

> [!CAUTION]
> `rm -rf` follows bind mounts. Never skip the `findmnt` check before removing the build chroot.
