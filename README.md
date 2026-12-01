<p align="center">
  <img src="docs/images/steamling-social.png" alt="Steamling: a little red dragon absorbed in his handheld, beside the steamling wordmark" width="760">
</p>

<h3 align="center">A SteamOS-style gaming system for Snapdragon handhelds, built on Arch Linux ARM</h3>

<p align="center">Turn it on, land in Steam, pick a game and play.</p>

<p align="center">
  <a href="LICENSE.md"><img alt="license: GPL-2.0-or-later" src="https://img.shields.io/badge/license-GPL--2.0--or--later-blue"></a>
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

Steamling is my attempt at a SteamOS that feels at home on an ARM handheld. You boot straight into
Steam's gaming mode, Proton is picked for you, and Windows games run through FEX. Underneath it's
a normal Arch Linux ARM system, so you can drop into a desktop, install Flatpaks from Discover, or
open a terminal and do whatever you like.

- **Steam gaming mode** on the ARM Steam client, the same interface as a Steam Deck.
- **Tuned out of the box.** It ships its own kernel (based on ROCKNIX's), and the scheduler, fan
  curve and graphics drivers are set up for smooth frame times. Set a frame cap and play.
- **Governor**, a Quick Access Menu plugin for per-game settings, fan and CPU modes,
  controller and screen calibration, stick lights, SD card formatting, file sharing over the
  network or a USB cable, emulator save sync with your PC, and SSH.
- **Epic, GOG and Amazon games** through the Heroic Games Launcher, right in your Steam library.
- **Emulation** through ES-DE and a full set of emulators, if you want it.
- **Gyro and TV docking** on the Retroid Pocket 6: gyro aiming through Steam Input, and game mode
  moves to a TV when you plug in a USB-C dock.
- **A stable base.** Packages come from a frozen snapshot of Arch Linux ARM, so things don't shift
  under you. If you'd rather live on the edge, you can switch to rolling Arch.

## Supported devices

Every chip has a ready-made image: find your handheld and grab the image on its row.

| Chip | Handhelds | Status | Image |
|---|---|---|---|
| Snapdragon 8 Gen 2 (SM8550) | **Retroid Pocket 6** (and TOP-DPAD), Retroid Pocket Nova, AYN Odin 2 / Mini / Portal, AYN Thor, AYANEO Pocket ACE / DMG / DS / EVO / S | ⭐ The Retroid Pocket 6 is the reference device: game mode and desktop mode both work. 🧪 The rest are test builds | **[Download](https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8550-0.1.2-20261129-sd.img.xz/download)** |
| Snapdragon 865 (SM8250) | Retroid Pocket 5, Flip 2, Mini, Mini V2, AYN Thor Lite, MANGMI Air Y Pro, MANGMI Pocket Max, AYANEO Pocket MICRO 2 | 🧪 Test builds | **[Download](https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8250-0.1.2-20261130-sd.img.xz/download)** |
| Snapdragon 8 Gen 3 (SM8650) | AYANEO Pocket S2, KONKR Pocket FIT | 🧪 Test builds | **[Download](https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8650-0.1.2-20261201-sd.img.xz/download)** |
| Snapdragon 8 Elite (SM8750) | AYN Odin 3, AYN Odin 3 Portal, KONKR Pocket FIT Elite | 🧪 Test builds | **[Download](https://sourceforge.net/projects/steamling/files/0.1.2/steamling-sm8750-0.1.2-20261201-sd.img.xz/download)** |

One image covers every handheld in its row's chip family, and picks the right settings for yours
when it boots. The [latest release](https://github.com/Steamling/steamling/releases/latest) has
the checksums and what's new.

A test build is a ready-to-flash image whose device support comes from
[armada](https://github.com/armada-os/armada), where these handhelds already run, but nobody has
reported back on Steamling on it yet. If you own one, you can help a lot just by trying it:
[Supported devices](docs/devices.md) explains what to report.

Rather build your own? `./build.sh` builds the Snapdragon 8 Gen 2 image (the same as
`./build.sh --sm8550`); add `--sm8250`, `--sm8650` or `--sm8750` for the other chips, or `--all`
for every one. The [build guide](docs/building/README.md) walks you through everything before
that step.

## Getting started

1. **Get an image.** Download the one for your handheld's chip from the
   [table above](#supported-devices) (the [Releases](https://github.com/Steamling/steamling/releases)
   page has what's new in each). Or build one yourself with the
   [build guide](docs/building/README.md). It's written so you can follow it even if you've never
   built anything on Linux.
2. **Install it** by following the [install guide](docs/install.md).
3. **Play.** Launch a game, open the Quick Access Menu, go to **Performance** and set a
   **Framerate Limit**. If it still doesn't feel smooth, try the game's own vsync setting.

## Docs

- [Supported devices](docs/devices.md): the full list, and how to help test one
- [Install guide](docs/install.md): flashing, the bootloader, first boot
- [Install to internal storage](docs/install-to-internal.md): faster loading, uninstalling, going back to stock
- [Governor](docs/governor.md): the Quick Access Menu plugin
- [Emulation](docs/emulation-setup.md): ES-DE, ROMs and BIOS files
- [Heroic Games Launcher](docs/heroic.md): Epic, GOG and Amazon games
- [Android apps](docs/waydroid.md): Waydroid
- [Updating Steamling](docs/updating.md): system updates, and what they cover
- [Snapshots and rollback](docs/snapshots.md): getting back from a bad update
- [Known issues](docs/known-issues.md)
- [Building Steamling](docs/building/README.md) and [contributing](CONTRIBUTING.md)
- [About Steamling](docs/about.md): where it came from, and the people it's built on

## Thanks

Steamling stands on a lot of other people's work. It started life as a fork of
[Pocknix](https://github.com/shuuri-labs/pocknix-os) by shuuri-labs, its kernel and device
support come from [ROCKNIX](https://github.com/ROCKNIX/distribution), and much of the handheld
polish, and the support for every handheld besides the RP6, comes from
[armada](https://github.com/armada-os/armada). The full list, with my thanks,
is in [About Steamling](docs/about.md).

## License

[GPL-2.0-or-later](LICENSE.md). Third-party parts keep their own licenses; see
[docs/licensing.md](docs/licensing.md).
