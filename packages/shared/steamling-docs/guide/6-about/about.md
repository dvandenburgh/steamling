# About Steamling

## Why it exists

I wanted my handheld to work like a Steam Deck: turn it on, Steam is there, games just run. ARM
handhelds have amazing hardware, but a proper SteamOS-style experience on them has meant a lot of
tinkering. Steamling is my attempt to close that gap: a gaming system first, with a full Arch
Linux machine underneath for anyone who wants to dig in.

The name is a small joke. A steamling is a baby dragon still learning to breathe fire, so for now
it just puffs steam. That's him in the logo.

## Thank you

Steamling wouldn't exist without the projects and people below. Much of this repo is their work,
carried over with their licenses and credits intact. If you like Steamling, please give them some
love too.

### Projects

| Project | What Steamling owes it |
|---|---|
| **[Pocknix](https://github.com/shuuri-labs/pocknix-os)** by shuuri-labs | Steamling began as its fork: the build system, packaging, session setup and much careful device work. Steamling built from Pocknix's frozen Arch Linux ARM base until it had its own. |
| **[ROCKNIX](https://github.com/ROCKNIX/distribution)** | The kernel, Snapdragon device support and panel refresh calibration. The ROCKNIX ABL first let these handhelds boot Linux at all. |
| **[OpenABL](https://github.com/OpenHandheldCollective/OpenABL)** by the Open Handheld Collective | The bootloader Steamling installs today, carrying the ROCKNIX ABL on |
| **[armada](https://github.com/armada-os/armada)** | HDR and color work, suspend fixes, gamescope and MangoHud patches, RP6 firmware, many kernel fixes, the Retroid Pocket Nova port (kernel, device tree, controls and audio), and [Armada Proton](https://github.com/armada-os/armada-proton) |
| **[PortareOS](https://github.com/portare-ch/portareos)** | SM8550 kernel fixes from its Nova work, with the measurements behind them |
| **[RetroForge](https://github.com/retroforge-linux/os-build)** | Kernel fixes for the GPU driver, video decoding, storage and audio, some of them carried on from Kettle Linux |
| **[thorch](https://github.com/thorch-os/thorch)** | Power and suspend work shared with armada |
| **[Arch Linux ARM](https://archlinuxarm.org/)** | The base everything sits on |
| **Valve** | SteamOS, the ARM Steam client, [gamescope](https://github.com/ValveSoftware/gamescope), [steamos-manager](https://gitlab.steamos.cloud/holo/steamos-manager), the Steam Frame kernel and packaging sources behind several fixes, and showing what a handheld PC should feel like |
| **[FEX-Emu](https://github.com/FEX-Emu/FEX)** | Runs x86 games and Steam's Windows tools on ARM. Close to magic. |
| **[Mesa](https://www.mesa3d.org/)** | The Turnip and Freedreno open Adreno drivers |
| **[KDE](https://kde.org/)** and **[Plasma Mobile](https://plasma-mobile.org/)** | Desktop mode |
| **[CachyOS](https://cachyos.org/)** | System tuning ideas and [Proton-CachyOS](https://github.com/CachyOS/proton-cachyos) |
| **[GloriousEggroll](https://github.com/GloriousEggroll/proton-ge-custom)** | Proton-GE |
| **[ChimeraOS](https://chimeraos.org/)** | The gamescope session setup game mode borrows from |
| **[sched-ext](https://github.com/sched-ext/scx)** | The LAVD CPU scheduler |
| **[Decky Loader](https://github.com/SteamDeckHomebrew/decky-loader)** | What Governor runs on |
| **[InputPlumber](https://github.com/ShadowBlip/InputPlumber)** by ShadowBlip | Controller handling |
| **[MangoHud](https://github.com/flightlessmango/MangoHud)** | The performance overlay |
| **[Winlator-NeuralScale](https://github.com/michaelisomer-cyber/Winlator-NeuralScale)** by michaelisomer-cyber | What Governor's NeuralScale started from. Its shaders, for AMD's FSR and Qualcomm's Snapdragon GSR, are still at work in it |
| **GPcal** by Kdog (Cyril Delétré) | The stick calibration math in Governor |
| **[ES-DE](https://es-de.org/)**, **[RetroArch and libretro](https://www.libretro.com/)** | The emulation front ends, with christianhaitian's ArkOS cores and every emulator packaged here: Dolphin, Cemu, Azahar, Flycast, Mupen64Plus-Next, SwanStation, ARMSX2, RPCS3, Vita3K and xemu |
| **Bricolage Grotesque** | The open font (SIL OFL) of the Steamling wordmark |

### People

Many fixes in `kernel/` and `packages/` were written by individual developers, and their names
stay on every patch and script. To name some: Neil Armstrong, Konrad Dybcio, Philippe Simons,
Teguh Sobirin, tiopex, spycat88, John Williams, virtudude, jaewun, JS Deck, enjihn,
sunshineinabox, Diogo Trindade, Luke Johnson, Changwoo Min, Jacob Cook, Ashketchup and many more.
Thank you all. [PATCHES.md](https://github.com/Steamling/steamling/blob/main/PATCHES.md) records where each patch came from.

If you see your work here and I've credited it wrong or missed you, please open an issue and I'll
fix it.

## The developer

I'm David J. Vandenburgh. By day I work in IT and cloud operations: mostly Azure, Kubernetes and a
lot of PowerShell. At home I build my own kernels and have run Arch on just about everything.

Before this, I spent years in the Android custom ROM scene as **Seraph08** on XDA Developers,
mostly on OnePlus phones: the OnePlus 2 and X, the 3 and 3T, the 5 and 5T and later. I was an
official member of the BrokenROM team (BrokenOS), building and maintaining ROMs for those
devices. That's where I learned most of what I know about kernels, device trees and getting an OS
to boot on hardware never meant to run it, which is pretty much what Steamling is.

Handhelds feel a lot like those early OnePlus days: great hardware, a community that loves to
tinker, and plenty of room to make things better. Steamling is my way back into it.

## Get involved

Bug reports, fixes and emulator configs are all welcome. See [CONTRIBUTING.md](https://github.com/Steamling/steamling/blob/main/CONTRIBUTING.md),
or open an issue on [GitHub](https://github.com/Steamling/steamling/issues).
