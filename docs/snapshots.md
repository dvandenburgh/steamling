![The steamling reaching up to catch an update parcel floating down on a parachute, beside a handheld installing an update](images/headers/updating.png)

# Snapshots and rolling back an update

Before every update, Steamling saves a copy of the system, called a snapshot. If an update breaks
something, one button and a restart put the system back.

> [!NOTE]
> Rolling back never touches your games, your saves or anything else in your home folder, such as
> Steam's and the emulators' settings. Only the system goes back, including the kernel if the update
> changed it. Settings kept with the system, like Governor's and the Wi-Fi networks you've saved, go
> back to how they were before the update.

Snapshots are taken for every update, however you install it: Governor, Steamling Updater,
`sudo pacman -Syu`, or [your own build](building/updating-from-your-pc.md). If storage is nearly
full, the snapshot is skipped; the update still installs, but can't be undone.

## Roll back

Use whichever still works:

| Where | How | Can go back |
|---|---|---|
| **Game mode** | **Governor → System → Roll Back Last Update**. Check what it will restore, confirm, then **Restart Now**. | The last update only |
| **Desktop mode** | **Steamling Tools → Roll back the last update...**. Pick a snapshot, confirm, restart. Use this if Steam or Governor is what broke. | Any snapshot |
| **Terminal** | `sudo steamling-rollback` (see below) | Any snapshot |
| **Volume buttons** | [Hold both while it starts](#if-it-starts-but-the-screen-stays-dark). Works with a dark screen. | The last update, then one further back each time |

Booted from the SD card with Steamling also on internal storage? **Roll back the INTERNAL
install...** in Steamling Tools does the same for the internal copy.

```sh
steamling-snapshots list          # snapshots you can go back to
steamling-snapshots status        # which is running, which boots next, free space
sudo steamling-rollback           # go back to the newest snapshot (asks first)
sudo steamling-rollback --to 0003 # go back to snapshot 0003
sudo steamling-rollback --yes     # don't ask (for scripts)
sudo steamling-rollback --internal --to 0003  # roll back the internal install, from the SD card
sudo steamling-snapshots prune    # delete old snapshots now (updates do this on their own)
```

### Good to know

- Each snapshot is a complete system, so `--to` jumps straight there. You can jump forward too, to
  a newer snapshot.
- Changed your mind? Roll back again. The system you left is kept until the next rollback.
- Between a rollback and its restart, updates and installs are refused. Restart first.
- After a rollback, Governor's System tab shows **System Was Rolled Back** and hides the rollback
  button. Your next update clears it.
- Snapshot times are in your local time.

## Factory reset

Steam's **Settings → System → Factory Reset** works on Steamling. It puts the handheld back as it
was on its first day:

| Part | After a factory reset |
|---|---|
| **The system** | Back to the factory snapshot, taken on the first start and kept for good. (On a handheld that had Steamling before this feature, "first day" is the day that update was installed.) |
| **Your home folder** | Emptied: Steam accounts, games on internal storage, saves and settings. The Steam client is kept, so it doesn't download again. |
| **The microSD card** | Untouched. If Steam doesn't list its games after you sign in, add the card in Steam's storage settings. |

The handheld restarts and shows Steam's first-run setup, like a new handheld.

> [!CAUTION]
> There's no undo. Back up saves that aren't in Steam Cloud first.

The factory snapshot is never deleted, so it keeps old system files that updates replaced. Worth
knowing if space is tight.

## If it starts but the screen stays dark

After a bad update the handheld may be running fine with nothing on the screen. The fan, the sound
or the buttons' rumble can give it away. The volume buttons can take the update back, with nothing
on the screen:

1. Turn the handheld on **without holding anything** (a volume button held at power-on opens the
   bootloader's menu or Android instead). Count to 20.
2. **Hold both volume buttons.** After 2 seconds you feel a short buzz. Let go now if you didn't
   mean to; nothing happens.
3. **Keep holding** for 6 more seconds, until one long buzz. Let go: it rolls back the last update
   and restarts by itself, within a minute.

| You feel | It means |
|---|---|
| One short buzz | Both buttons are seen. Keep holding to roll back, or let go to cancel. |
| One long buzz | It's rolling back. Let go and wait for the restart. |
| Three short buzzes | It couldn't roll back: there's no older snapshot, or an update is being installed. |

It works for the first 3 minutes after the handheld starts. Still dark? Do it again to go one update
further back.

**With [SSH](governor.md#remote-access) turned on**, you can also roll back from a PC on the same
network, a minute after the handheld started:

```sh
ssh -t deck@steamling 'sudo steamling-rollback'
ssh -t deck@steamling 'sudo reboot'
```

If `steamling` isn't found, use the handheld's IP address, which your router lists.

If neither works, the handheld may not be starting at all; use the steps below.

## If the handheld won't start after a kernel update

**Steamling on internal storage:** start Steamling from an SD card, then roll the internal copy back
from there: **Steamling Tools → Roll back the INTERNAL install...**, or

```sh
sudo steamling-rollback --internal
```

**Steamling on an SD card:** each kernel update keeps the previous kernel as `KERNEL.bak`. Put it
back from a PC:

1. Turn the handheld off and put the SD card in your PC.
2. On the small drive with the `KERNEL` file, rename `KERNEL` to `KERNEL.bad`, then `KERNEL.bak`
   to `KERNEL`. (Leave `KERNEL.md5` as it is; nothing checks it at the start.)
3. Eject the card, put it back and start the handheld. The old kernel runs with the newer system,
   so Wi-Fi or sound may not work, but it starts. Run `sudo steamling-rollback` to bring the rest of
   the system back in step.
