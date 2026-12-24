# The Steamling guide

These are Steamling's guides, the same ones as on GitHub, kept on the handheld so you can
read them without a connection. Start with the first section if you are new; the folders are
numbered in reading order.

The latest versions are always at https://github.com/Steamling/steamling/blob/main/docs/README.md

## Getting started

Putting Steamling on a handheld, and which handhelds it runs on.

- [Install Steamling](1-getting-started/install.md): write the SD card, install the bootloader (OpenABL) and start Steamling for the first time
- [Install to internal storage](1-getting-started/install-to-internal.md): move Steamling onto the handheld's own storage, uninstall it, or put the handheld back the way it came
- [Supported devices](1-getting-started/devices.md): the Retroid Pocket 6 and Nova, docking to a TV, the gyro, the NPU, and how to help test the Nova

## Playing and everyday use

Governor, heavy games, emulation, other game stores, game streaming, Android apps and the desktop.

- [Governor](2-playing/governor.md): Steamling's menu in Steam: per-game settings, performance and fan modes, upscalers, controller and screen calibration, file sharing, save sync, remote access and updates
- [Heavy PC games](2-playing/heavy-games.md): what to change so a big game runs, what to expect, and which ones can't
- [Qualcomm's NPU runtime](2-playing/npu.md): fetch the runtime that Governor's FSR 4 Lite on the NPU upscaler needs
- [Emulation](2-playing/emulation-setup.md): which consoles work, where your games and BIOS files go, and how to change emulator settings
- [Heroic Games Launcher](2-playing/heroic.md): Epic, GOG and Amazon games
- [Cloud gaming and the web browser](2-playing/cloud-gaming.md): Xbox Cloud Gaming and GeForce NOW, started from your Steam library
- [Streaming games from your PC, PlayStation or Xbox](2-playing/game-streaming.md): play from your own PC (Moonlight), PS5 or PS4 (chiaki-ng) and Xbox (Greenlight)
- [Android apps (Waydroid)](2-playing/waydroid.md): run Android apps with Waydroid
- [Using the controller in desktop mode](2-playing/desktop-controls.md): use the controller in desktop mode: moving around, the pointer and the on-screen keyboard

## Updates and rollback

Keeping the system current, and undoing an update that went wrong.

- [Updating Steamling](3-updates/updating.md): system updates, what they cover, and update channels
- [Snapshots and rolling back an update](3-updates/snapshots.md): undo an update with one button, or recover when one stops the handheld from starting

## When something is wrong

What doesn't work yet, and how to measure a change.

- [Known issues](4-when-something-is-wrong/known-issues.md): what doesn't work, or doesn't work well, yet
- [Recovering the bootloader](4-when-something-is-wrong/recovering-the-bootloader.md): put OpenABL 1.2 back on a handheld that updated to 1.3 and stopped starting Steamling
- [Measuring changes](4-when-something-is-wrong/benchmarking.md): for testers: measure start-up time, sleep drain, speeds, temperatures, controls, frame times and video playback before and after a change

## Building Steamling

Making your own images and packages from source, on a PC.

- [Building Steamling](5-building/building.md): from nothing to a flashable SD card image, step by step
- [Building on a Linux host](5-building/linux-host.md): setting up an x86_64 or aarch64 Linux PC as the build host
- [Building on Windows with WSL2](5-building/wsl.md): building on a Windows 10 or 11 PC with WSL2
- [Building Steamling: the details](5-building/advanced.md): every build option, and how the build fits together
- [Your own base](5-building/own-base.md): building from live Arch Linux ARM and hosting a frozen base of your own
- [Publishing packages and images](5-building/publishing.md): putting out packages and images, for whoever makes the releases
- [Updating a handheld from your own build](5-building/updating-from-your-pc.md): updating a handheld straight from your own build
- [Build troubleshooting](5-building/troubleshooting.md): the errors a build host is most likely to hit, and their fixes

## About

Where Steamling comes from and how it is licensed.

- [About Steamling](6-about/about.md): where it came from, the projects it's built on, and who makes it
- [Licensing](6-about/licensing.md): the project license and the licenses of what it ships
