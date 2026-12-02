![The steamling holding out a microSD card towards a handheld](images/headers/install.png)

# Install Steamling to internal storage (and uninstall)

Steamling starts from the SD card at first. Copying it to the handheld's own storage (its
"internal storage") makes games and menus load faster, and frees the card for games. This page
covers that, how to remove it again, and how to put the handheld back exactly the way it came.

> **Install OpenABL first** if you have not already: see the [install guide](install.md).
> Steamling needs it to start, and it's what lets you pick between the internal copy and the SD
> card from a menu.

## The boot menu

Everything below uses OpenABL's menu, so here's how it works first. **Hold Volume −** while
powering on to open it. **The volume keys move up and down** and the **power key selects**. The
settings that matter here:

- **Boot mode**: what starts when you turn the handheld on, **Linux** (that's Steamling) or
  **Android**.
- **Boot source**: where Steamling starts from: **Auto** (internal storage if it's there,
  otherwise the card), **Internal**, **SD card** or **USB**.
- **Volume up at boot**: what starts instead if you hold **Volume +** while turning it on, without
  changing the normal choice (usually **Android**).

Two entries do the work in this guide: **Boot source**, and **Uninstall CFW** ("CFW" means custom
firmware, which here is Steamling).

These menus are OpenABL's. If your device still has the older ROCKNIX ABL, the names are a little
different (**Switch boot source** instead of **Boot source**). To move to OpenABL, switch to desktop
mode and use **Steamling Tools → Bootloader: install or update to …** (or run
`steamling-update-abl` in a terminal).

---

## Install to internal

> ⚠️ **This erases Android's apps and data.** To make room, the installer takes space away from
> Android, and Android wipes its own storage the next time it starts. Android still works
> afterwards, but it's like a factory reset: your apps, logins and files on it are gone. Back up
> anything you care about first.

Start Steamling **from the SD card** for this: the installer copies the system you're running
onto internal storage.

**Everything on the Steamling card has to fit on internal storage**, Steam games and ROMs
included, in the space Android doesn't keep. The installer checks this before it changes anything,
and tells you how much to free up if it doesn't fit. If so, uninstall some games or move ROMs off
the card first, and put them back once Steamling is on internal storage.

Switch to desktop mode, open **Steamling Tools → Install or remove internal Steamling…**, choose
how much storage Android gets to keep, and let it run. Keep the handheld plugged in, and don't turn
it off until the window says it's done.

![The Steamling Installer copying the system to internal storage in desktop mode](images/install-internal-progress.jpeg)

Or, if you prefer a terminal:

```bash
# 1. dry-run - prints the exact partition plan, makes NO changes. Review it.
steamling-install-internal --dry-run

# 2. for real. It asks how much space Android keeps (or pass --userdata-gib N), shrinks
#    Android's partition, makes room for Steamling, then copies the running system across.
#    The copy is the slow part: several minutes from a slow SD card.
steamling-install-internal
#   non-interactive equivalent:
#   steamling-install-internal --yes --userdata-gib 16
```
Flags: `--dry-run`, `--yes`/`-y`, `--userdata-gib N`, `--device /dev/sdX` (default `/dev/sda`).
The dry run prints how much the SD holds and the largest Android size that still fits it.

If the install stops with an error partway through (after the step called "Repartitioning"),
**don't** start Steamling from internal storage. Use **Remove, restore Android** in Steamling Tools
(or `steamling-uninstall-internal`) to clear the half-finished copy, fix what the error says, and
install again.

### Then tell OpenABL to use it

Installing doesn't change where Steamling starts from: the handheld still starts from the SD card.
Turn it off, hold **Volume −** while turning it on to open the menu, and set **Boot source** to
**Internal**.

![The older ROCKNIX ABL menu with Switch boot source highlighted (OpenABL calls it Boot source)](images/abl-switch-boot-source.jpeg)

Set it back to **SD card** whenever you want to start from the card again; that doesn't change
anything on either one.

### Using the SD card for games afterwards

Once the handheld boots from internal storage, the Steamling card is free to become game storage.
Formatting it erases the Steamling system on it, so first:

- **Make sure Steamling starts from internal storage.** Once the card is formatted, a broken
  internal copy has nothing to fall back on until you write a new Steamling card.
- **Copy your bootloader backups off the card.** `abl_a.img`, `abl_b.img` and any
  `steamling-abl-backup/` folder are your only way back to the stock bootloader. Your PC or
  Android's internal storage are both fine.

Then format it from Steam: **Settings → Storage**, select the **MicroSD Card**, and pick
**Format SD Card**. It takes about a minute. (**Governor → Files → SD card** does the
same thing; see [SD card](governor.md#sd-card).)

![Steam formatting the microSD card](images/steam-format-sd-card.jpeg)

When it's done, the card shows up under **Storage** next to the internal drive, empty and ready.

![Steam's Storage page listing the internal drive and the freshly formatted microSD card](images/steam-storage-sd-card.jpeg)

From then on, installing a game asks where it should go. Pick **MicroSD Card** there, or select
the card under **Storage** and press **X** to make it the default.

![Steam's install dialog offering the internal drive or the microSD card](images/steam-install-to-sd-card.jpeg)

If you have a spare card, you can also keep the Steamling card as a rescue card and format the
spare instead.

---

## Uninstall from internal

> ⚠️ **This erases Android's apps and data too.** Removing Steamling gives the space back to
> Android, and Android wipes its own storage the next time it starts. It's like a factory reset, so
> back up anything you care about first.

### From the boot menu (recommended)

OpenABL has this built in. On a ROCKNIX ABL older than v1.1.7 there is no *Uninstall CFW* entry,
so use the SD-card path below instead.

Hold **Volume −** while turning the handheld on and select **Uninstall CFW**. It deletes Steamling
from internal storage and gives all the space back to Android in one step. No SD card needed.

![The older ROCKNIX ABL menu with Uninstall CFW highlighted (same entry in OpenABL)](images/abl-uninstall-cfw.jpeg)

### From a running Steamling SD

Steamling can't remove itself from internal storage while it's running from there, so start it
from a Steamling SD card for this. Set **Boot source** to **SD card** in the OpenABL menu, start
Steamling, switch to desktop mode, and use **Steamling Tools → Install or remove internal
Steamling… → Remove, restore Android**. Or, in a terminal:

```bash
steamling-uninstall-internal --dry-run     # review the plan
steamling-uninstall-internal
```
It removes Steamling's parts of internal storage and gives the space back to Android. Flags: `--dry-run`, `--yes`/`-y`, `--device /dev/sdX` (default `/dev/sda`). It refuses to
run if `/` is on the target device, as a guard.

---

## Put a *new* version on internal (clean reinstall)

You don't need this for normal updates, which install over the internet. It's for starting fresh
from a new card:

1. Write the new image to an SD card, set **Boot source** to **SD card** in the OpenABL menu, and
   start Steamling from the card.
2. In desktop mode, open **Steamling Tools → *Install or remove internal Steamling…* → Reinstall
   Steamling**. It removes the old copy from internal storage and copies the card's system over.
   (In a terminal, that's `steamling-uninstall-internal` followed by `steamling-install-internal`.)
3. Set **Boot source** back to **Internal**.

---

## Restoring the stock bootloader

Removing Steamling doesn't put the original bootloader back: OpenABL stays until you write your
backup over it. Keeping OpenABL is mostly harmless (Android starts as normal), but if you want the
handheld exactly as it came from the factory, this is the last step. It needs the `abl_a.img` / `abl_b.img` backup you were
told to make (and copy off the device) when you first flashed OpenABL (or the ROCKNIX ABL before it).

Where your backup is, depending on how you flashed:

- **Android's `backup_abl.sh`** (the [install guide](install.md#2-install-the-bootloader-openabl) steps): it wrote
  `abl_a.img` + `abl_b.img` into the kit folder on Android internal storage (`openabl/`, or
  `rocknix_abl/` on cards made before October 2026) - gone if you have since
  installed to internal, so use the copy you were told to keep off the device.
- **`steamling-update-abl` / Steamling Tools**: it saved the bootloader it replaced to
  `/flash/openabl/` and, when an SD card was mounted, copied it to `steamling-abl-backup/` on that
  card. Note this is only *stock* if that run was the first time the device's bootloader was ever
  replaced.

Then, from Android:

1. **Start Android.** If Steamling is on internal storage, remove it first (**Uninstall CFW**
   above), or Android has no room to come back. Then set the menu's **Boot mode** to
   **Android**, or hold **Volume +** while turning the handheld on.
2. Put the `openabl` folder in the main folder of Android's internal storage if it isn't there any more
   (copy it off a Steamling SD card, same as during install), and **copy your `abl_a.img` and
   `abl_b.img` backups into it**, next to the scripts. The file names matter: the script looks for
   exactly `abl_a.img` and `abl_b.img`, and stops without writing anything if either is missing.
3. Open **Settings → Handheld Settings → Advanced → Run Script as Root** (on Retroid handhelds;
   other brands put it elsewhere), go into that folder,
   and run **`restore_backup_abl.sh`**.
4. Reboot. The device is back on its factory bootloader and boots Android the way it shipped.

> ⚠️ Keep the handheld plugged in while you do this. If writing the bootloader is interrupted, or
> the wrong file is written, you'll need a PC to fix the handheld.

After this, the handheld can't start Steamling any more, because Steamling needs OpenABL. To get
Steamling back, install OpenABL again ([install guide](install.md#2-install-the-bootloader-openabl)).
