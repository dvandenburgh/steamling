![The steamling throwing a life ring to a handheld stuck in its bootloader menu, a microSD card ready beside it](images/headers/recovery.png)

# Recovering the bootloader

This page puts **OpenABL 1.2** back on a Retroid Pocket 6 or Nova that ended up on
**OpenABL 1.3**. It's how a handheld that had stopped starting Steamling was brought back, step
for step, and it needs no root, no fastboot and no PC tools: a microSD card and one folder.

## Is this you?

OpenABL is the bootloader: the small program that starts first and picks Android or Steamling.
OpenABL 1.3 dropped the way Steamling starts (the `KERNEL` file), so a handheld updated to 1.3
can't find Steamling any more. You probably need this page if:

- the handheld stopped starting Steamling right after a bootloader update (from Steamling Tools,
  or from Android), and comes back to the OpenABL menu instead, and
- the menu's **Device info** entry says the bootloader version is **1.3** or higher.

If Device info says **1.2**, the bootloader is fine and this page won't help: see
[Installing Steamling](install.md#3-start-steamling) for what the menu's messages mean.

## What you need

- A microSD card with a FAT32 drive on it. A spare card is easiest; Windows formats any card up to
  32 GB as FAT32. The boot drive on a Steamling card (the small `STEAMLING` drive) works too.
- A PC to copy a folder onto the card.
- The handheld charged to at least half. OpenABL won't write itself while the battery is low; it
  just tries again at the next start.

## The recovery files

Download **[openabl-1.2-sm8550.zip](https://github.com/Steamling/steamling/raw/main/recovery/openabl-1.2-sm8550.zip)**
(about 360 KB) and unzip it. Inside are:

- `openabl/update/abl_signed-SM8550.elf`: OpenABL 1.2 for the Snapdragon 8 Gen 2.
- `openabl/update/abl_signed-SM8550.elf.sha256`: its checksum, which OpenABL checks before it
  writes anything.
- `README.txt` and `OpenABL-licenses/`: what the files are, and OpenABL's licence.

OpenABL 1.3 can update itself from a card, but only from an image that carries a small tag that
1.2 was released without. The `.elf` here is the official 1.2 release with that tag written into
40 bytes of empty space in the file. No checksum or signature inside the bootloader covers that
space, so what runs is the 1.2 release, byte for byte. If you'd rather make the file yourself
from OpenABL's own release, [scripts/make-openabl-restore.py](../scripts/make-openabl-restore.py)
does it and checks the result.

## Steps

1. **Copy the folder to the card.** Put the card in your PC and copy the `openabl` folder from the
   zip to the top of the card, so the card has `openabl\update\abl_signed-SM8550.elf` on it. If
   the card already has an `openabl` folder (a Steamling card does), let your PC merge the two.
2. **Put the card in the handheld** with the handheld off.
3. **Open the OpenABL menu.** Hold **Volume −** while turning the handheld on. Volume + and −
   move, Power selects.
4. **Set Boot source to SD card**, so OpenABL looks at the card.
5. **Start Android.** Turn the handheld off, then turn it on while holding **Volume +** (that
   starts Android unless you changed the menu's **Volume up at boot**). On its
   way to Android, OpenABL finds the update on the card, checks it, and shows that it's
   installing 1.2. **Don't turn the handheld off while it says so.** It writes both bootloader
   slots, checks each one, and restarts by itself.
6. **Check the version.** Open the OpenABL menu again (step 3) and look at **Device info**: it
   should say **1.2**.
7. **Start Steamling again.** In the menu set **Boot mode** to **Linux**, **Boot source** to
   wherever Steamling is (**Internal** if you [installed it to internal storage](install-to-internal.md),
   **SD card** if it runs from the card), check **Device model** is your handheld, and pick
   **Start**.

OpenABL deletes the update files from the card once it has tried them, so the card can stay in.
If the update was refused, the screen says why, and the files are gone from the card too: copy
the folder again before another try.

## Afterwards

- Steamling Tools and Governor show the bootloader as **OpenABL 1.2, up to date**.
- Don't update the bootloader to 1.3 or newer yet, from Steamling or anywhere else.
  [Known issues](known-issues.md) says when that changes; Steamling's own bootloader update
  refuses 1.3 on a handheld that isn't ready for it.

## If it doesn't work

- **Android started and nothing was installed:** check the card has
  `openabl\update\abl_signed-SM8550.elf` and its `.sha256` at the very top, not inside another
  folder, and that **Boot source** was set to **SD card**. Then copy the folder again (a refused
  update deletes it) and repeat from step 5.
- **The screen said the battery is too low:** charge the handheld and start Android again. The
  files stay on the card for the next try.
- **The screen said the update was refused:** the files were changed or cut short on the way to
  the card. Download the zip again, copy the folder again and repeat from step 5.
- **You have root on Android:** the `openabl` folder of a Steamling card also has
  `flash_abl.sh`, which writes OpenABL 1.2 straight from Android with **Run Script as Root**, as
  in [installing OpenABL](install.md). It only runs when it finds the backup of the handheld's
  original bootloader (`abl_a.img` and `abl_b.img`) beside it, so copy those into the folder
  first if you saved them elsewhere.
- **Still stuck:** [open an issue](https://github.com/Steamling/steamling/issues) with what the
  screen says and what Device info shows.
