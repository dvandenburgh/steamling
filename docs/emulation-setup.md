![The steamling lying on his belly with a handheld, feet kicking, beside game cartridges and a disc](images/headers/emulation.png)

# Emulation

Play games from older consoles. **ES-DE** is the menu where you browse and start games, and
RetroArch and standalone emulators run them. Everything comes preconfigured: drop your games in
and play. Games you favorite in ES-DE show up in your Steam library.

You supply the games, and the BIOS files some consoles need, from consoles and games you own.
Steamling doesn't include any.

![ES-DE's system carousel on the handheld, with Nintendo GameCube selected](images/emulation-es-de.jpeg)

## Supported systems

| System | Emulator |
|---|---|
| NES / Famicom | RetroArch (FCEUmm) |
| SNES / Super Famicom | RetroArch (Snes9x) |
| Nintendo 64 | RetroArch (Mupen64Plus-Next) |
| Game Boy / Game Boy Color | RetroArch (Gambatte) |
| Game Boy Advance | RetroArch (mGBA) |
| Virtual Boy | RetroArch (Beetle VB) |
| Nintendo DS | RetroArch (melonDS) |
| Nintendo 3DS | Azahar |
| GameCube / Wii | Dolphin |
| Wii U | Cemu |
| Nintendo Switch | Eden, Lichii or Ryujinx, [your own build](#using-your-own-emulator-build) |
| Nintendo Switch 2 | Lichii, [your own build](#lichii-for-switch-and-switch-2) |
| Sega Master System / Genesis / Game Gear / Sega CD | RetroArch (Genesis Plus GX) |
| Sega 32X | RetroArch (PicoDrive) |
| Sega Saturn | RetroArch (YabaSanshiro) |
| Sega Dreamcast | RetroArch (Flycast) |
| PlayStation | RetroArch (SwanStation) |
| PlayStation 2 | ARMSX2 |
| PlayStation 3 | RPCS3 |
| PlayStation Portable | PPSSPP |
| PlayStation Vita | Vita3K |
| Xbox | xemu |
| TurboGrafx-16 / TurboGrafx-CD | RetroArch (Beetle PCE FAST) |
| Arcade / Neo Geo | RetroArch (FBNeo) |
| Neo Geo Pocket / Pocket Color | RetroArch (Beetle NeoPop) |
| Atari 2600 | RetroArch (Stella) |
| Atari 7800 | RetroArch (ProSystem) |
| Atari Lynx | RetroArch (Handy) |
| Atari Jaguar | RetroArch (Virtual Jaguar) |
| WonderSwan / WonderSwan Color | RetroArch (Beetle Cygne) |

RetroArch runs each system through a "core", the name in brackets.

## Installing it

Emulation is an optional add-on. The handheld needs to be online while it installs.

1. Switch to desktop mode (**Steam** → **Power** → **Switch to Desktop**).
2. Open **Steamling Tools** and pick **Install the emulation layer (ES-DE + emulators)**.

When the installation finishes, return to game mode. Open **Library → Non-Steam** and select
**ES-DE Frontend**. You don't need to restart the handheld.

![Steam's Non-Steam tab with ES-DE on the far left alongside Heroic, Moonlight and two game favorites](images/emulation-steam-library.jpeg)

Select **Play** to open ES-DE and browse the games on the handheld and microSD card.

![The ES-DE Frontend page in Steam with the green Play button on the left](images/emulation-steam-play.jpeg)

To remove the emulation layer, use the same entry in **Steamling Tools**. Your games, BIOS files,
saves and settings stay, so installing again picks up where you left off.

| Other ways | How |
|---|---|
| Terminal | `sudo steamling-layer install emulation` (or `remove emulation`) |
| In your own image | Build with `./build.sh --emulation` |

## Where your files go

Everything lives in `~/Emulation` (`~` is your home folder), created on the first start:

```
~/Emulation/
  ROMs/<system>/     your games, one folder per system (gba, snes, psx, ps2, ...)
  BIOS/              BIOS, firmware and key files
  Saves/             in-game saves
  States/            save states
  Library/           what ES-DE reads: links to your games here and on a microSD card
```

Put each game in its system's folder (`~/Emulation/ROMs/gba/`, `~/Emulation/ROMs/snes/`, …),
then restart ES-DE. To back up or move to another handheld, copy the whole `Emulation` folder.
To keep saves in step with a PC, see [Save sync](governor.md#save-sync).

### More room: games on a microSD card

Games can live on the handheld and on a microSD card at once; ES-DE shows them together. Put a
card in and Steamling makes `Emulation/ROMs/` on it, with the same system folders.

```
~/Emulation/ROMs/snes/            games on the handheld
<card>/Emulation/ROMs/snes/       games on the card
~/Emulation/Library/snes/         both together: what ES-DE reads
```

- Remove the card and its games drop off the list; put it back and they return. Saves stay on
  the handheld.
- A game in both places is listed once, and the handheld's copy plays.
- `Library` only holds links, remade when a card goes in or out and when ES-DE starts. Don't copy
  games into it.
- The card has to be ext4, which is how Steam and Governor format it. Game mode doesn't pick up an
  exFAT card from a PC.

Older installs move ES-DE to `Library` at the next login. If you pointed ES-DE elsewhere yourself,
that's kept; to switch, set **ES-DE Menu → Other Settings → ROM directory** to
`~/Emulation/Library`.

## BIOS and firmware

Some consoles need BIOS or firmware files from the original console. Steamling can't include them,
so copy them from your own console into `~/Emulation/BIOS/`, with **exactly** these names:

| System | File(s) | Notes |
|---|---|---|
| **PlayStation 2** | `ps2-bios.bin` | Rename your BIOS dump to this. Any region works. |
| PlayStation | `scph5501.bin` (US), `scph5500.bin` (JP), `scph5502.bin` (EU) | Standard names. |
| Dreamcast | `dc/dc_boot.bin`, `dc/dc_flash.bin` | In a `dc/` subfolder. |
| Sega CD | `bios_CD_U.bin`, `bios_CD_E.bin`, `bios_CD_J.bin` | One per region. |
| Game Boy Advance | `gba_bios.bin` | Optional; improves accuracy. |
| TurboGrafx-CD | `syscard3.pce` | CD games only. |
| Neo Geo | `neogeo.zip` | In `BIOS/`, or in `ROMs/neogeo/` with the games. |
| Atari Lynx | `lynxboot.img` | |
| Sega Saturn | `saturn_bios.bin` | Needed for every game. `sega_101.bin` (JP) and `mpr-17933.bin` (US and EU) work too. |
| Xbox | `mcpx_1.0.bin`, `Complex_4627.bin` | The console's boot ROM, and a BIOS dump. The hard disk image comes with Steamling. |

These go elsewhere:

| System | Files | Where |
|---|---|---|
| **PlayStation 3** | Sony's `PS3UPDAT.PUP` | Open RPCS3 in desktop mode: **File → Install Firmware**. |
| **PlayStation Vita** | Sony's firmware | Open Vita3K in desktop mode; its first-run setup asks for them. |
| **Nintendo Switch** (Eden) | `prod.keys`, `title.keys`, firmware | Keys in `~/.local/share/eden/keys/`; firmware `.nca` files in `~/.local/share/eden/nand/system/Contents/registered/`. |
| **Nintendo Switch** (Lichii) | The same as Eden | The same two folders in `~/.local/share/lichii/`, or [bring them over from Eden](#lichii-for-switch-and-switch-2). |
| **Nintendo Switch** (Ryujinx) | `prod.keys`, `title.keys`, firmware | Keys in `~/.config/Ryujinx/system/`; firmware from Ryujinx's own menu. |

A game that won't boot usually names the missing file in its error. A missing or misnamed BIOS is
the most common cause.

### PlayStation 3 games

Four kinds of game show up in ES-DE from `~/Emulation/ROMs/ps3/`:

- **A disc image**: copy the `.iso` in.
- **A disc folder**: add `.ps3` to the end of the folder's name, such as `My Game.ps3`.
- **A compressed game** (`.squashfs`): copy the file in as it is, with no unpacking. The game stays
  compressed and is read as you play, which takes a little processor time.
- **A game installed in RPCS3** (from a `.pkg`): in RPCS3, right-click the game and pick
  **Manage Game → Create Desktop Shortcut**, then move the shortcut in from the desktop. A text
  file works too: name it after the game, ending in `.ps3`, with only the game's serial in it, such
  as `NPUB30133`.

To make a `.squashfs` file from a game folder on a Linux PC or in WSL (Ubuntu's package is
`squashfs-tools`):

```
mksquashfs "My Game.ps3" "My Game.squashfs" -comp zstd
```

## Copying files over the network

Share the handheld's files on your home network and drag games onto it from another computer, with
no extra software.

> [!TIP]
> A USB-C cable is often quicker. See [USB file transfer](governor.md#usb-file-transfer).

**Turn it on** (the first time, it offers a small download; it then stays on until you turn it
off):

- **Game mode:** **...** → **Governor** → **Files** → **Share My Home Folder**
- **Desktop mode:** **Steamling Tools** → **File sharing (SMB) is off - turn it on...**

**Connect** as **Guest** (there's no password):

| From | Open |
|---|---|
| Windows | `\\steamling.local` in Explorer's address bar |
| macOS | Finder → **Network** in the sidebar, or ⌘K and `smb://steamling.local` |
| Linux | Files → **Other Locations** → `smb://steamling.local` |

| Share | Contains |
|---|---|
| **deck** | Your home folder: `Emulation/` for games and BIOS, and the emulator folders above for keys and firmware |
| **sdcard** | Whatever is in the SD card slot |

> [!WARNING]
> With no password, anyone on your network can read and change your whole home folder, your Steam
> login included. Sharing only works on home networks, but turn it on only while copying.

## Getting games into Steam

1. In ES-DE, favorite a game (the **Favorite** button).
2. Quit ES-DE and return to game mode.

The game appears in your Steam library, in a **Steamling** collection. Unfavorite it to remove it.
Favorites sync when game mode starts, never mid-session. Two favorites with the same name (Tetris
on Game Boy and NES) get their system added, as `Tetris (gb)`, so each keeps its own artwork and
play time.

## What's set up for you

The defaults are tuned on the Retroid Pocket 6.

| System | Set up |
|---|---|
| **All RetroArch systems** | Controls; smooth motion on 120 Hz screens; every pixel the same size, however far the picture is scaled; in-game saves written every ten seconds |
| **Game Boy Advance** | Integer scaling, an LCD shader, and blending for the see-through sprites some games flicker on purpose |
| **Nintendo DS** | A large top screen with the bottom one beside it ([buttons](#nintendo-ds-and-3ds-buttons)) |
| **Nintendo 64** | ParaLLEl-RDP (Vulkan) at twice the console's resolution; the buttons Nintendo's own N64 games have on the Switch ([buttons](#nintendo-64-and-virtual-boy-buttons)) |
| **PlayStation** | 5x resolution; PGXP, so polygons don't wobble; 24-bit color, so gradients don't band |
| **Dreamcast** | 1920x1440, three times native. Every game has a memory card of its own, kept with your other saves. If you played before that, your games still share the old card, which moved there too. To change it, open the core options (**Select + X**) and look for **Per-Game VMUs** |
| **Sega Saturn** | Twice the console's resolution |
| **PlayStation Portable** | Resolution matched to the screen; 30 fps games paced evenly; L and R on the bumpers and the triggers |
| **PlayStation Vita** | Full screen at twice the console's resolution |
| **Xbox** | Vulkan at twice the console's resolution; you only add the two BIOS files and games. Saves are on the hard disk image in `Saves/xbox/`. |
| **GameCube and Wii** | Vulkan, fullscreen, textures decoded on the GPU, both controllers bound ([buttons](#gamecube-and-wii-buttons)) |
| **Nintendo 3DS** | Rendered at the screen's resolution (4x on the RP6), with a large top screen and the bottom one beside it; shaders built in the background; controls bound ([buttons](#nintendo-ds-and-3ds-buttons)); tilt the handheld for motion controls |
| **Wii U** | The handheld's motion sensor acts as the GamePad's; **Select + L2** shows the GamePad's screen instead of the TV's, and again to go back |
| **PlayStation 2** | Setup wizard skipped, Vulkan, 2.5 times the console's resolution, controller bound. You only add `ps2-bios.bin` and games. |
| **PlayStation 3** | Controller bound, by position: Cross bottom, Circle right, Square left, Triangle top |
| **Nintendo Switch** (your Eden, Lichii or Ryujinx) | Controller, fullscreen, vsync and resolution set for the screen. Eden and Lichii build shaders in the background and present frames from a thread of their own. On the Retroid Pocket 6, all three get motion from the handheld's own sensor. The buttons work in desktop mode as well. In a recent Eden build, a controller you connect becomes player 1, and the handheld's buttons take over again when it's gone. |
| **ES-DE** | Reads `~/Emulation/Library` and knows where every emulator is ([details](#es-de)) |

### Buttons that work in every emulator

Hold **Select** and press the other one. Most games see the Select press too.

| Buttons | What they do |
|---|---|
| **Select + Start**, held for a second | Close the game and go back to ES-DE or Steam |
| **Select + X** | Open the emulator's menu. GameCube and Wii have none, so it pauses. |
| **Select + R1** | Save state |
| **Select + L1** | Load state |
| **Select + R2** | Fast forward |

A few emulators can't do all of it:

| System | What's different |
|---|---|
| Nintendo 3DS | No menu |
| Wii U | No menu or save states; fast forward stays on until you press it again |
| PlayStation 3 | Save states are in the menu; no fast forward |
| Xbox | The menu is on **Select + Start**, tapped; save states are in there; no fast forward |
| PlayStation Vita, Nintendo Switch and Switch 2 | Only **Select + Start** |

**L3 + R3** opens the menu in RetroArch and PPSSPP as well.

PlayStation and Sega buttons are where they were on the original pad: Cross is the bottom one, and
the Genesis's A, B and C are Y, B and A. Nintendo systems go by the letters, as they do on the
Switch.

### GameCube and Wii buttons

The face buttons follow the letters printed on them.

| Console | Mapping |
|---|---|
| GameCube | Z on R1; L and R on L2 and R2 |
| Wii (Wii Remote + Nunchuk) | B on B or R2; 1 and 2 on Y and X; pointer on the right stick; shake on R1; Nunchuk on the left stick, C on L1, Z on L2 |

### Nintendo 64 and Virtual Boy buttons

| Console | Mapping |
|---|---|
| Nintendo 64 | A and B by letter; Z on L2; L and R on L1 and R1; the C buttons on the right stick, with C-Down on X and C-Left on Y too. Hold R2 and all four are on the face buttons: up X, down B, left Y, right A. |
| Virtual Boy | A and B by letter; the left control pad on the d-pad or left stick, the right one on the right stick; L and R on the bumpers or the triggers |

### Nintendo DS and 3DS buttons

Each face button by its letter.

| Console | Mapping |
|---|---|
| Nintendo DS | The right stick moves the stylus and clicking it in taps; R2 swaps the screens. |
| Nintendo 3DS | ZL and ZR on L2 and R2, Home on R3, the circle pad and C-stick on the two sticks; clicking the left stick swaps the screens; **Select + L2** goes through the screen layouts |

### ES-DE

- On the RP6 (Nintendo-lettered buttons), the button marked A confirms, and prompts show
  Switch-style letters.
- With 12 GB of RAM or more, it may use more graphics memory for themes and art, so it reloads
  less while scrolling.
- After five idle minutes it dims the screen instead of playing videos.
- It doesn't check for its own updates; they come with Steamling's.
- Anything you change in its menus is kept.

## Changing emulator settings

| Emulator | Where |
|---|---|
| **RetroArch** | In a game, press **Select + X** (or F1 on a keyboard) for the Quick Menu: core options, video and shaders, controls, and overrides for one game or a whole system. |
| **Standalone emulators** | Open the emulator in desktop mode for its full settings menu. |

Your changes are yours. When an update ships a better default, only settings you never changed
follow it. To start over, **Steamling Tools → Restore emulator default settings** resets one
emulator or all of them, keeping your old file as `.bak-<date>`.

## Using your own emulator build

Each standalone emulator has a folder in `~/Emulation/emulators/`: `eden`, `lichii`, `ryujinx`,
`armsx2`, `rpcs3`, `vita3k`, `xemu`, `dolphin`, `cemu`, `azahar`, `ppsspp`.

- Put **one** file in it (the emulator's Linux ARM download, usually an `.AppImage`), and
  Steamling runs it instead of its own copy, from ES-DE and Steam alike, with the same settings.
- Remove the file to go back. A folder with more than one file is ignored. Lichii's
  `nx2_switches.txt` doesn't count toward that limit.

> [!NOTE]
> **Nintendo Switch is bring-your-own only.** Steamling ships no Switch emulator. Put an Eden,
> Lichii or Ryujinx build in its folder and it's set up on first launch. Switch games start in Eden unless
> you pick another under **Other Settings → Alternative Emulators**; Steam favorites follow. An Eden
> installed by an older Steamling is moved into `~/Emulation/emulators/eden/` for you.

### Lichii, for Switch and Switch 2

Lichii is a newer emulator made from Eden's code, for games of both consoles. Switch 2 games have a
folder of their own, `~/Emulation/ROMs/switch2/`, and always start in Lichii. Switch games stay in
`switch` and start in Eden.

1. Put your Lichii AppImage in `~/Emulation/emulators/lichii/`.
2. **Start it once in desktop mode**, by double-clicking it. If you have Eden, it offers to bring
   Eden's keys, firmware, saves and settings along. Pick **Copy**, then **Import**. That window
   can't be answered with the controller in game mode, and it comes back until it is.
3. To play Switch games in Lichii too, choose it for Switch in ES-DE, under **Other Settings →
   Alternative Emulators**.

Copying takes as much space again as Eden's folders do. From then on the two are separate: a save
made in one doesn't show up in the other.

ES-DE lists Switch 2 games in **Nintendo Switch 2**, including Lichii's **.nx** and **.nup**
archives. A Switch 2 favorite in Steam opens in Lichii even if you picked a different emulator
for the original Switch.

Steamling starts Lichii in **Handheld** mode. A Switch 2 already has a 1080p screen in this mode,
so games can use smaller graphics buffers than they would for a 4K TV. This setting also applies
to original Switch games in Lichii, at up to 720p. For 1080p, set **Console Mode** to **Docked**
in that game's **Properties** or play it in Eden.

Steamling sets Lichii to run the game's code directly on the handheld's processor. Lichii calls
that **NCE**. If a game crashes or misbehaves, try **Dynarmic** under **CPU → Backend** in the
game's **Properties**.

On the Retroid Pocket 6, Switch 2 games launched from ES-DE or Steam favorites give the Adreno
larger batches of draws and let idle emulated cores sleep. Original Switch games keep Lichii's
own settings. If a game stutters, you can compare one change at a time by adding either line
below to `~/.config/lichii/nx2_switches.txt` and restarting the game.

```ini
EDEN_NX2_FLUSH_DRAWS=128
EDEN_NX2_IDLE_SPIN_US=100
```

Remove the lines to use Steamling's defaults again (512 draws and 0 microseconds of polling).
Settings beside the AppImage and in the launch environment also take precedence over these defaults.

## When a game won't start

ES-DE and Steam hide what an emulator prints, and that's usually where the error is. Each launch
of a standalone emulator saves it to `~/.local/state/steamling/emulators/<emulator>.log`
(`dolphin.log`, `eden.log`, …), with the previous launch in `.log.old`. The first lines show the
command and display settings.

```sh
cat ~/.local/state/steamling/emulators/dolphin.log
```

In the desktop file manager, turn on hidden files to see `.local`. Attach the log when reporting a
problem.

## Building the cores yourself

For people who build Steamling: the RetroArch cores come prebuilt, except N64, Dreamcast and
PlayStation, which are always built from source. `./build.sh --cores` also builds the NES, SNES,
Game Boy, GBA, Genesis, 32X, Saturn, TurboGrafx-16, Neo Geo Pocket and Arcade cores, tuned for
the chip (see [advanced build options](building/advanced.md)). The first update after a `--cores`
build asks which package provides each core: press Enter to keep the one you built.
