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
  <a href="docs/install.md"><b>Install</b></a> ·
  <a href="docs/building/README.md"><b>Build it yourself</b></a> ·
  <a href="docs/README.md"><b>Docs</b></a> ·
  <a href="docs/about.md"><b>About and thanks</b></a>
</p>

> [!WARNING]
> Steamling is new and experimental. It can break, and installing it means replacing your
> handheld's bootloader. Go in with that in mind.

## What it is

Steamling turns a Retroid Pocket 6 into something like a Steam Deck. Turn it on and you land
in Steam, the same game mode the Steam Deck uses. Windows games run too: Steamling runs them
through Proton (Valve's tool for running Windows games on Linux) and FEX (which lets the
handheld's ARM chip run games made for PC chips), and picks the right settings for you.

Underneath, it's a normal Linux system (Arch Linux ARM). You never have to touch that part, but
it's there when you want it: switch to a desktop, install apps from the Discover app store, or
open a terminal.

- **Steam's game mode**, the same screens and menus as on a Steam Deck.
- **Tuned out of the box.** The system, the fan and the graphics drivers are all set up so games
  run smoothly. Set a frame limit and play.
- **FSR 4 for DLSS games.** Pick an upscaler for a game on Governor's NeuralScale tab, pick DLSS
  in its settings, and it runs FSR 4, FSR 3 or Snapdragon GSR 2 on the handheld's GPU instead.
- **Governor**, Steamling's own menu inside Steam's Quick Access Menu (the **...** button):
  per-game settings, performance and fan modes, controller and screen calibration, stick lights,
  file sharing, emulator save syncing, remote access and more.
- **Epic, GOG and Amazon games** through the Heroic Games Launcher, right in your Steam library.
- **Game streaming** from your own PC with Moonlight, decoded by the handheld's video hardware,
  and from a PlayStation or Xbox with chiaki-ng and Greenlight.
- **Emulation** through ES-DE and a full set of emulators, if you want it.
- **Gyro aiming** (tilt the handheld to aim), and **TV docking**: plug into a USB-C dock and
  Steam moves to the TV.
- **Updates you can undo.** Updates install from game mode, and a copy of the system is saved
  first, so a bad one can be undone with one button. They come from a fixed, tested set of Arch
  Linux ARM packages, so nothing changes under you until a Steamling update says so. If you'd rather
  have the newest of everything as soon as Arch releases it, you can switch to that.

## Supported devices

Steamling is made for Retroid's Snapdragon 8 Gen 2 (SM8550) handhelds. Each one gets its own
settings automatically the first time it boots, so just grab the download for yours.

<table>
  <tr>
    <th align="left">Handheld</th>
    <th align="left">Status</th>
    <th align="center">Download (0.1.2)</th>
  </tr>
  <tr>
    <td><b>Retroid Pocket 6</b><br><sub>and the RP6 TOP-DPAD</sub></td>
    <td>⭐ <b>Reference device</b><br><sub>Game mode and desktop mode both work</sub></td>
    <td align="center"><a href="https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8550-0.1.2-20261129-sd.img.xz/download"><img alt="Download from SourceForge" src="https://img.shields.io/badge/Download-SourceForge-FF6600?style=for-the-badge&logo=sourceforge&logoColor=white"></a><br><a href="https://sourceforge.net/projects/steamling/files/0.1.2/"><img alt="All files and mirrors" src="https://img.shields.io/badge/Mirrors_%26_checksum-SourceForge-555?style=flat-square&logo=sourceforge&logoColor=white"></a> <a href="https://github.com/Steamling/steamling/releases/latest"><img alt="Release notes on GitHub" src="https://img.shields.io/badge/Release_notes-GitHub-24292F?style=flat-square&logo=github&logoColor=white"></a></td>
  </tr>
  <tr>
    <td><b>Retroid Pocket Nova</b></td>
    <td>🧪 <b>Test build</b><br><sub>Ready to try, and we'd love your report</sub></td>
    <td align="center"><a href="https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8550-0.1.2-20261129-sd.img.xz/download"><img alt="Download from SourceForge" src="https://img.shields.io/badge/Download-SourceForge-FF6600?style=for-the-badge&logo=sourceforge&logoColor=white"></a><br><a href="https://sourceforge.net/projects/steamling/files/0.1.2/"><img alt="All files and mirrors" src="https://img.shields.io/badge/Mirrors_%26_checksum-SourceForge-555?style=flat-square&logo=sourceforge&logoColor=white"></a> <a href="https://github.com/Steamling/steamling/releases/latest"><img alt="Release notes on GitHub" src="https://img.shields.io/badge/Release_notes-GitHub-24292F?style=flat-square&logo=github&logoColor=white"></a></td>
  </tr>
</table>

The big orange button downloads the SD card image (`.img.xz`). If it's slow, **Mirrors & checksum**
lets you pick another SourceForge mirror and has the file's sha256, and **Release notes** says
what's new.

The Nova is a test build: the image is ready and should start, but nobody has told us yet how
Steamling runs on it. If you own one, you can help a lot just by trying it:
[Supported devices](docs/devices.md) explains what to report.

You don't need to build anything yourself. If you want to anyway, the
[build guide](docs/building/README.md) walks you through it from the start.

## Getting started

1. **Get an image.** Download it from the
   [table above](#supported-devices) (the [Releases](https://github.com/Steamling/steamling/releases)
   page has what's new in each). Or build one yourself with the
   [build guide](docs/building/README.md). It's written so you can follow it even if you've never
   built anything on Linux.
2. **Install it** by following the [install guide](docs/install.md).
3. **Play.** Start a game, press the **...** button to open the Quick Access Menu, go to
   **Performance** and set a **Framerate Limit**. If the game still doesn't feel smooth, turn on
   vsync (sometimes called "vertical sync") in the game's own graphics settings.

## Docs

- [Supported devices](docs/devices.md): the RP6 and Nova, docking, the gyro, the NPU, and how to help test the Nova
- [Install guide](docs/install.md): putting Steamling on an SD card, and the first start
- [Install to internal storage](docs/install-to-internal.md): faster loading, uninstalling, and going back to Android
- [Governor](docs/governor.md): Steamling's menu in Steam
- [NPU runtime](docs/npu.md): fetching Qualcomm's NPU runtime, for FSR 4 Lite on the NPU
- [Emulation](docs/emulation-setup.md): playing older consoles' games with ES-DE
- [Heroic Games Launcher](docs/heroic.md): Epic, GOG and Amazon games
- [Cloud gaming](docs/cloud-gaming.md): Xbox Cloud Gaming and GeForce NOW in a browser
- [Game streaming](docs/game-streaming.md): playing games from your own PC, PlayStation or Xbox
- [Android apps](docs/waydroid.md): running Android apps with Waydroid
- [Desktop controls](docs/desktop-controls.md): using the controller in desktop mode
- [Updating Steamling](docs/updating.md): system updates, and what they cover
- [Snapshots and rollback](docs/snapshots.md): undoing an update that broke something
- [Recovering the bootloader](docs/recovering-the-bootloader.md): putting OpenABL 1.2 back on a handheld that updated to 1.3 and stopped starting Steamling
- [Known issues](docs/known-issues.md): what doesn't work yet
- [Building Steamling](docs/building/README.md) and [contributing](CONTRIBUTING.md)
- [About Steamling](docs/about.md): where it came from, and the people it's built on

## Thanks

Steamling stands on a lot of other people's work. It started life as a fork of
[Pocknix](https://github.com/shuuri-labs/pocknix-os) by shuuri-labs, its kernel and device
support come from [ROCKNIX](https://github.com/ROCKNIX/distribution), and much of the handheld
polish, and the Nova's support, comes from
[armada](https://github.com/armada-os/armada). The full list, with my thanks,
is in [About Steamling](docs/about.md).

## License

[GPL-2.0-or-later](LICENSE.md). Third-party parts keep their own licenses; see
[docs/licensing.md](docs/licensing.md).

<sub>Steamling is an independent project and is not affiliated with Valve Corporation or with any
handheld manufacturer.</sub>
