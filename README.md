<p align="center">
  <img src="docs/images/steamling-social.png" alt="Steamling: a little red dragon absorbed in his handheld, beside the steamling wordmark" width="760">
</p>

<h3 align="center">Steam's game mode on the Retroid Pocket 6, built on Arch Linux ARM</h3>

<p align="center">Turn it on, land in Steam, pick a game and play.</p>

<p align="center">
  <a href="https://github.com/Steamling/steamling/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Steamling/steamling?label=release"></a>
  <img alt="Architecture: arm64" src="https://img.shields.io/badge/arch-arm64-informational">
  <a href="LICENSE.md"><img alt="License: GPL-2.0-or-later" src="https://img.shields.io/badge/license-GPL--2.0--or--later-blue"></a>
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> ·
  <a href="docs/install.md"><b>Install</b></a> ·
  <a href="docs/README.md"><b>Docs</b></a> ·
  <a href="docs/building/README.md"><b>Build</b></a> ·
  <a href="docs/about.md"><b>About</b></a>
</p>

> [!WARNING]
> Steamling is new and experimental. Installing it replaces your handheld's bootloader, and
> things can break.

## Overview

Steamling turns a Retroid Pocket 6 into something like a Steam Deck. It starts straight into
Steam's game mode, the same one the Steam Deck uses, and runs Windows games through Proton and
FEX with the right settings already picked.

Underneath is a normal Arch Linux ARM system. You never have to touch it, but it's there: switch
to the desktop, install apps from Discover, or open a terminal.

## Features

| Feature | What you get |
|---|---|
| **Steam game mode** | The same screens and menus as on a Steam Deck. |
| **Windows games** | Proton and FEX run PC games on the handheld's ARM chip. |
| **Tuned out of the box** | The system, fan and graphics drivers are set up for smooth play. |
| **Governor** | Steamling's own menu in the Quick Access Menu (**...**): per-game settings, fan and performance modes, calibration, file sharing, save sync and updates. |
| **Upscaling** | Games with DLSS, and many with FSR or XeSS, run an upscaler made for the handheld instead: our own Steamling Upscaler, FSR 4 Lite, FSR 3 or Snapdragon GSR 2. |
| **Other stores** | Epic, GOG and Amazon games through Heroic, right in your Steam library. |
| **Game streaming** | Play from your own PC (Moonlight), PlayStation (chiaki-ng) or Xbox (Greenlight). |
| **Emulation** | An optional add-on: ES-DE and a full set of preconfigured emulators. Add your games and play. |
| **Docking and gyro** | Plug into a USB-C dock for the TV. Tilt the handheld to aim. |
| **Updates you can undo** | Updates install from game mode, and a snapshot taken first lets you roll back with one button. |

## Download

You don't need to build anything. Pick your handheld:

<table>
  <tr>
    <th align="left">Handheld</th>
    <th align="left">Support</th>
    <th align="center">Download (0.1.2)</th>
  </tr>
  <tr>
    <td><b>Retroid Pocket 6</b><br><sub>and the RP6 TOP-DPAD</sub></td>
    <td><b>Supported</b><br><sub>Reference device, tested daily</sub></td>
    <td align="center"><a href="https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8550-0.1.2-20261129-sd.img.xz/download"><img alt="Download from SourceForge" src="https://img.shields.io/badge/Download-SourceForge-FF6600?style=for-the-badge&logo=sourceforge&logoColor=white"></a><br><a href="https://sourceforge.net/projects/steamling/files/0.1.2/"><img alt="All files and mirrors" src="https://img.shields.io/badge/Mirrors_%26_checksum-SourceForge-555?style=flat-square&logo=sourceforge&logoColor=white"></a> <a href="https://github.com/Steamling/steamling/releases/latest"><img alt="Release notes on GitHub" src="https://img.shields.io/badge/Release_notes-GitHub-24292F?style=flat-square&logo=github&logoColor=white"></a></td>
  </tr>
  <tr>
    <td><b>Retroid Pocket Nova</b></td>
    <td><b>Testing</b><br><sub>Should start; not yet reported on</sub></td>
    <td align="center"><a href="https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8550-0.1.2-20261129-sd.img.xz/download"><img alt="Download from SourceForge" src="https://img.shields.io/badge/Download-SourceForge-FF6600?style=for-the-badge&logo=sourceforge&logoColor=white"></a><br><a href="https://sourceforge.net/projects/steamling/files/0.1.2/"><img alt="All files and mirrors" src="https://img.shields.io/badge/Mirrors_%26_checksum-SourceForge-555?style=flat-square&logo=sourceforge&logoColor=white"></a> <a href="https://github.com/Steamling/steamling/releases/latest"><img alt="Release notes on GitHub" src="https://img.shields.io/badge/Release_notes-GitHub-24292F?style=flat-square&logo=github&logoColor=white"></a></td>
  </tr>
</table>

- **Download** gets the SD card image (`.img.xz`).
- **Mirrors & checksum** lists other mirrors and the file's sha256.
- **Release notes** says what's new.

Own a Nova? Trying it helps a lot. [Supported devices](docs/devices.md#help-test-the-nova) says
what to report.

## Requirements

| Requirement | Details |
|---|---|
| **Handheld** | Retroid Pocket 6 or Retroid Pocket Nova (Snapdragon 8 Gen 2) |
| **microSD card** | 128 GB or larger recommended; 64 GB minimum |
| **A PC** | To download the image and write it to the card |
| **Internet** | To sign in to Steam |

## Get started

1. **Download** the image for your handheld from the [table above](#download).
2. **Install** it with the [install guide](docs/install.md). It takes about 15 minutes, and
   Android stays on the handheld.
3. **Play.** In a game, press **...**, go to **Performance** and set a **Framerate Limit**. Still
   not smooth? Turn on vsync in the game's own graphics settings.

## What's inside

| Component | Steamling uses |
|---|---|
| Base | Arch Linux ARM, as a frozen, tested snapshot (or rolling, if you choose) |
| Kernel | Linux from kernel.org, with ROCKNIX's device patches and Steamling's own |
| Graphics | Mesa: Turnip (Vulkan) and Freedreno (OpenGL) |
| Game mode | Steam and gamescope |
| Windows games | Proton, with FEX for x86 code |
| Controls | InputPlumber |
| Quick Access plugins | Decky Loader, with Governor built in |
| CPU scheduler | sched-ext LAVD |
| Desktop | KDE Plasma Mobile |
| Bootloader | OpenABL |

## Documentation

| Guide | Covers |
|---|---|
| [Install](docs/install.md) | Writing the SD card, the bootloader and the first start |
| [Governor](docs/governor.md) | Steamling's menu in Steam |
| [Heavy PC games](docs/heavy-games.md) | What to change so a big game runs, and which ones can't |
| [Emulation](docs/emulation-setup.md) | Where your games and BIOS files go |
| [Updating](docs/updating.md) | System updates and rollback |
| [Known issues](docs/known-issues.md) | What doesn't work yet |
| [All guides](docs/README.md) | Everything else, from streaming to building |

The same guides are on the handheld too, in `/usr/share/doc/steamling`.

## Contributing

Bug reports, fixes and emulator configs are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and
the [build guide](docs/building/README.md).

## Thanks

Steamling stands on other people's work. It began as a fork of
[Pocknix](https://github.com/shuuri-labs/pocknix-os) by shuuri-labs. Its kernel and device support
come from [ROCKNIX](https://github.com/ROCKNIX/distribution), and much of the handheld polish and
the Nova's support come from [armada](https://github.com/armada-os/armada). The full list is in
[About Steamling](docs/about.md).

## License

[GPL-2.0-or-later](LICENSE.md). Third-party parts keep their own licenses; see
[licensing](docs/licensing.md).

<sub>Steamling is an independent project and is not affiliated with Valve Corporation or with any
handheld manufacturer.</sub>
