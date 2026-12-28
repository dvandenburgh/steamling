![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Your own base

Steamling is built from two sets of packages: the ones it builds itself (kernel, Mesa, gamescope,
its tools) and everything else, from Arch Linux ARM. The second set is the **base**. Arch Linux ARM
changes daily, so Steamling uses a frozen snapshot of it: every build and handheld gets exactly the
same versions.

Steamling's base is on [Steamling/base](https://github.com/Steamling/base), and builds use it with
no setup. This page is for:

- **cutting a newer base**, when it's time to move Steamling forward, and
- **hosting your own base** for a fork, so it only moves when you move it.

| Requirement | Details |
|---|---|
| **A build machine** | Already set up ([Linux host](linux-host.md) or [WSL](wsl.md)), plus fish, which the script is written in: `sudo apt install fish` or `sudo pacman -S fish` |
| **Public storage** | A few GB. GitHub releases (free; what Steamling uses), or anything [rclone](https://rclone.org) uploads to with a public web address, such as Cloudflare R2 |
| **Time** | The script builds everything twice. On x86_64 every ARM program runs through qemu, so the first build takes hours. |

## 1. Set up storage

### GitHub

1. Create a public repo for the base (Steamling's is `Steamling/base`). Tick **Add a README**:
   releases need a commit to hang off.
2. Install the GitHub CLI (`sudo apt install gh`, or `sudo pacman -S --needed github-cli`) and log
   in with an account that can write to the repo:

   ```fish
   gh auth login
   ```

The script makes the releases. A GitHub release holds at most 1,000 files, and a base has more
(each package has a signature), so it's spread over `base`, `base-2` and so on; the current one
fits in two. pacman is told about all of them. Some file names get `_` where Arch Linux ARM's have
`:` or `+`, which GitHub doesn't allow; the packages and signatures are untouched.

### Cloudflare R2 (or other rclone storage)

1. Create a bucket (say `steamling`) and allow public access, through Cloudflare's `r2.dev` address
   or your own domain. Note the address, such as `https://pub-1234.r2.dev`.
2. Create an R2 API token with read and write access to the bucket.
3. Run `rclone config` and add a remote called `r2` of type **Amazon S3 / Cloudflare R2**, with the
   token's keys and the account's endpoint.
4. Check: `rclone lsf r2:steamling` runs without an error.

## 2. Settings

Your settings go in `config/local.conf`, which git never commits, so a Wi-Fi password there stays <!-- docs-check: allow -->
on your machine. Every build reads it first. Start from the example:

```fish
cp config/local.conf.example config/local.conf
```

Then add where the base goes:

| Storage | Lines |
|---|---|
| GitHub | `STEAMLING_BASE_GITHUB=Steamling/base` |
| R2 | `STEAMLING_BASE_RCLONE_REMOTE=r2:steamling/repo/base` and `STEAMLING_BASE_URL=https://pub-1234.r2.dev/repo/base` |

The rest of the file is optional and explained in it: ccache, and first-start settings such as
Wi-Fi, SSH, time zone and root password.

## 3. Cut the base and build

From the Steamling folder:

```fish
scripts/own-base.fish
```

Or start it from `./build.sh`, whose options then apply to both builds:

```fish
./build.sh --build-base --ssh
```

A plain `./build.sh` never touches the base. To see whether a new base could be cut today without
starting one, run `make base-check`. Instead of `local.conf`, you can pass `--github
Steamling/base`, or `--remote` and `--url`, to `scripts/own-base.fish`.

| Step | What the script does |
|---|---|
| 1 | Checks the machine has what it needs, including qemu |
| 2 | Points `config/steamling.conf` at your storage |
| 3 | Compares what Steamling's packages need with what Arch Linux ARM has today. It takes a minute, and finds what would otherwise stop the build hours in. |
| 4 | Builds everything against live Arch Linux ARM (`make image`) |
| 5 | Freezes exactly what that build installed, uploads it and pins the config to it (`make snapshot`). On GitHub it uploads as `base-next` and takes over only once every file is up, so nothing ever sees half a base. |
| 6 | Checks your public address serves the new base |
| 7 | Builds everything again, from the frozen base |

If a step fails, fix it and run the same command; finished work isn't redone, and an interrupted
upload carries on. The base is labelled with the date. Once a run has frozen its base, a rerun goes
on with that one, even on a later day. To finish an upload that was cut off on another day, pass
that day's label (`--id 20261025`), or it cuts a fresh base.

When it's done, commit what it changed. It prints the exact command, which looks like this:

```fish
git add config/steamling.conf packages/shared/steamling-base-lock/steamling-base.lock packages/soc/cemu/PKGBUILD
git commit -m "base: our own snapshot"
```

**Publish soon after.** Handhelds that use the package repo get the new base with their next update,
but Steamling's own packages built for it only once you publish them (`make publish-changed`).

### What it checks before anything goes up

If one of Steamling's own packages didn't build against the new base, step 5 stops and names it. The
build itself goes on without it, so look further up in the output for what went wrong.

### What it checks for handhelds

A handheld moves to a new base by updating, not by being flashed again, and that can go wrong in two
ways that an image never shows. Step 5 checks for both before anything is uploaded:

- **A library moved.** When the base brings a new version of, say, Boost, every program that uses it
  has to be built again, and handhelds only fetch a package again when its version number goes up.
  The script raises `pkgrel` in those `PKGBUILD`s for you, and the second build uses the new numbers.
- **A package was dropped.** It stays on handhelds that have it, and if it insists on an old version
  of something, pacman refuses the whole update. The script stops, and shows the line to add to
  `packages/shared/steamling-base-lock/PKGBUILD` that removes it. Add it and run the command again.

Every build after that uses your base. To move it forward (for a newer Plasma or Mesa, say), run
the script again. The previous base is kept as `base-prev`, so the last release can still be
rebuilt.

**ccache and android-tools.** A live build installs ccache in the package build environment, and
the snapshot keeps everything a build installed, so your base carries ccache and rebuilds get
faster. `android-tools` (adb and fastboot) is in the extras every base hosts
(`config/packages/base-extras.list`), so `sudo pacman -S android-tools` works on a handheld.

## 4. Build the image

`make image` (or `./build.sh`) leaves the SD card image at
`build/image/sm8550/steamling-sm8550-sd.img`. Write it to a microSD card with balenaEtcher, Rufus or
`dd`, and follow the [install guide](../install.md). To update a handheld that already runs
Steamling, see [Updating a handheld from your own build](updating-from-your-pc.md).

No separate image tool is needed. Arch's `archiso` makes live installer ISOs for x86_64 PCs, not SD
images for ARM handhelds. Steamling's build is the ARM equivalent: it unpacks Arch Linux ARM's base
system, installs packages like `pacstrap` would (running ARM programs through qemu), adds the kernel
and settings, and writes a partitioned image.

## FAQ: could desktop mode be XFCE instead of KDE?

It could, but it wouldn't speed up games. Game mode and desktop mode never run at once: switching
ends one before starting the other, so no KDE program runs while you play.

Desktop mode uses **Plasma Mobile** because it's built for small touch screens: big touch targets,
an on-screen keyboard, and it handles the RP6's sideways-mounted screen. XFCE could be added as
another choice (Steamling already lets you pick between installed desktops), but it would be real
work:

- XFCE still runs on X11 (its Wayland support is partial), and Steamling's session switcher only
  starts Wayland desktops.
- Screen rotation, touch input and an on-screen keyboard would each need setting up.

The gain would be a smaller image, fewer updates and a lighter desktop while in desktop mode. To
check what runs while you game, connect over SSH during a game and look:

```sh
ps -eo rss,comm --sort=-rss | head -20
systemctl --user list-units --state=running
```

Anything from KDE in that list is a bug worth fixing, whichever desktop is used.
