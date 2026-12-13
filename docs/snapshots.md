![The steamling reaching up to catch an update parcel floating down on a parachute, beside a handheld installing an update](images/headers/updating.png)

# Snapshots and rolling back an update

Before every update, Steamling saves a copy of the system called a snapshot. If an update breaks
something, you can put the system back the way it was with one button (or one command) and a
restart.

**Rolling back never touches your games, saves or settings.** Only the system itself goes back.
If the update brought a new kernel (the core of the system, which talks to the hardware), the old
kernel comes back too.

If your storage is nearly full, the snapshot is skipped. The update still installs, you just
can't undo that one.

That covers every update, whichever way you install it: Governor's System tab, Steamling Updater,
`sudo pacman -Syu`, or your own build from your PC
([Updating a handheld from your own build](building/updating-from-your-pc.md)).

## Rolling back

There are three ways to do it. They all do the same thing, so use whichever one still works:

- **In game mode:** open the Quick Access Menu, go to **Governor**, then the
  **System** tab, and press **Roll Back Last Update**. It shows what will be restored. Confirm,
  then press **Restart Now**. This button only ever undoes the most recent update.
- **In desktop mode:** open **Steamling Tools** and pick *Roll back the last update...*. This
  lists every snapshot, newest first. Pick one, confirm, and restart when it asks. Use this one
  if Steam or Governor is the thing that broke.
  (If you booted from the SD card and also have Steamling on internal storage, *Roll back the
  INTERNAL install...* does the same for the internal copy.)
- **In a terminal** (Konsole in desktop mode, or SSH from a PC):

```bash
steamling-snapshots list          # show the snapshots you can go back to
steamling-snapshots status        # which one is running, which boots next, free space
sudo steamling-rollback           # go back to the newest snapshot (asks first)
sudo steamling-rollback --to 0003 # go back to snapshot 0003
sudo steamling-rollback --yes     # don't ask first (for scripts)
sudo steamling-rollback --internal --to 0003  # roll back the internal install, from the SD card
sudo steamling-snapshots prune    # delete old snapshots now (updates do this on their own)
```

### Good to know

- Each snapshot is a complete copy of the system, so `--to` jumps straight to that snapshot. You
  don't have to step back one update at a time.
- You can also jump forward. If you rolled back and want the newer system again, roll "back" to
  the newer snapshot.
- Changed your mind about a rollback? Roll back again. The system you left behind is kept until
  the next rollback, in case you want to look at it.
- Between a rollback and the restart that finishes it, updates and installs are refused. Restart
  first, then update.
- After a rollback, Governor's System tab shows a *"System Was Rolled Back"* note and hides the
  rollback button, because you're already on the older system. Your next update clears the note
  and brings the button back.
- Snapshot times are shown in your local time.

## Factory Reset

Steam's own **Factory Reset** (Settings, then **System**) works on Steamling too. It puts the
handheld back the way it was on its first day:

- **The system** goes back to the factory snapshot. That's a snapshot Steamling takes the first
  time it starts and then keeps for good. On a handheld that already had Steamling before this
  feature arrived, "first day" means the day that update was installed.
- **Your home folder** is emptied: Steam accounts and sign-in, games on internal storage, saves,
  settings and anything else you put there. The Steam client itself is kept, so Steam starts
  again without having to download itself.
- **The microSD card is not touched.** Games on it stay. If Steam doesn't list them on its own
  once you're signed in again, add the card in Steam's storage settings.

The handheld restarts, empties the home folder before anything else starts, and then shows
Steam's first-run setup (language, time zone, Wi-Fi), just like a new handheld.

Back up any saves that aren't in Steam Cloud before you do this. There is no undo.

The factory snapshot is never deleted, so it holds on to the parts of the old system that later
updates have replaced. On a handheld with very little free space, that is worth knowing.

## If the handheld won't start after a kernel update

Every kernel update keeps the previous kernel as a file called `KERNEL.bak`. If the handheld
won't start at all and you can't get to a terminal, you can put the old kernel back by hand, from
a PC:

1. Turn the handheld off and take out the SD card. Put it in a card reader on your PC.
   (If Steamling is on internal storage, start Steamling from an SD card instead, and open the
   internal storage's small boot drive from there.)
2. Open the small drive on the card, the one with the `KERNEL` file (Windows, macOS and Linux can
   all read it). Rename `KERNEL` to `KERNEL.bad`, then rename `KERNEL.bak` to `KERNEL`.
3. Make a new `KERNEL.md5` file for it. Don't skip this: OpenABL checks that file and won't start a
   kernel that doesn't match it. Open a terminal in that folder (on Windows, Shift + right-click
   in the folder and pick **Open PowerShell window here** or **Open in Terminal**) and run the line
   for your computer:

   - **Linux:** `md5sum KERNEL > KERNEL.md5`
   - **macOS:** `printf '%s  KERNEL\n' "$(md5 -q KERNEL)" > KERNEL.md5`
   - **Windows** (PowerShell):
     ``"$((Get-FileHash KERNEL -Algorithm MD5).Hash.ToLower())  KERNEL`n" | Set-Content -NoNewline -Encoding ascii KERNEL.md5``

4. Put the card back and start the handheld. The old kernel is now running with the newer system
   around it, so some things (Wi-Fi or sound, for example) may not work, but it starts. Run
   `sudo steamling-rollback` to put the rest of the system back in step with the old kernel.
