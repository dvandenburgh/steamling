![The steamling lying on his belly with a handheld, feet kicking, beside game cartridges and a disc](images/headers/emulation.png)

# Emulation

Emulators let you play games from older consoles. Steamling sets them up for you: **ES-DE** is
the menu where you browse and start your games, and behind it RetroArch and a few other emulators
run them. It's "drop your game files in and play": nothing to set up per emulator, and games you
mark as favorites in ES-DE show up in your Steam library automatically.

You supply the games (and the BIOS files some consoles need) yourself, from discs and cartridges
you own. Steamling doesn't come with any.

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
| Nintendo Switch | Eden or Ryujinx (bring your own build, see [below](#using-your-own-emulator-build)) |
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

RetroArch runs each console through a "core", a small emulator inside RetroArch (the name in
brackets above). For people who build Steamling themselves: the cores come prebuilt, except N64,
Dreamcast and PlayStation, which are always built from source. Building with `./build.sh --cores`
builds the NES, SNES, Game Boy, GBA, Genesis, 32X,
Saturn, TurboGrafx-16, Neo Geo Pocket and Arcade cores from source too, tuned for your handheld's
chip (see [advanced build options](building/advanced.md)). The first update after a `--cores`
build asks which package should provide each of those cores: press Enter to take the first
answer, which is the one you just built.

## Installing it

Emulation is optional, so a fresh install doesn't have it. Switch to desktop mode (press the
**Steam** button, then **Power → Switch to Desktop**), open **Steamling Tools** and pick *Install
the emulation layer (ES-DE + emulators)*. Everything is ready when it finishes, with no restart
needed. ES-DE then has its own tile in your
Steam library, under the **Non-Steam** tab.

![The Non-Steam tab in the Steam library with ES-DE (and Heroic Games Launcher) on it](images/emulation-steam-library.jpeg)

The emulators download from the internet, the same place updates come from, so the handheld
needs to be online while it installs.

The same entry removes the layer again. Your ROMs, BIOS files, saves and emulator settings stay
where they are, so installing it again later picks up exactly where you left off.

Two other ways in, for people who build Steamling or use a terminal:

- **Include it in the image** when you build: `./build.sh --emulation`. The handheld then has it
  from the first start.
- **In a terminal**: `sudo steamling-layer install emulation` (and `remove emulation` to take it
  out again). It's the same thing the Steamling Tools entry runs.

## Where your files go

Everything lives in the `Emulation` folder in your home folder (`~` is short for your home
folder). It's created for you the first time Steamling starts:

```
~/Emulation/
  ROMs/<system>/     your games, one folder per system (gba, snes, psx, ps2, ...)
  BIOS/              BIOS / firmware / key files (see below)
  Saves/             in-game saves
  States/            save states
  Library/           what ES-DE reads: links to your games here and on a microSD card
```

Drop each game into the folder for its system (`~/Emulation/ROMs/gba/`, `~/Emulation/ROMs/snes/`,
and so on), then start ES-DE again and they're listed. To back everything up, or move it to
another handheld, copy the `Emulation` folder: games, BIOS files and saves all travel together. To keep `Saves` and `States` in step with a PC automatically, see
[Save sync](governor.md#save-sync).

### More room: games on a microSD card

You can keep games on the handheld and on a microSD card at the same time, and ES-DE shows them
all together. Put a card in and Steamling makes an `Emulation/ROMs/` folder on it, with the same
folder per system as `~/Emulation/ROMs`. Copy games into either one (from your PC, over the
network share, or with the card in a card reader) and they're in ES-DE the next time it starts.

```
~/Emulation/ROMs/snes/            games on the handheld
<card>/Emulation/ROMs/snes/       games on the card
~/Emulation/Library/snes/         both together: this is what ES-DE reads
```

- Take the card out and its games just drop off the list; put it back and they return. Your
  saves are on the handheld either way.
- If the same game is in both places, ES-DE lists it once and plays the handheld's copy.
- `Library` only holds shortcuts to the real files, remade whenever a card goes in or out and
  every time ES-DE starts. Don't copy games into it: use `ROMs` on either side.
- The card can be one Steam formatted, or one formatted on a PC as exFAT (the usual format for
  big cards); both work.

Installs from before this change move ES-DE over to `Library` by themselves at the next login.
If you had pointed ES-DE's ROM directory somewhere else yourself, it's left as you set it:
**ES-DE Menu → Other Settings → ROM directory** and choose `~/Emulation/Library` to switch.

## BIOS and firmware

Some consoles need BIOS or firmware files: small pieces of the original console's own software.
Steamling can't include them, because they belong to the console makers, so you copy them from
your own console. Put them in `~/Emulation/BIOS/`, and **use the exact filenames** below:

| System | File(s) | Notes |
|---|---|---|
| **PlayStation 2** | `ps2-bios.bin` | Rename your BIOS dump to exactly this. Any region works. |
| PlayStation | `scph5501.bin` (US), `scph5500.bin` (JP), `scph5502.bin` (EU) | Standard names, as dumped. |
| Dreamcast | `dc/dc_boot.bin`, `dc/dc_flash.bin` | Note the `dc/` subfolder. |
| Sega CD | `bios_CD_U.bin`, `bios_CD_E.bin`, `bios_CD_J.bin` | One per region. |
| Game Boy Advance | `gba_bios.bin` | Optional; improves accuracy. |
| TurboGrafx-CD | `syscard3.pce` | Only for CD games. |
| Neo Geo | `neogeo.zip` | In `BIOS/`, or next to the games in `ROMs/neogeo/`. |
| Atari Lynx | `lynxboot.img` | |
| **PlayStation 3** | Sony's `PS3UPDAT.PUP` firmware | Not in `BIOS/`. Open RPCS3 in desktop mode and use **File → Install Firmware**. |
| **PlayStation Vita** | Sony's firmware files | Not in `BIOS/`. Open Vita3K in desktop mode; its first-run setup asks for them. |
| **Nintendo Switch** | `prod.keys`, `title.keys` + firmware | Not in `BIOS/`. Eden: keys in `~/.local/share/eden/keys/`, firmware `.nca` files in `~/.local/share/eden/nand/system/Contents/registered/`. Ryujinx: keys in `~/.config/Ryujinx/system/`, firmware installed from its own menu. |

If a game will not boot, the emulator's error message usually names the exact file it is missing.
A missing or misnamed BIOS is the most common cause.

## Copying files over the network

Rather than moving a microSD card back and forth, you can share the handheld's files on your home
network and drag files straight onto it from another computer. It works with the file manager
that comes with Windows, macOS and Linux, with no extra software on either end.

> **Got a USB-C cable handy?** That's often quicker: turn on **USB file transfer** in
> Governor's Files tab and the device shows up on your computer like a phone does. See
> [USB file transfer](governor.md#usb-file-transfer).

Turn it on in either place:

- **Game mode**: Quick Access Menu → **Governor** → **Files** → *Share My Home Folder*
- **Desktop mode**: **Steamling Tools** → *File sharing (SMB) is off - turn it on...*

The first time, it offers a small download (the sharing software isn't included until you need
it). It then stays on, even after a restart, until you turn it off in the same place.

Once it is on, open one of these from the other computer:

| | |
|---|---|
| macOS | Finder → the device appears in the sidebar under **Network**, or press ⌘K and enter `smb://steamling.local` |
| Windows | Explorer address bar: `\\steamling.local` |
| Linux | Files → *Other Locations* → `smb://steamling.local` |

**Connect as Guest: there is no password.** Two shares appear:

- **deck** - your home folder, so `Emulation/` for ROMs and BIOS, and the per-emulator folders
  described above for firmware and keys
- **sdcard** - whatever is in the SD card slot

> [!WARNING]
> There is no password, so **anyone on the same network** can read and change everything in your
> home folder: not just games and saves, but your Steam login too. Sharing only works on home
> networks, so joining public Wi-Fi doesn't expose the handheld, but treat it as "on while I'm
> copying files at home", not something to leave running.

## Getting games into Steam

Favorite a game in ES-DE (the Favorite button), quit ES-DE, and go back to game mode. The game
appears in your Steam library in a "Steamling" collection, ready to start straight from Steam. Un-favorite to remove it. Favorites are synced when you enter game mode, so they show up
on the next entry, never mid-session. Two favorites with the same name, like Tetris on Game Boy
and on NES, get their system added in Steam (`Tetris (gb)`) so they keep separate artwork and
play time.

## Tweaking individual emulator settings

The defaults were set up on the Retroid Pocket 6, and you can change any emulator's settings whenever you like:

- **RetroArch systems** (NES, SNES, N64, Game Boy, GBA, DS, Genesis, Saturn, Dreamcast,
  PlayStation, Arcade, and more): while a game is running, open the **RetroArch Quick Menu**
  (click both sticks in, L3 + R3, on the controller, or press F1 on a keyboard). From there you can
  change the core options, video/shader settings, controls, and save an override that applies to
  that game or that whole system.
- **Standalone emulators** (ARMSX2 for PS2, RPCS3 for PS3, Vita3K for PS Vita, Dolphin for
  GameCube/Wii, Cemu for Wii U, PPSSPP for PSP, Azahar for 3DS, xemu for the original Xbox,
  Eden or Ryujinx for Switch): each has its own settings menu. Open the emulator from desktop
  mode to reach all of its settings.

Settings you change are yours: when a Steamling update ships a better default, only settings you
never touched follow it. **Steamling Tools** has a *Restore emulator default settings* entry that
puts one emulator, or all of them, back to the shipped defaults, keeping your old file as a
`.bak-<date>` copy.

## Using your own emulator build

Every standalone emulator has a folder under `~/Emulation/emulators/`: `eden`, `ryujinx`,
`armsx2`, `rpcs3`, `vita3k`, `xemu`, `dolphin`, `cemu`, `azahar`, `ppsspp`. Put **one** file in
it (the emulator's Linux ARM download, usually an `.AppImage` file), and Steamling starts that
instead of its own copy, from ES-DE and
from Steam favorites alike, with the same pre-made settings. Remove the file to go back to the
built-in one. A folder with more than one file is ignored.

**Nintendo Switch is bring-your-own only.** Steamling ships no Switch emulator. Drop an Eden or a
Ryujinx build into its folder and it is set up on first launch: controller, fullscreen, vsync and
resolution. With both present, choose which one runs in ES-DE under *Other Settings, Alternative
Emulators*; Steam favorites follow that choice. If you had Eden installed by an earlier Steamling
version, it is moved into `~/Emulation/emulators/eden/` for you and keeps working.

## When a game won't start

ES-DE and Steam don't show what an emulator prints, and that's usually where it says what went
wrong. Every launch of a standalone emulator saves it to a file named after the emulator in
`~/.local/state/steamling/emulators/`, `dolphin.log` for Dolphin, `eden.log` for Eden and so on.
Each launch replaces the file, and the one before it is kept as `dolphin.log.old`. The first lines
are the command that ran and the display settings it got. Open the file in desktop mode (the
`.local` folder is hidden: in the file manager, turn on showing hidden files), or in a terminal
with:

```
cat ~/.local/state/steamling/emulators/dolphin.log
```

Attach it when you report a problem with a game.

## What is already set up for you

- **RetroArch**: controls, smooth motion on 120 Hz screens, and sensible per-system tuning
  (for example integer scaling and an LCD shader on GBA).
- **GameCube and Wii (Dolphin)**: Vulkan, fullscreen, and both controllers bound, with the face
  buttons going by the letters on them. GameCube: Z is R1, L and R are L2 and R2. Wii: a Wii
  Remote with a Nunchuk, B on B or R2, 1 and 2 on Y and X, the pointer on the right stick, shake on
  R1, and the Nunchuk on the left stick with C on L1 and Z on L2.
- **Nintendo 3DS (Azahar)**: controller bound, each face button by its letter, ZL and ZR on L2
  and R2, Home on R3, the circle pad and C-stick on the two sticks. Tilting the handheld tilts
  the 3DS, for games with motion controls.
- **Wii U (Cemu)**: the handheld's motion sensor is the GamePad's, for games with motion
  controls.
- **PlayStation 3 (RPCS3)**: controller bound. PlayStation buttons go by position, so Cross is
  the bottom face button, Circle the right, Square the left and Triangle the top.
- **PlayStation 2 (ARMSX2)**: setup wizard skipped, Vulkan renderer, controller bound, and
  upscaling enabled. You only supply `ps2-bios.bin` and your games.
- **Nintendo Switch (Eden or Ryujinx, your own build)**: controller bound, fullscreen, vsync and
  resolution tuned for the panel. Eden also builds shaders in the background, so a new effect
  doesn't freeze the game while it compiles. You supply the emulator, your keys and firmware
  (see above) and your games.
- **ES-DE**: reads `~/Emulation/Library` (your games on the handheld and on a microSD card, see
  [above](#more-room-games-on-a-microsd-card)) and already knows where every emulator is installed.
  On the Retroid Pocket 6, whose buttons are lettered the Nintendo way, the button marked A
  confirms and the on-screen prompts show Switch-style letters. With 12 GB of RAM or more, ES-DE
  is allowed more graphics memory for themes and game art, so it reloads them less as you scroll.
  After five idle minutes its screensaver dims the screen rather than playing game videos, and it
  doesn't check for its own updates, since ES-DE updates come with Steamling's.
  Anything you change in ES-DE's own menus is kept.
