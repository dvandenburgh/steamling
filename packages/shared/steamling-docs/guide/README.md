# The Steamling guide

These are Steamling's guides, the same ones as on GitHub, kept on the handheld so you can
read them without a connection. Start with the first section if you are new; the folders are
numbered in reading order.

The latest versions are always at https://github.com/Steamling/steamling/blob/main/docs/README.md

## Getting started

Putting Steamling on a handheld, and which handhelds it runs on.

- [Install Steamling](1-getting-started/install.md): writing Steamling to an SD card, installing the bootloader (OpenABL), and the first start
- [Install Steamling to internal storage (and uninstall)](1-getting-started/install-to-internal.md): moving Steamling from the SD card onto the handheld's own storage, the OpenABL menu that picks what starts, uninstalling, and putting the handheld back the way it came
- [Supported devices](1-getting-started/devices.md): the Retroid Pocket 6 and Nova, docking to a TV, the gyro, the NPU, and how to help test the Nova

## Playing and everyday use

Governor, emulation, other game stores, game streaming, Android apps and the desktop.

- [Governor](2-playing/governor.md): Steamling's control panel in Steam: per-game tweaks, fan and CPU modes, full speed on a charger, adding non-Steam games, file sharing over the network or USB, syncing emulator saves with a PC, remote access (SSH), SD card formatting, controller calibration, stick lights, display calibration, and system updates
- [Qualcomm's NPU runtime](2-playing/npu.md): fetching Qualcomm's NPU runtime over SSH, for Governor's FSR 4 Lite on the NPU upscaler
- [Emulation](2-playing/emulation-setup.md): playing older consoles' games: which consoles work, where to put your games and BIOS files, and how to change emulator settings
- [Heroic Games Launcher](2-playing/heroic.md): Epic, GOG and Amazon games with the Heroic Games Launcher
- [Cloud gaming and the web browser](2-playing/cloud-gaming.md): Xbox Cloud Gaming and GeForce NOW in a browser, and starting them from your Steam library
- [Streaming games from your PC, PlayStation or Xbox](2-playing/game-streaming.md): playing games from your own PC (Moonlight), PS5 or PS4 (chiaki-ng) and Xbox (Greenlight)
- [Android apps (Waydroid)](2-playing/waydroid.md): running Android apps: setup, installing apps, and app shortcuts
- [Using the controller in desktop mode](2-playing/desktop-controls.md): using the controller in desktop mode: moving between icons, the pointer, and typing on the on-screen keyboard

## Updates and rollback

Keeping the system current, and undoing an update that went wrong.

- [Updating Steamling](3-updates/updating.md): system updates, what they cover, and rolling one back
- [Snapshots and rolling back an update](3-updates/snapshots.md): undoing an update with one button, and what to do when an update stops the handheld from starting

## When something is wrong

What doesn't work yet, and how to measure a change.

- [Known issues](4-when-something-is-wrong/known-issues.md): what does not work, or not well, yet
- [Recovering the bootloader](4-when-something-is-wrong/recovering-the-bootloader.md): putting OpenABL 1.2 back on a handheld that updated to 1.3 and stopped starting Steamling, with one folder on a microSD card
- [Measuring changes](4-when-something-is-wrong/benchmarking.md): for testers: measuring start-up time, battery drain while asleep, speeds and temperatures, the controller, frame times and video playback before and after a change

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

- [About Steamling](6-about/about.md): where Steamling came from, the projects and people it's built on, and who makes it
- [Licensing](6-about/licensing.md): the project license and the third-party components it ships
