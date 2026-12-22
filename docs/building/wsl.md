![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Building on Windows with WSL2

WSL2 (Windows Subsystem for Linux) runs a real Linux system inside Windows 10 and 11, so a Windows
PC builds Steamling exactly like a Linux PC. The [build guide](README.md) covers the basics; this
page has the Windows details. [linux-host.md](linux-host.md) has the rest.

## 1. Install WSL and Ubuntu

In PowerShell **as administrator**:

```powershell
wsl --install -d Ubuntu-24.04
wsl --update
```

Reboot if asked, open **Ubuntu 24.04** from the Start menu and create your Linux user.

**systemd must be running**; the build needs one of its services. It's on by default with Ubuntu
24.04 on an up-to-date WSL. To check, run this in Ubuntu:

```sh
ps -p 1 -o comm=        # systemd
```

If it prints `init`, add this to `/etc/wsl.conf` in Ubuntu, run `wsl --shutdown` in PowerShell and
reopen Ubuntu:

```ini
[boot]
systemd=true
```

## 2. Give WSL enough memory and disk

WSL2 gets half the PC's RAM by default. Parts of the build need more, and running out shows as a
random "Killed" error. On a 16 GB PC, save this as `.wslconfig` in `C:\Users\<you>\` (in Notepad,
set "Save as type" to "All files" so it doesn't add `.txt`):

```ini
[wsl2]
memory=12GB
swap=16GB
```

Then run `wsl --shutdown` and reopen Ubuntu. Still running out? Build with `JOBS=4 ./build.sh`.

| Disk | Details |
|---|---|
| **Space** | The virtual disk lives on `C:` and grows with the build. It needs about 100 GB free. |
| **Another drive** | Run `wsl --shutdown`, then `wsl --manage Ubuntu-24.04 --move D:\WSL\Ubuntu` in an administrator PowerShell. |

## 3. Clone inside Linux, not on C:

```sh
cd ~ && git clone https://github.com/Steamling/steamling && cd steamling
```

> [!IMPORTANT]
> Don't build from `/mnt/c/...` (your `C:` drive). Windows filesystems break the build and are
> many times slower. `make check` warns on its `checkout filesystem` line.

To edit from Windows, open `\\wsl.localhost\Ubuntu-24.04\home\<you>\steamling`, or run `code .` in
Ubuntu for VS Code. To keep your main clone on Windows, see
[Editing on Windows, building in WSL](#editing-on-windows-building-in-wsl).

## 4. Host packages and the qemu flag

```sh
make host-setup
```

It installs the Ubuntu packages from [linux-host.md](linux-host.md#1-host-packages) and adds the
`C` flag Ubuntu leaves off the qemu registration ([why](linux-host.md#3-the-qemu-binfmt-c-flag-x86_64-hosts)).
The fix survives `wsl --shutdown` and reboots. It ends with `make check`: every host line should
say `ok`, including `btrfs (make sd-image)`.

If btrfs shows `MISSING`, run `wsl --update` and `wsl --shutdown` in PowerShell, and check again.

## 5. Build

The same as on any Linux host (see the [Quick start](advanced.md#quick-start)):

```sh
./build.sh                                   # -> build/image/sm8550/steamling-sm8550-sd.img
./build.sh --ssh                             # the same with SSH on
```

The bottom row shows the step and time left; `make watch` in a second Ubuntu tab shows every
step's progress.

A `wsl --shutdown` or Windows Update reboot stops the build. Run `./build.sh` again: finished
packages are kept, and the kernel build resumes with what it already compiled.

## 6. Flash the image from Windows

Copy the image where Windows can open it:

```sh
cp build/image/sm8550/steamling-sm8550-sd.img /mnt/c/Users/<you>/Downloads/
```

Flash it with **balenaEtcher** or **Rufus**, then follow the [install guide](../install.md).
Explorer can also reach it at `\\wsl.localhost\Ubuntu-24.04\home\<you>\steamling\build\image\sm8550\`.

## Editing on Windows, building in WSL

To work in a Windows clone (say `C:\Users\<you>\Git\steamling`), keep a second clone in WSL that
builds from it. Link them once:

```sh
cd ~/steamling
git remote add win /mnt/c/Users/<you>/Git/steamling
```

Then, after committing on Windows:

```sh
git fetch win && git checkout -B dev win/dev      # use your branch name
```

Only commit in the Windows clone, so the WSL clone never has work to lose. Build output (`build/`,
`vendor/`) stays in WSL, untouched by the checkout.
