![The steamling reaching up to catch an update parcel floating down on a parachute, beside a handheld installing an update](images/headers/updating.png)

# Updating Steamling

Steamling updates itself over the internet. You never need to reinstall for a new version.

## How to update

| Where | How |
|---|---|
| **Game mode** | **Governor → System → Check for Updates**, then **Install Updates** ([System tab](governor.md#system)) |
| **Desktop mode** | The **Steamling Updater** app |
| **Terminal** | `sudo pacman -Syu` |

All three do the same thing. Keep the handheld charged while it installs, and restart when it
finishes.

These update on their own:

| What | How it updates |
|---|---|
| Steam | Updates itself and tells you when one is ready |
| Decky | Offers its own updates |
| Games | Through Steam, as usual |

> [!NOTE]
> Decky 4 and later only run on Steam's newest interface, and Decky 3 only on the one before it.
> If Decky updates itself to a version your Steam can't run, Steamling puts the right one back at
> the next restart, or as soon as Steam updates. A newer Decky that fits is kept.

## What an update covers

| Part | Comes from | Updates |
|---|---|---|
| **Steamling's own parts**: kernel, graphics drivers, game mode, Governor, emulators and the rest | [Steamling/packages](https://github.com/Steamling/packages) | Whenever a new version is out |
| **Everything else** | Arch Linux ARM, frozen as [Steamling/base](https://github.com/Steamling/base) | Only when a Steamling release moves it forward, so a working handheld stays working |

An installed handheld gets everything through updates. A new image is only for setting up a
handheld from scratch.

**Cleanup.** When Steamling stops needing a package it installed earlier, the first start after the
update removes it, unless something else still needs it. The list, with reasons, is
`/usr/share/steamling/retired-packages`; `journalctl -u steamling-retire` shows what was removed.
A [snapshot](snapshots.md) is taken first, so this can be undone.

## If an update goes wrong

Every update takes a snapshot first. **Roll Back Last Update** in Governor's System tab puts the
system back. [Snapshots and rollback](snapshots.md) has other ways, and what to do if the handheld
won't start.

## Older handhelds

A handheld set up from your own build before the package repo existed (November 2026) can't update
itself yet. Either:

- write a current image to the card (this erases it; back up saves first), or
- switch it over without erasing anything: see
  [Switching an older handheld to the package repo](building/updating-from-your-pc.md#switching-an-older-handheld-to-the-package-repo).

To try your own build on a handheld before publishing it, see
[Updating a handheld from your own build](building/updating-from-your-pc.md).

## Steam's update channels

Steam's **Settings → System → Beta Participation** has two:

| Setting | What it does on Steamling |
|---|---|
| **Steam Client Update Channel** | Switches Steam between **Steam Stable** and **Steam Beta**. Steam restarts on the channel you pick and stays on it. |
| **OS Update Channel** | Always **stable**. Steam's system update check isn't used; Steamling updates come through Governor. |

![Steam's Beta Participation settings: OS Update Channel on stable and Steam Client Update Channel on Steam Stable](images/steam-settings-update-channel.jpeg)
