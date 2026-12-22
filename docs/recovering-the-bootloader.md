![The steamling throwing a life ring to a handheld stuck in its bootloader menu, a microSD card ready beside it](images/headers/recovery.png)

# Recovering the bootloader

Put **OpenABL 1.2** back on a Retroid Pocket 6 or Nova that updated to **OpenABL 1.3** and stopped
starting Steamling. You need a microSD card and one folder: no root, no fastboot, no PC tools.

## Is this you?

OpenABL 1.3 dropped the way Steamling starts (the `KERNEL` file). This page is for you if:

- the handheld stopped starting Steamling right after a bootloader update, and returns to the
  OpenABL menu instead, **and**
- the menu's **Device info** says version **1.3** or higher.

On **1.2**, the bootloader is fine; see [the install guide](install.md#if-it-doesnt-start) for
what the menu's messages mean.

| Requirement | Details |
|---|---|
| **A microSD card** | With a FAT32 drive. A spare card is easiest (Windows formats cards up to 32 GB as FAT32); a Steamling card's small `STEAMLING` drive works too. |
| **A PC** | To copy a folder onto the card |
| **Battery** | At least 50%. OpenABL won't write itself on a low battery; it retries at the next start. |

## The recovery files

Download **[openabl-1.2-sm8550.zip](https://github.com/Steamling/steamling/raw/main/recovery/openabl-1.2-sm8550.zip)**
(about 360 KB) and unzip it:

| File | What it is |
|---|---|
| `openabl/update/abl_signed-SM8550.elf` | OpenABL 1.2 for the Snapdragon 8 Gen 2 |
| `openabl/update/abl_signed-SM8550.elf.sha256` | Its checksum, checked before anything is written |
| `README.txt`, `OpenABL-licenses/` | What the files are, and OpenABL's license |

<details>
<summary>Why this file works on 1.3</summary>

OpenABL 1.3 only updates itself from an image carrying a small tag that 1.2 was released without.
This `.elf` is the official 1.2 release with that tag written into 40 bytes of empty space. No
checksum or signature inside the bootloader covers that space, so what runs is the 1.2 release,
byte for byte. To make the file yourself from OpenABL's own release, use
[scripts/make-openabl-restore.py](../scripts/make-openabl-restore.py); it checks the result.

</details>

## Steps

1. **Copy the folder to the card.** Copy the `openabl` folder from the zip to the top of the card,
   so it has `openabl\update\abl_signed-SM8550.elf`. If the card already has an `openabl` folder,
   merge them.
2. **Put the card in the handheld**, with the handheld off.
3. **Open the OpenABL menu:** hold **Volume −** while powering on. Volume keys move, Power selects.
4. **Set Boot source to SD card.**
5. **Start Android:** power off, then power on holding **Volume +** (unless you changed **Volume up
   at boot**). On the way, OpenABL finds the update, checks it and shows that it's installing 1.2.
   **Don't turn the handheld off while it says so.** It writes and checks both bootloader slots,
   then restarts by itself.

6. **Check the version:** open the menu again. **Device info** should say **1.2**.
7. **Start Steamling:** set **Boot mode** to **Linux** and **Boot source** to where Steamling is
   (**Internal** or **SD card**), check **Device model**, and pick **Start**.

OpenABL deletes the update files from the card after trying them, so the card can stay in.

## Afterwards

- Steamling Tools and Governor show **OpenABL 1.2, up to date**.
- Don't update to 1.3 or newer yet, from anywhere. [Known issues](known-issues.md) will say when
  that changes. Steamling's own bootloader update refuses 1.3 on a handheld that isn't ready.

## Troubleshooting

| What happened | Fix |
|---|---|
| **Android started, nothing installed** | Check `openabl\update\abl_signed-SM8550.elf` and its `.sha256` are at the top of the card, not in another folder, and **Boot source** is **SD card**. Copy the folder again (a refused update deletes it) and repeat from step 5. |
| **Battery too low** | Charge it and start Android again. The files stay on the card. |
| **Update refused** | The files were damaged on the way to the card. Download the zip again, copy the folder, and repeat from step 5. |
| **You have root on Android** | A Steamling card's `openabl` folder has `flash_abl.sh`, which writes OpenABL 1.2 from Android with **Run Script as Root** ([install guide](install.md)). It needs your stock bootloader backups (`abl_a.img`, `abl_b.img`) beside it. |
| **Still stuck** | [Open an issue](https://github.com/Steamling/steamling/issues) with what the screen says and what **Device info** shows. |
