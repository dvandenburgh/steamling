![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Publishing packages and images

This page is for whoever puts out Steamling releases. Building for your own handheld doesn't need
any of it.

Three things get published, each to its own place:

| What | Where | Made with |
| --- | --- | --- |
| The frozen Arch Linux ARM base | [Steamling/base](https://github.com/Steamling/base) releases | `./build.sh --build-base` ([own-base.md](own-base.md)) |
| Steamling's own packages (kernel, Mesa, gamescope, Governor...) | [Steamling/packages](https://github.com/Steamling/packages) releases | `./build.sh --update --publish`, or `make stage` and `make publish` (below) |
| SD card images | the [steamling](https://sourceforge.net/projects/steamling/) project on SourceForge, linked from a draft release on [Steamling/steamling](https://github.com/Steamling/steamling/releases) | `make publish-image` (below) |

Everything here runs as you, never with `sudo`: the logins for GitHub, SourceForge and your signing
key live in your account.

## The package repo

Handhelds update Steamling's own packages from two pacman repos: `[steamling]`, one per chip family
because those packages are tuned for the chip, and `[steamling-shared]` for everything that's the
same on every handheld. On GitHub each is one release of Steamling/packages, named after its
folder: `sm8550`, `sm8250` and so on, and `shared`.

### One-time setup

1. **Log GitHub in**, with an account that can write to Steamling/packages:

   ```bash
   gh auth login
   ```

2. **Make a signing key.** Handhelds only install packages signed with it:

   ```bash
   gpg --quick-gen-key 'Steamling Packaging <you@example.com>' ed25519 sign 2y
   ```

   Back up `~/.gnupg` somewhere safe. If the key is lost, every handheld has to be told about a
   new one by hand.

3. **Tell the build about the key.** Put its email in `config/local.conf`: <!-- docs-check: allow -->

   ```sh
   STEAMLING_REPO_GPG_KEY=you@example.com
   ```

   and export the public half into the repo, where images and the `steamling-base` package pick
   it up:

   ```bash
   gpg --export --armor you@example.com > packages/shared/steamling-base/steamling-repo.gpg
   ```

   That file is public; commit it.

### The first publish

Steamling's `sm8550` and `shared` trees are already up, so this is only for a chip family's first
packages, or a fork's own repo. There's nothing live to compare against the first time, so each
tree goes up straight from the build's own packages:

```bash
STEAMLING_PUBLISH_FROM=localrepo make publish
STEAMLING_PUBLISH_FROM=localrepo make publish-shared
```

Do the first line once per chip family you build (`make publish DEVICE=sm8250` and so on). Then
point builds at the repo by setting this in `config/steamling.conf`, and commit it:

```sh
: "${STEAMLING_REPO_URL:=https://github.com/Steamling/packages/releases/download}"
```

Bump `pkgrel` in `packages/shared/steamling-base/PKGBUILD` in the same commit and publish
`steamling-base` the normal way (below). That package carries the address and the key, and a
handheld that was flashed before the repo existed adds the repo when it installs it. That first
update has to come from your PC ([Updating a handheld from your own build](updating-from-your-pc.md)); after that it updates
itself.

A handheld you've been updating from your PC already has `[steamling]` sections pointing at it,
and those are left alone. Once the repo is up, switch it over with:

```bash
sudo steamling-base repo
sudo pacman -Syu
```

### Every release after that

The quick way builds what changed and publishes it in one go:

```bash
./build.sh --update --publish
```

`--update` builds only the kernel and the packages that changed, with no new SD image. `--publish`
then compares what was built with the repo and publishes every package that's new or newer, the
chip family's `[steamling]` tree first and then `[steamling-shared]`. It goes through the same
checks as the step-by-step way below, so a package that would break an install stops it before
anything is uploaded. Run it as yourself: it checks your GitHub login and signing key before the
build starts, so it won't fail hours in. If the build is already done, `make publish-changed`
does just the publishing part.

To do every chip family in one go, add `--all`:

```bash
./build.sh --all --update --publish
```

It runs the same build and publish for each family in turn. The shared packages go out with the
first family that has something newer, so they're published once.

Step by step, naming the packages yourself:

```bash
make stage PKG="mesa gamescope"
make publish
```

`make stage` copies what's live, swaps in only the packages you named and checks the result can
actually be installed on every family. `make publish` signs and uploads it. Shared packages go the
same way with `make stage-shared` and `make publish-shared`. `DROP="name"` takes a package out of
the repo, which `--publish` never does.

A published file must never change: bump `pkgrel` for every rebuild, or `make stage` refuses.

## Copies of the Arch Linux Archive files

fex-rootfs, steamling-turnip-x86 and fex-emu are built from old x86 Arch packages pinned to exact
versions, and [archive.archlinux.org](https://archive.archlinux.org/) is the only place those are
kept. When it's down, those packages can't build. So Steamling keeps its own copies, in the
`sources` release of Steamling/packages, and the build looks there first.

After a build that downloaded something new from the archive (the first one, or after a version
pin moved), save the files it fetched:

```bash
make publish-sources
```

It only uploads a file whose checksum matches its PKGBUILD, so the copies are exactly Arch's, and
it skips what's already there. If it lists files that aren't in the build's cache, rebuild the
packages it names while the archive is up and run it again.

## SD card images

An image is several GB, past GitHub's 2 GiB limit for a release file, so it goes to SourceForge
and the GitHub release links to it.

One-time setup:

1. Add an SSH key to your SourceForge account (**Account Settings → SSH Settings**). Make one
   with `ssh-keygen -t ed25519` if you don't have one, and paste in `~/.ssh/id_ed25519.pub`.
2. Put your SourceForge username in `config/local.conf`: <!-- docs-check: allow -->

   ```sh
   STEAMLING_IMAGE_SOURCEFORGE_USER=your-sourceforge-username
   ```

Then, once an image is built and you've tried it on a handheld:

```bash
make publish-image
```

That compresses the image to `.img.xz`, uploads it and its `.sha256` to a folder named after the
version on SourceForge, and makes a **draft** release on Steamling/steamling with a download link
for that chip family. Run it again for each family you build; their links sit side by side. The
version and codename come from `packages/shared/steamling-base/steamling-os-release`, so bump
those first for a new release.

Nothing is public until you finish it yourself: write "What's new" on the draft and press
**Publish**. On SourceForge, click the **i** next to the newest image and make it the default
download, so the big green button gets it.
