![The steamling holding out a microSD card towards a handheld](images/headers/install.png)

# Install to internal storage

Copy Steamling from the SD card onto the handheld's own storage. Games and menus load faster, and
the card is free for games. This page also covers uninstalling, and putting the handheld back the
way it came.

> [!NOTE]
> You need OpenABL installed and Steamling running from an SD card first. See
> [Install Steamling](install.md).

| Task | Start from |
|---|---|
| [Install](#install) | Steamling on the SD card |
| [Uninstall](#uninstall) | The OpenABL menu, or Steamling on the SD card |
| [Clean reinstall](#clean-reinstall) | Steamling on a new SD card |
| [Restore the stock bootloader](#restore-the-stock-bootloader) | Android |

## The OpenABL menu

Hold **Volume −** while powering on to open it. The volume keys move, the power key selects.

| Setting | Choices | What it does |
|---|---|---|
| **Boot mode** | **Linux**, **Android** | What starts at power-on. Linux is Steamling. |
| **Boot source** | **Auto**, **Internal**, **SD card**, **USB** | Where Steamling starts from. Auto picks internal storage if Steamling is there, otherwise the card. |
| **Volume up at boot** | Usually **Android** | What starts if you hold **Volume +** at power-on, without changing **Boot mode**. |
| **Uninstall CFW** | | Removes Steamling from internal storage. CFW means custom firmware. |

On the older ROCKNIX ABL, **Boot source** is called **Switch boot source**. To move to OpenABL,
open **Steamling Tools → Bootloader: install or update to …** in desktop mode, or run
`steamling-update-abl`.

## Install

> [!WARNING]
> **This erases Android's apps and data.** The installer takes space from Android, and Android
> wipes its storage the next time it starts. Android still works afterwards, like after a factory
> reset. Back up anything you want to keep.

Before you start:

- **Start Steamling from the SD card.** The installer copies the running system.
- **Everything on the card has to fit** on internal storage, games and ROMs included, after
  Android's share. The installer checks first and tells you how much to free up. If needed, move
  games or ROMs off the card and put them back afterwards.
- **Keep the handheld plugged in.**

Then:

1. Switch to desktop mode and open **Steamling Tools → Install or remove internal Steamling…**.
2. Choose how much storage Android keeps.
3. Wait until the window says it's done. Don't turn the handheld off before then.

![The Steamling Installer copying the system to internal storage in desktop mode](images/install-internal-progress.jpeg)

**From a terminal:**

```sh
# Show the partition plan without changing anything
steamling-install-internal --dry-run

# Install. It asks how much space Android keeps, then shrinks Android's partition and copies
# the running system across. The copy takes several minutes from a slow card.
steamling-install-internal

# Without questions
steamling-install-internal --yes --userdata-gib 16
```

| Option | Meaning |
|---|---|
| `--dry-run` | Print the plan, change nothing. Also shows how much the card holds and the largest Android size that still fits. |
| `--yes`, `-y` | Don't ask for confirmation. |
| `--userdata-gib N` | Leave Android N GiB. |
| `--device /dev/sdX` | The internal storage device. Default `/dev/sda`. |

> [!CAUTION]
> If the install fails after the **Repartitioning** step, don't start Steamling from internal
> storage. Run **Remove, restore Android** in Steamling Tools (or `steamling-uninstall-internal`)
> to clear the half-finished copy, fix the error, and install again.

### Start from internal storage

Installing doesn't change where the handheld starts from. Power off, open the OpenABL menu and set
**Boot source** to **Internal**.

![The older ROCKNIX ABL menu with Switch boot source highlighted (OpenABL calls it Boot source)](images/abl-switch-boot-source.jpeg)

Set it back to **SD card** any time to start from the card. That changes nothing on either one.

### Use the SD card for games

Formatting the card erases the Steamling copy on it. Before you format:

1. **Check that Steamling starts from internal storage.** After formatting, there's nothing to fall
   back on until you write a new card.
2. **Copy your bootloader backups off the card:** `abl_a.img`, `abl_b.img` and any
   `steamling-abl-backup/` folder. They're your only way back to the stock bootloader.

Then, in Steam, open **Settings → Storage**, select **MicroSD Card** and pick **Format SD Card**.
It takes about a minute. **Governor → Files → [SD card](governor.md#sd-card)** does the same.

![Steam formatting the microSD card](images/steam-format-sd-card.jpeg)

The card then shows up under **Storage**, next to the internal drive.

![Steam's Storage page listing the internal drive and the freshly formatted microSD card](images/steam-storage-sd-card.jpeg)

When you install a game, pick **MicroSD Card** as the location. To make it the default, select it
under **Storage** and press **X**.

![Steam's install dialog offering the internal drive or the microSD card](images/steam-install-to-sd-card.jpeg)

> [!TIP]
> Have a spare card? Format that one for games and keep the Steamling card as a rescue card.

## Uninstall

> [!WARNING]
> **This erases Android's apps and data.** Uninstalling gives the space back to Android, and
> Android wipes its storage the next time it starts. Back up anything you want to keep.

### From the OpenABL menu (recommended)

Hold **Volume −** at power-on and select **Uninstall CFW**. It removes Steamling from internal
storage and gives the space back to Android. No SD card needed.

The ROCKNIX ABL before v1.1.7 has no **Uninstall CFW**; use the SD card method below.

![The older ROCKNIX ABL menu with Uninstall CFW highlighted (same entry in OpenABL)](images/abl-uninstall-cfw.jpeg)

### From a Steamling SD card

Steamling can't remove itself while running from internal storage, so start it from a card:

1. In the OpenABL menu, set **Boot source** to **SD card** and start Steamling.
2. In desktop mode, open **Steamling Tools → Install or remove internal Steamling… → Remove,
   restore Android**.

From a terminal:

```sh
steamling-uninstall-internal --dry-run     # show the plan
steamling-uninstall-internal
```

It takes the same `--dry-run`, `--yes` and `--device` options as the installer, and refuses to run
if the running system is on the target device.

## Clean reinstall

Normal updates install over the internet, so you rarely need this. It's for starting fresh from a
new image:

1. Write the new image to an SD card, set **Boot source** to **SD card**, and start Steamling.
2. In desktop mode, open **Steamling Tools → Install or remove internal Steamling… → Reinstall
   Steamling**. It removes the old internal copy and copies the card's system over. (From a
   terminal: `steamling-uninstall-internal`, then `steamling-install-internal`.)
3. Set **Boot source** back to **Internal**.

## Restore the stock bootloader

Uninstalling Steamling leaves OpenABL in place. Android starts normally with it, so this is only
needed to put the handheld back exactly as it came from the factory.

You need the `abl_a.img` and `abl_b.img` backups made when OpenABL (or the ROCKNIX ABL) was first
installed:

| You installed with | The backup is |
|---|---|
| `backup_abl.sh` in Android ([install guide](install.md#2-install-the-bootloader-openabl)) | In the `openabl` folder (or `rocknix_abl`) on Android's internal storage, unless installing to internal storage wiped it. Use the copy you saved to your PC. |
| `steamling-update-abl` or Steamling Tools | In `/flash/openabl/`, and in `steamling-abl-backup/` on the SD card if one was in. It's only the stock bootloader if that was the first time the bootloader was replaced. |

> [!IMPORTANT]
> Keep the handheld plugged in. If writing the bootloader is interrupted, or the wrong file is
> written, you'll need a PC to fix it.

1. **Start Android.** If Steamling is on internal storage, [uninstall it](#uninstall) first, or
   Android has no room. Then set **Boot mode** to **Android**, or hold **Volume +** at power-on.
2. Put the `openabl` folder at the top of Android's internal storage (copy it from a Steamling
   card if needed). Copy `abl_a.img` and `abl_b.img` into it, next to the scripts. The names must
   match exactly, or the script stops without writing anything.
3. Open **Settings → Handheld Settings → Advanced → Run Script as Root**, go into the folder and
   run `restore_backup_abl.sh`.
4. Reboot. The handheld is back on its factory bootloader.

After this the handheld can't start Steamling. To get it back,
[install OpenABL](install.md#2-install-the-bootloader-openabl) again.
