![The steamling reaching up to catch an update parcel floating down on a parachute, beside a handheld installing an update](images/headers/updating.png)

# Updating Steamling

Steamling updates itself over the internet, so you never need to set it up again for a new
version. There are three ways to run an update, and they all do the same thing:

- **Governor → System → Check for Updates** in game mode, then **Install Updates**
  ([more about the System tab](governor.md#system))
- the **Steamling Updater** app in desktop mode
- `sudo pacman -Syu` in a terminal, if you're used to Arch Linux

Restart when it finishes so everything takes effect. Keep the handheld charged or plugged in while
an update installs.

Some things update on their own: the Steam client updates itself and tells you when one is ready,
Decky offers its own updates, and games update through Steam as usual.

Decky 4 and later only run on Steam's newest interface, and Decky 3 only on the one before it, so
Steamling keeps the Decky that fits the Steam you have. If Decky updates itself to a version your
Steam can't run, Steamling puts the right one back at the next restart, or as soon as Steam itself
updates. A newer Decky that does fit is kept.

## What an update covers

- **Steamling's own parts**: the core of the system (the kernel), the graphics drivers, Steam's
  game mode, Governor, the emulators and the rest. These update whenever a new version is out.
- **Everything else**: the rest of the system comes from Arch Linux ARM. Steamling keeps it on a
  fixed, tested set of versions, so it only changes when a new Steamling release moves it
  forward, not every day. That keeps a working handheld working.

You don't need to write a new image to your card for a new release: an installed handheld gets
everything through updates. A new image is only for setting up a handheld from scratch.

Updates also tidy up after themselves. When Steamling stops needing something it installed
earlier, the first start after the update removes it, as long as nothing else on the handheld
still needs it. The list, with the reason for each, is
`/usr/share/steamling/retired-packages`, and `journalctl -u steamling-retire` shows what was
removed. As with any update, a [snapshot](snapshots.md) is taken first, so a removal can be undone.

## If an update goes wrong

Every update takes a snapshot of the system first. If something breaks, **Roll Back Last Update**
in Governor's System tab puts the system back the way it was before the update.
[Snapshots and rollback](snapshots.md) has the other ways to do it, and what to do if the handheld
won't start.

## Handhelds set up before the package repo

If you set up your handheld from your own build before the package repo existed (November 2026),
it can't update itself yet. Either write a current image to the card (which erases it, so back up
your saves first), or switch it over without erasing anything, as
[Switching an older handheld to the package repo](building/updating-from-your-pc.md#switching-an-older-handheld-to-the-package-repo)
shows.

If you build Steamling yourself and want to try your own build on a handheld before it's
published, see [Updating a handheld from your own build](building/updating-from-your-pc.md).

## Steam's update channel

Steam's **Settings → System → Beta Participation** has two drop-downs:

- **Steam Client Update Channel** switches the Steam client between **Steam Stable** and
  **Steam Beta**. Steam restarts onto the channel you pick, and it stays on it across reboots.
- **OS Update Channel** always reads **stable** and has nothing else to pick. Steam's own system
  update check isn't connected to Steamling: Steamling's updates come through Governor → System,
  as above.

![Steam's Beta Participation settings: OS Update Channel on stable and Steam Client Update Channel on Steam Stable](images/steam-settings-update-channel.jpeg)
