# Install Steamling

Put Steamling on a microSD card and start it. Android stays on the handheld and keeps working.
Once Steamling runs, you can [move it to internal storage](install-to-internal.md) for faster
loading.

| Item | Details |
|---|---|
| **Time** | About 15 minutes, once per handheld |
| **You need** | A microSD card (128 GB or larger recommended, 64 GB minimum) and a PC to write it |
| **Handhelds** | Retroid Pocket 6 and Nova. These steps say RP6; on a Nova, pick the Nova instead. |
| **Changes** | Replaces the bootloader with OpenABL. A backup of the original is saved first. |

You don't need to root Android. The handheld has a built-in tool that runs the setup scripts
(**Settings → Handheld Settings → Advanced → Run Script as Root**), and the scripts come on the
Steamling card.

**Terms used on this page**

| Term | Meaning |
|---|---|
| **Image** | One file that holds the whole system. You write it to the card with an app; you don't open it. |
| **Flash** | To write an image onto a card or onto the handheld. |
| **Bootloader** | The program that runs first at power-on and picks which system starts. The stock one only starts Android, so step 2 replaces it with **OpenABL**, which starts Android or Steamling. |

## 1. Write the image to the card

1. On your PC, download the SD card image (`steamling-sm8550-<version>-sd.img.xz`) from the
   [download table](https://github.com/Steamling/steamling/blob/main/README.md#download). One image covers the RP6 and the Nova. Don't unzip
   it.
2. Put the microSD card in your PC.
3. Open [balenaEtcher](https://etcher.balena.io/) (Rufus and Raspberry Pi Imager work too) and
   pick **Flash from file** → the `.img.xz` file, then **Select target** → your SD card, then
   **Flash!**.

> **Caution:**
> Everything on the card is erased. Double-check that the target is the card and not another
> drive.

When it's done, your PC shows a small drive on the card with a `KERNEL` file and an `openabl`
folder. If Windows offers to format other parts of the card, say no: they hold Steamling, and
Windows can't read them.

> **Note:**
> Copying the file onto the card like a photo doesn't work. It has to be written with one of the
> apps above.

## 2. Install the bootloader (OpenABL)

You do this once per handheld, from Android.

> **Important:**
> Charge the handheld to at least 50% first. If it loses power while the bootloader is being
> written, you'll need a PC to fix it.

1. Put the card in and start Android. With Android's **Files** app, copy the `openabl` folder from
   the card to the top of internal storage (next to `Download` and `DCIM`). Cards made before
   October 2026 call it `rocknix_abl`; either works.
2. Open **Settings → Handheld Settings → Advanced → Run Script as Root**, go into the `openabl`
   folder and run `backup_abl.sh`. It saves the stock bootloader as `abl_a.img` and `abl_b.img`
   next to the scripts.
3. **Copy `abl_a.img` and `abl_b.img` to your PC.** Installing to internal storage later wipes
   Android's data, backups included. They're your only way back to the
   [stock bootloader](install-to-internal.md#restore-the-stock-bootloader).
4. In **Run Script as Root**, run `flash_abl.sh`. It installs OpenABL to both bootloader slots
   (A and B). It refuses to run until step 2 has made a backup.

### Check that it worked

Power off, then hold **Volume −** while powering on. The OpenABL menu opens. Its **Device info**
entry should say version **1.2**.

| Device info shows | Do this |
|---|---|
| **1.2** | You're done. Go to step 3. |
| **1.3 or newer** | 1.3 can't start Steamling. Follow [Recovering the bootloader](../4-when-something-is-wrong/recovering-the-bootloader.md) to go back to 1.2. |
| Older than **1.2** | Run `flash_abl.sh` from this card again. Older versions can drop back into the menu while starting Linux. |
| Menu entries **Change boot mode** and **Set the Device** | That's the old ROCKNIX ABL. Run `flash_abl.sh` from this card again. |

Don't install OpenABL 1.3 or newer from anywhere else for now.

### Update OpenABL with fastboot (optional)

For people who use Android's developer tools. With OpenABL already installed and its menu open,
flash the `abl_signed-SM8550.elf` from the card's `openabl` folder from a PC:

```sh
fastboot flash abl_a abl_signed-SM8550.elf
fastboot flash abl_b abl_signed-SM8550.elf
```

## 3. Start Steamling

1. Power off and **put the card in first**. OpenABL reads the card only at power-on, and the list
   of handheld models comes from the card.
2. Hold **Volume −** while powering on. In the menu, the volume keys move and the power key
   selects.
3. Set:

   | Setting | Value |
   |---|---|
   | **Boot mode** | **Linux** |
   | **Boot source** | **SD card** |
   | **Device model** | **Retroid Pocket 6**, or **Retroid Pocket 6 TOP-DPAD** if the D-pad is on top |
   | **ABL mode** (optional) | **Verbose**, to see progress on screen the first time |

   The device model is required. Without one, OpenABL drops back to the menu; the wrong one gives
   a black screen.
4. Pick **Start**.

The menu remembers these settings. From now on the handheld starts Steamling whenever the card is
in. To start Android, set **Boot mode** back to **Android**.

The first start can take several minutes from an SD card. Leave it running.

Steam then walks you through language, time zone and Wi-Fi, restarts once, and shows the sign-in
screen. No network at sign-in? Tap the **Wi-Fi icon** at the top of the screen and connect there.

### If it doesn't start

When **Start** fails, OpenABL returns to its menu with **Start Linux came back: …** at the top.
The **Log** entry has the details.

| What you see | Cause | Fix |
|---|---|---|
| **nothing to boot** | OpenABL can't find Steamling on the card. | Check **Boot source** is **SD card**. Reseat the card, then write the image again. Still nothing? Try another card: a known brand marked A1 is safest. |
| **the boot image needs a device model** | No device model is set. | Set **Device model** with the card in. |
| No Retroid Pocket 6 under **Device model** | OpenABL isn't reading the card. | Same as *nothing to boot*. |
| **the boot image failed** | Steamling was found but didn't start. | Open **Log**. Photograph the last lines for a bug report. |
| Restarts straight into the menu, no message | OpenABL crashed while starting Steamling. | Check **Device info**. Older than 1.2? Update OpenABL (step 2). |
| Black screen that stays black | Steamling started but hasn't drawn yet. | Wait 10 minutes on the first start. Still black? Check **Device model**. |
| Android starts | **Boot mode** is **Android**, or Volume + was held. | Set **Boot mode** to **Linux**. |

## 4. Change the default password

> **Important:**
> Every Steamling starts with the password `root`. Change it before you turn on remote access.

1. Switch to desktop mode (see below) and open **Konsole**.
2. Run `passwd`. Enter the old password (`root`), then your new one twice. Nothing shows while you
   type; that's normal.
3. Run `sudo passwd root` and do the same.

Remote access (SSH) stays off until you turn it on.

## Good to know

| Task | How |
|---|---|
| **Switch to desktop mode** | Press **Steam** → **Power** → **Switch to Desktop**. |
| **Back to game mode** | Open the **Return to Game Mode** app (home screen and app list). |
| **Screenshot** | Hold **Home** and press **R1**. Steam keeps them under **Media**. |
| **Copy files to a PC** | Turn on [USB file transfer](../2-playing/governor.md#usb-file-transfer) or [network file sharing](../2-playing/governor.md#file-sharing) in Governor. |
| **Sleep and wake** | Short press of the power button, or **Sleep** in Steam's power menu. |
| **Power menu** | Hold the power button for 1 second in game mode. |
| **Force power off** | Hold the power button for 5 seconds, if Steam stops responding. |
| **Wake with a controller** | Press a paired Bluetooth controller's home button. New, and not tested on every unit yet. |
| **Log in from a PC (SSH)** | Turn on **Allow SSH Logins** in [Governor → Files](../2-playing/governor.md#remote-access), then `ssh deck@steamling` (or `deck@steamling.local`). Root can't log in over SSH; use `sudo`. |

Screenshots over SSH:

```sh
scp -r deck@steamling:'~/.local/share/Steam/userdata/*/760/remote/*/screenshots' .
```

## Updates

Steamling updates over the internet. You never need to rewrite the card for a new release.

- In game mode: **Governor → System → Check for Updates**.
- In desktop mode: the **Steamling Updater** app.

Steam updates itself separately. See [Updating Steamling](../3-updates/updating.md), and
[Snapshots and rollback](../3-updates/snapshots.md) if an update goes wrong.
