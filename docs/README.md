![The steamling sitting with an open book in his lap](images/headers/docs.png)

# Steamling documentation

Guides for installing, using and building Steamling. New here? Start with
[Install Steamling](install.md).

Every handheld has a copy of these guides in `/usr/share/doc/steamling`, so you can read them
offline.

## Get started

- [Install Steamling](install.md) - write the SD card, install the bootloader (OpenABL) and
  start Steamling for the first time
- [Install to internal storage](install-to-internal.md) - move Steamling onto the handheld's own
  storage, uninstall it, or put the handheld back the way it came
- [Supported devices](devices.md) - the Retroid Pocket 6 and Nova, docking to a TV, the gyro, the
  NPU, and how to help test the Nova

## Play

- [Governor](governor.md) - Steamling's menu in Steam: per-game settings, performance and fan
  modes, upscalers, controller and screen calibration, file sharing, save sync, remote access and
  updates
- [Heavy PC games](heavy-games.md) - what to change so a big game runs, what to expect, and which
  ones can't
- [Emulation](emulation-setup.md) - which consoles work, where your games and BIOS files go, and
  how to change emulator settings
- [Heroic Games Launcher](heroic.md) - Epic, GOG and Amazon games
- [Cloud gaming](cloud-gaming.md) - Xbox Cloud Gaming and GeForce NOW, started from your Steam
  library
- [Game streaming](game-streaming.md) - play from your own PC (Moonlight), PS5 or PS4
  (chiaki-ng) and Xbox (Greenlight)
- [Android apps](waydroid.md) - run Android apps with Waydroid
- [Desktop controls](desktop-controls.md) - use the controller in desktop mode: moving around,
  the pointer and the on-screen keyboard
- [Qualcomm's NPU runtime](npu.md) - fetch the runtime that Governor's FSR 4 Lite on the NPU
  upscaler needs

## Updates

- [Updating Steamling](updating.md) - system updates, what they cover, and update channels
- [Snapshots and rollback](snapshots.md) - undo an update with one button, or recover when one
  stops the handheld from starting

## Troubleshooting

- [Known issues](known-issues.md) - what doesn't work, or doesn't work well, yet
- [Recovering the bootloader](recovering-the-bootloader.md) - put OpenABL 1.2 back on a handheld
  that updated to 1.3 and stopped starting Steamling
- [Benchmarking](benchmarking.md) - for testers: measure start-up time, sleep drain, speeds,
  temperatures, controls, frame times and video playback before and after a change

## About

- [About Steamling](about.md) - where it came from, the projects it's built on, and who makes it
- [Licensing](licensing.md) - the project license and the licenses of what it ships

## For developers

| Guide | Covers |
|---|---|
| [Building Steamling](building/README.md) | From nothing to a flashable image, on Linux or Windows (WSL2) |
| [Advanced build options](building/advanced.md) | Every option, and how the build fits together |
| [Your own base](building/own-base.md) | Building from live Arch Linux ARM, and hosting a frozen base |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | How to test and submit a change |
