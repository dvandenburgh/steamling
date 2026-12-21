![The steamling sitting with an open book in his lap](images/headers/docs.png)

# Steamling docs

User guides for Steamling. New here? Start with the [project README](../README.md).

The same guides are on every handheld too, as plain text in `/usr/share/doc/steamling`, so you
can read them without a connection.

- [devices.md](devices.md) - the Retroid Pocket 6 and Nova, docking to a TV, the gyro, the NPU,
  and how to help test the Nova
- [install.md](install.md) - writing Steamling to an SD card, installing the bootloader (OpenABL),
  and the first start
- [updating.md](updating.md) - system updates, what they cover, and rolling one back
- [known-issues.md](known-issues.md) - what does not work, or not well, yet
- [governor.md](governor.md) - Steamling's control panel in Steam: per-game tweaks, fan and CPU
  modes, full speed on a charger, adding non-Steam games, file sharing over the network or USB,
  syncing emulator saves with a PC, remote access (SSH), SD card formatting,
  controller calibration, stick lights, display calibration, and system updates
- [npu.md](npu.md) - fetching Qualcomm's NPU runtime over SSH, for Governor's FSR 4 Lite on the
  NPU upscaler
- [emulation-setup.md](emulation-setup.md) - playing older consoles' games: which consoles work,
  where to put your games and BIOS files, and how to change emulator settings
- [heroic.md](heroic.md) - Epic, GOG and Amazon games with the Heroic Games Launcher
- [cloud-gaming.md](cloud-gaming.md) - Xbox Cloud Gaming and GeForce NOW in a browser, and
  starting them from your Steam library
- [game-streaming.md](game-streaming.md) - playing games from your own PC (Moonlight), PS5 or PS4
  (chiaki-ng) and Xbox (Greenlight)
- [waydroid.md](waydroid.md) - running Android apps: setup, installing apps, and app shortcuts
- [desktop-controls.md](desktop-controls.md) - using the controller in desktop mode: moving
  between icons, the pointer, and typing on the on-screen keyboard
- [install-to-internal.md](install-to-internal.md) - moving Steamling from the SD card onto the
  handheld's own storage, the OpenABL menu that picks what starts, uninstalling, and putting the
  handheld back the way it came
- [recovering-the-bootloader.md](recovering-the-bootloader.md) - putting OpenABL 1.2 back on a handheld
  that updated to 1.3 and stopped starting Steamling, with one folder on a microSD card
- [snapshots.md](snapshots.md) - undoing an update with one button, and what to do when an
  update stops the handheld from starting
- [benchmarking.md](benchmarking.md) - for testers: measuring start-up time, battery drain while
  asleep, speeds and temperatures, the controller, frame times and video playback before and
  after a change
- [licensing.md](licensing.md) - the project license and the third-party components it ships
- [about.md](about.md) - where Steamling came from, the projects and people it's built on, and
  who makes it

## For developers

See [CONTRIBUTING.md](../CONTRIBUTING.md) for how to build, test, and submit a change.
[building/](building/README.md) walks you through a build step by step, on Linux or on Windows
with WSL2; [building/advanced.md](building/advanced.md) has every option, and
[building/own-base.md](building/own-base.md) covers building from live Arch Linux ARM and hosting
your own frozen base.
