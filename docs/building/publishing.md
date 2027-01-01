![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Publishing packages and images

For whoever puts out Steamling releases. Building for your own handheld doesn't need any of this.

| What | Published to | Made with |
| --- | --- | --- |
| The frozen Arch Linux ARM base | [Steamling/base](https://github.com/Steamling/base) releases | `./build.sh --build-base` ([own-base.md](own-base.md)) |
| Steamling's packages (kernel, Mesa, gamescope, Governor…) | [Steamling/packages](https://github.com/Steamling/packages) releases | `./build.sh --update --publish`, or `make stage` and `make publish` |
| SD card images | The [steamling](https://sourceforge.net/projects/steamling/) project on SourceForge, linked from a draft release on [Steamling/steamling](https://github.com/Steamling/steamling/releases) | `make publish-image` |

> [!IMPORTANT]
> Run everything here as yourself, never with `sudo`. Your GitHub and SourceForge logins and your
> signing key live in your account.

## The package repo

Handhelds update Steamling's packages from two pacman repos, each one release of
Steamling/packages:

| pacman repo | Release | Holds |
|---|---|---|
| `[steamling]` | `sm8550` | Packages tuned for the SM8550 |
| `[steamling-shared]` | `shared` | Everything else |

### One-time setup

1. **Log in to GitHub** with an account that can write to Steamling/packages:

   ```sh
   gh auth login
   ```

2. **Make a signing key.** Handhelds only install packages signed with it:

   ```sh
   gpg --quick-gen-key 'Steamling Packaging <you@example.com>' ed25519 sign 2y
   ```

   **Back up `~/.gnupg`.** If the key is lost, every handheld has to be given a new one by hand.

3. **Tell the build about the key.** Put its email in `config/local.conf`: <!-- docs-check: allow -->

   ```sh
   STEAMLING_REPO_GPG_KEY=you@example.com
   ```

   Then export the public key into the tree, where images and `steamling-base` pick it up, and
   commit it (it's public):

   ```sh
   gpg --export --armor you@example.com > packages/shared/steamling-base/steamling-repo.gpg
   ```

### First publish (forks only)

Steamling's trees are already up. A fork's own repo has nothing live to compare against, so each
tree goes up straight from the build:

```sh
STEAMLING_PUBLISH_FROM=localrepo make publish
STEAMLING_PUBLISH_FROM=localrepo make publish-shared
```

Then point builds at the repo in `config/steamling.conf`:

```sh
: "${STEAMLING_REPO_URL:=https://github.com/Steamling/packages/releases/download}"
```

In the same commit, bump `pkgrel` in `packages/shared/steamling-base/PKGBUILD`, and publish
`steamling-base` the normal way (below). It carries the address and key, so a handheld flashed
before the repo existed adds the repo when it installs it. That first update has to come from your
PC ([Updating a handheld from your own build](updating-from-your-pc.md)); after that it updates
itself.

A handheld you've updated from your PC keeps its sections pointing at the PC. Switch it with:

```sh
sudo steamling-base repo
sudo pacman -Syu
```

### Every release after that

```sh
./build.sh --update --publish
```

- `--update` builds only the kernel and changed packages, with no image.
- `--publish` then publishes every package that's new or newer than the repo, `[steamling]` first,
  then `[steamling-shared]`.
- It runs the same checks as the manual way, so a package that would break an install stops it
  before anything uploads.
- It checks your GitHub login and signing key before building, so it won't fail hours in.
- If the build is already done, `make publish-changed` does just the publishing.

**Manually**, naming the packages:

```sh
make stage PKG="mesa gamescope"
make publish
```

| Target | Does |
|---|---|
| `make stage` | Copies what's live, swaps in the named packages, and checks the result installs |
| `make publish` | Signs and uploads it |
| `make stage-shared`, `make publish-shared` | The same for shared packages |
| `DROP="name"` | Removes a package from the repo (`--publish` never does) |

To hand a package back to `[steamling-base]`, use `DROP="name"` once the first repo still
serving that name on each affected device has a strictly newer version. This lets existing
devices pick up the replacement on their next `pacman -Syu`.

> [!IMPORTANT]
> A published file must never change. Bump `pkgrel` for every rebuild, or `make stage` refuses.

## Copies of the Arch Linux Archive files

fex-rootfs, steamling-turnip-x86 and fex-emu are built from old x86 Arch packages pinned to exact
versions, which only [archive.archlinux.org](https://archive.archlinux.org/) keeps. When it's down,
they can't build, so Steamling keeps copies in the `sources` release of Steamling/packages, and the
build looks there first.

After a build that downloaded something new from the archive (the first, or after a pin moved):

```sh
make publish-sources
```

It only uploads files whose checksum matches their PKGBUILD, so the copies are exactly Arch's, and
skips what's already there. If it lists files missing from the build's cache, rebuild the packages
it names while the archive is up, and run it again.

## SD card images

An image is several GB, past GitHub's 2 GiB file limit, so it goes to SourceForge and the GitHub
release links to it.

**One-time setup:**

1. Add an SSH key to your SourceForge account (**Account Settings → SSH Settings**). No key yet?
   Make one with `ssh-keygen -t ed25519` and paste in `~/.ssh/id_ed25519.pub`.
2. Put your SourceForge username in `config/local.conf`: <!-- docs-check: allow -->

   ```sh
   STEAMLING_IMAGE_SOURCEFORGE_USER=your-sourceforge-username
   ```

**Each release:**

1. Bump the version and codename in `packages/shared/steamling-base/steamling-os-release`, then
   build the image and try it on a handheld.
2. Run:

   ```sh
   make publish-image
   ```

   It compresses the image to `.img.xz`, uploads it and its `.sha256` to a folder named after the
   version on SourceForge, and makes a **draft** release on Steamling/steamling with a download
   link.
3. Write "What's new" on the draft and press **Publish**. Nothing is public until you do.
4. On SourceForge, click the **i** beside the new image and make it the default download.
