# Install Steamling

These steps are written for the Retroid Pocket 6. The Retroid Pocket Nova (a test build, see
[Supported devices](devices.md)) installs the same way: pick the Nova where these steps pick
the RP6.

Steamling runs from a microSD card, so Android stays on the handheld and keeps working. Once
Steamling is up you can [move it to internal storage](install-to-internal.md) for faster loading.

**New to this? It's easier than it looks.** You don't need a PC (except to download the image and
write it to the card), and you don't need to hack or "root" Android. The Retroid Pocket 6 has a
tool built into its settings that runs setup scripts for you (**Settings → Handheld Settings →
Advanced → Run Script as Root**), and everything else comes on the Steamling card. The whole setup
is: write the image to a card, copy one folder, run two scripts, and pick three options in a menu.
It takes about 15 minutes, and you only do it once per handheld.

**A few words you'll see:**

- **Image**: one big file that holds the whole system. You don't open it; you write it onto the
  card with a special app.
- **Flash**: to write an image onto a card (or onto the handheld itself).
- **Bootloader**: the small program that runs first when the handheld turns on, and decides
  which system to start. The one the handheld comes with can only start Android, so step 2
  replaces it with **OpenABL**, which can start Android or Steamling.

**You need** a microSD card: 64 GB works but fills up fast once games are installed, so 128 GB or
larger is recommended.

## 1. Flash the SD card

On your PC, download the image from the
[latest release](https://github.com/Steamling/steamling/releases/latest): the
`steamling-sm8550-...-sd.img.xz` file, for the Retroid Pocket 6 and the Nova.
Don't unzip it: the apps below take the `.img.xz` file as it is.

Put the microSD card in your PC (with a card reader if it has no slot) and write the image to it
with [balenaEtcher](https://etcher.balena.io/). Rufus and Raspberry Pi Imager work too. In
balenaEtcher it's three clicks: **Flash from file** (pick the `.img.xz`), **Select target** (pick
your SD card, and double-check it is the card and not another drive, because everything on it is
erased), then **Flash!**.

Don't just copy the file onto the card like a photo or a document. That gives you a card with
one big file on it, and the handheld will find nothing to start. When the image is written
properly, your PC (or Android) shows a small drive on the card with a `KERNEL` file and an
`openabl` folder on it. Windows may also say other parts of the card need formatting: say no, those
are Steamling's and Windows just can't read them.

## 2. Install the bootloader (OpenABL)

The bootloader your handheld came with can only start Android. OpenABL replaces it with one that
can start Android or Steamling, from the SD card or from internal storage. You do this **once per
handheld**, from Android, with the built-in **Run Script as Root** tool; everything it needs is on
the Steamling card. (OpenABL used to be called the ROCKNIX ABL. If you already installed that one,
it still works, but update to OpenABL from this card: the old one has different menus.)

Charge the handheld to at least half first. If it loses power while the bootloader is being
written, you'll need a PC to fix it.

1. Put the flashed card in and let Android start. Copy the `openabl` folder from the card to the
   main folder of Android's internal storage (the one with `Download`, `DCIM` and so on in it),
   using Android's Files app. (Cards made before October 2026 call it `rocknix_abl`; either works.)
2. Open **Settings → Handheld Settings → Advanced → Run Script as Root**. Go into the `openabl` folder
   you just copied and run `backup_abl.sh`. It saves your stock bootloader as `abl_a.img` and
   `abl_b.img` next to the scripts.
3. Copy those two backups off the device, to your PC. Installing Steamling to internal storage later
   wipes Android's data, backups included, and they're your only way back to the factory
   bootloader (see [restoring the stock bootloader](install-to-internal.md#restoring-the-stock-bootloader)).
4. Back in **Run Script as Root**, run `flash_abl.sh`. It installs OpenABL (into both of the
   handheld's bootloader copies, called slots A and B). It won't run until step 2 has saved a
   backup, so you can't skip that by accident.

**Check that it took.** Power off, then hold **Volume −** while powering on. You should get the
OpenABL menu. Its **Device info** entry shows the bootloader version, which should be **1.2**.
Don't install OpenABL 1.3 or newer from anywhere else yet: 1.3 dropped the way Steamling starts,
so it can't find Steamling at all. If Device info says 1.3 or higher,
[Recovering the bootloader](../4-when-something-is-wrong/recovering-the-bootloader.md) takes it back to 1.2. If the menu has entries called **Change boot mode** and **Set the Device** instead, that's the
old ROCKNIX ABL: run `flash_abl.sh` from this card again. OpenABL versions before 1.1.1 could reset
straight back into the menu just as they started Linux, so make sure yours is current.

For people used to Android tools: if OpenABL is already installed, you can also update it from a
PC with fastboot while the OpenABL menu is open, using the `abl_signed-SM8550.elf` in the card's
`openabl` folder. Everyone else can skip this.

```sh
fastboot flash abl_a abl_signed-SM8550.elf
fastboot flash abl_b abl_signed-SM8550.elf
```

## 3. Boot Steamling

1. Power off and **put the card in first**. OpenABL only looks at the card when it starts, and
   the list of handheld models it offers comes from the card.
2. Hold **Volume −** while powering on to open the OpenABL menu. The volume keys move up and down,
   and the power key selects.
3. Set these three:
   - **Boot mode** → **Linux**
   - **Boot source** → **SD card**
   - **Device model** → **Retroid Pocket 6** (or **Retroid Pocket 6 TOP-DPAD** if yours has the
     D-pad on top). Don't skip this one: without a device model OpenABL won't start Steamling and
     drops you straight back into the menu. A wrong model gives a black screen.
4. Optional, for your first boot: set **ABL mode** to **Verbose**. OpenABL then shows what it's
   doing on screen while it starts Steamling, which helps a lot if something goes wrong.
5. Pick **Start**.

The menu remembers these settings, so from now on the handheld starts Steamling whenever the card
is in. To start Android instead, open the menu again and set **Boot mode** back to **Android**.

The first start can take several minutes, especially from an SD card. Leave it be; it will come
up.

On the first boot, Steam walks you through a short setup: language, time zone, then your Wi-Fi
network (Steam needs the internet to sign in). When it finishes, the handheld restarts once and
then lands on the Steam sign-in screen. If you ever end up at the sign-in screen with no network,
tap the **Wi-Fi icon** at the top of the screen, pick your network there and connect, then sign in.

### If it doesn't boot

When Start doesn't work, OpenABL comes back to its menu and says why at the top, as **Start Linux
came back: …**. The menu's **Log** entry has the details. Here's what each one means:

| What you see | What it means | What to do |
|---|---|---|
| **nothing to boot** | OpenABL can't find Steamling on the card. | Check **Boot source** is **SD card**. Take the card out and put it back in, then write the image to it again (step 1). If it still isn't found, try another card: OpenABL is pickier about cards than Android is, and a plain card from a known brand (marked A1) is the safest bet. |
| **the boot image needs a device model** | No device model is picked. | Pick **Retroid Pocket 6** under **Device model**, with the card in. |
| **Device model** has no Retroid Pocket 6 in it | The bootloader isn't reading the card. | Same as *nothing to boot*. |
| **the boot image failed** | It found Steamling but couldn't start it. | Open **Log**; the last lines say why. Take a photo of them for a bug report. |
| It restarts straight back into the menu, with no message | OpenABL crashed while starting Steamling. | Check **Device info**. If the version is older than 1.2, update OpenABL (step 2). |
| The screen goes black and stays black | Steamling started, but hasn't shown anything yet. | Give the first start 10 minutes. If it never comes up, check **Device model**. |
| Android starts instead | **Boot mode** is set to **Android**, or Volume + was held. | Set **Boot mode** back to **Linux**. |

> [!IMPORTANT]
> **Then change the default password.** Every Steamling starts with the same password, `root`, so
> anyone who knows that could get in if you turn on remote access. To change it, switch to desktop
> mode (see below), open the **Konsole** app, type `passwd`, press Enter, and follow the prompts
> (first the old password, `root`, then your new one twice; nothing shows while you type, that's
> normal). Then do the same with `sudo passwd root`. Remote access (SSH) is off until you turn it
> on.

## Handy to know

- **Desktop mode.** Press the **Steam** button, go to **Power** and pick **Switch to Desktop**. To
  get back to Steam, open the **Return to Game Mode** app (it's on the home screen and in the app
  list).
- **Screenshots.** Hold the **Home** button and press **R1**, in a game or in Steam's menus. Steam
  keeps them under **Media** in its main menu. To copy them to a PC, turn on
  [USB file transfer](../2-playing/governor.md#usb-file-transfer) or
  [network file sharing](../2-playing/governor.md#file-sharing) in Governor, or if you use SSH:
  `scp -r deck@steamling:'~/.local/share/Steam/userdata/*/760/remote/*/screenshots' .`
- **Logging in from a PC** (for people who know SSH). Turn on **Allow SSH Logins** in
  [Governor → Files](../2-playing/governor.md#remote-access), then `ssh deck@steamling`
  (or `deck@steamling.local`). Root can't log in over SSH; use `sudo` as `deck`.
- **Sleep.** A short press of the power button puts it to sleep and wakes it again; **Sleep** in
  Steam's power menu works too. A paired Bluetooth controller wakes it as well: press its home
  button while the handheld sleeps and it wakes and reconnects. This is new and hasn't been tried
  on every unit yet; if a controller doesn't wake yours, use the power button.
- **Screen reader.** Steam can read its menus aloud: **Settings → Accessibility → Screen Reader**.
  The voice, speed and pitch are on the same page. It only works in game mode, and only in
  Steam's own menus, not inside games. It's new here, so tell us if it stays silent.

## Updating

Steamling updates over the internet: **Governor → System → Check for Updates** in game mode, or
the **Steamling Updater** app in desktop mode. You don't need to write a new image to the card
for a new release.
[Updating Steamling](../3-updates/updating.md) has the details.

The Steam client updates itself separately and tells you when one is available. If an update goes
wrong, see [snapshots and rollback](../3-updates/snapshots.md).
