![The steamling peeking up over the edge at a panel of sliders and switches](images/headers/governor.png)

# Governor

**Governor** is Steamling's control panel, built into Steam's game mode. It lets you tune the
handheld and look after the system without leaving the couch, and without ever opening a
terminal. It's named after the spinning part that keeps a steam engine at the right speed, and it
used to be called Steamling Control. (Under the hood it's a plugin for Decky, a popular add-on
system for Steam's game mode.)

To open it, press the **...** button to bring up Steam's **Quick Access Menu**, go to the tab with
the Governor icon (a little steam-engine governor; plain Decky shows a plug there), and pick
**Governor**. The **Decky Store** and **Decky Settings** rows sit under it.

![The Decky tab with the Governor icon: Governor at the top, then Decky Store and Decky Settings](images/governor-decky-tab.jpeg)

The plugin is split into six tabs. Switch between them with **L1/R1** or by tapping the icons:

| Tab (icon) | What it does |
|---|---|
| This Game (a cartridge) | One game's settings, or the Default for every game: suggested settings, game tweaks, per-game performance, the shader cache, sharing a game's config |
| NeuralScale (a small frame scaled up, with a sparkle) | The upscaler for one game: which one, its sharpness, fixes for a game that looks wrong upscaled, Steam launch options to copy or add, and whether the NPU is set up |
| Performance (a gauge) | The performance overlay, the CPU scheduler and fan curve, a live system monitor |
| Controller (a gamepad) | Stick and trigger calibration, stick dead zone and full tilt, face button letters, back paddles, rumble, stick lights |
| Files (a folder) | Add non-Steam games, share your files over the network or a USB cable, SSH, sync emulator saves with a PC, format a microSD card for Steam |
| System (a gear) | System updates and rollback, display refresh calibration and the menu width, your versions, restart game mode |

Settings save automatically as you change them. The panel only shows what your handheld has:
no fan, no fan curve; a gamepad driver that can't be calibrated, no calibration; and so on.

## This Game

![The This Game tab with Default picked: every game without settings of its own uses these, then Game Tweaks](images/governor-this-game.jpeg)

### Game tweaks

![Game Tweaks for the Default: audio buffer, Disable Xalia on, Disable Touchscreen off, and no environment variables set](images/governor-games.jpeg)

Tweaks can be set globally (the **Default** entry in the **Game** dropdown) or per game.
Every installed Steam game is listed, and so are non-Steam shortcuts (marked `· non-Steam`).
If you open the menu while a game is running, that game is preselected. To override the
defaults for one game, select it and flip **Use Per-Game Settings** on.

For a game, two sections follow: **Game Tweaks** (they apply the next time the game starts,
except where noted) and **Performance**. The Default entry only has Game Tweaks: the
handheld-wide CPU scheduler and fan curve are on the [Performance](#performance) tab. A game's
settings are also reachable from its library page: **Manage → Governor Settings**.

**Game Tweaks**

- **Proton Version** (per game only): the compatibility tool Steam launches the game with,
  the same setting as the game's **Properties → Compatibility**.
- **FEX Preset**: **Default**, **Fast**, or **Compatible**. FEX is what lets the handheld run
  games made for PC chips, by translating them as they run. **Fast** cuts some corners for more
  frames per second; **Compatible** translates more carefully, so try it if a game misbehaves
  (crashes, strange physics, odd audio). **Default** runs FEX the way Proton sets it up,
  including any FEX settings Valve has made for that game in Steam.
- **Audio Buffer**: **Game default**, **60**, **90**, or **120 ms**. Raising the buffer stops
  audio crackling in busy scenes, at the cost of the sound arriving a tiny bit later. 120 ms
  clears crackle and is inaudible in most games. Keep it low (or on Game default) for
  timing-sensitive games: rhythm games, fighting games, anything where you play to the beat or
  need tight audio cues.
- **Mesa Version** (per game only): run the game on a different Turnip (GPU driver) build
  than the system default, when more than one is installed.
- **Disable Xalia**: on by default. Xalia is Proton's controller-navigation helper and costs
  CPU in every game; turn this off only for a game that needs it.
- **Disable Touchscreen**: switches the touchscreen off while the game runs, so a thumb
  resting on the screen edge cannot fire stray taps. It comes back as soon as the game exits.
  While it is off, touch is off everywhere, the Steam overlay and on-screen keyboard included;
  use the controls there. Unlike the other tweaks this one takes effect immediately, even
  mid-game, and it works for every game Steam launches, native and emulators included.
- **Controller Type** (per game only): the kind of controller the game sees while it runs:
  **Steam Deck** (the default), **Xbox 360**, **Xbox Series** or **DualSense**. This only makes a
  difference when Steam Input is turned off for the game (the game's controller settings in
  Steam), because with Steam Input on the game talks to Steam's virtual pad either way. Pick
  DualSense for a game or emulator with native PlayStation support, or an Xbox pad for one that
  can't find the controller at all. It switches when the game starts and goes back when it
  closes.
- **Environment Variables**: for advanced users, extra settings passed to the game when it
  starts, the same as a Steam launch option. Leave it empty if you don't know you need it.

**Performance** (per game only): the CPU and fan modes to use while this game runs, or **Same as
Performance tab** to follow the Performance tab.

### Suggested settings

When a game has known-good settings on file, picking it shows **Suggested Settings**: what they
would change, why, and which handheld they were tested on. **Use Suggested Settings** turns on
per-game settings for that game and fills them in; you can still change anything afterwards.

The list that ships with Steamling starts empty, because a suggestion should come from someone
actually playing the game on one of these handhelds. To add your own (this part is for people
comfortable editing files in a terminal), create `/etc/steamling/game-suggestions.json` on the
handheld:

```json
{
  "games": {
    "1234560": {
      "name": "Some Game",
      "settings": { "fexProfile": "fast", "audioLatency": "90" },
      "proton": "",
      "note": "Fast preset runs it at a steady 60 with no glitches; 90 ms clears the crackle.",
      "tested": "Retroid Pocket 6, October 2026"
    }
  }
}
```

The number is the game's Steam app ID (in its store page address). `settings` takes the same
names the per-game tweaks use: `fexProfile` (`default`, `fast`, `compatible`), `audioLatency`
(`60`, `90`, `120`), `mesaVersion`, `fanMode`, `lavdMode`, `gamepadType`, `disableXalia`,
`touchDisabled` and `envVars`. `proton` is optional. If a setup works well for you, please share
it in an issue so it can go into the shipped list
(`packages/shared/steamling-decky/steamling-control/py_modules/steamling_control/game-suggestions.json`).

### Shader cache

Games prepare small graphics programs called shaders and Steam keeps them, so the game doesn't
have to prepare them again. With a game picked, **Clear Shader Cache** shows how much of that Steam
has kept for it, and throws it away. That fixes some graphics glitches and odd stutter after a
driver or game update. The game builds its shaders again as it runs, so expect a little stutter the first time
through. It's greyed out while the game is running.

### Sharing a game's config

With per-game settings on, the **Share Settings** section exports the game's settings to a
`<name>.steamling.json` file in `~/SteamlingGameConfigs`, and imports one, so a tuned setup can
be passed to other Steamling users. Importing overwrites that game's settings.

## NeuralScale

![The top of the NeuralScale tab: what it does, the Game picker reading Pick a game, and the FSR 4 Lite on the NPU line saying it's ready](images/governor-neuralscale.jpeg)

**NeuralScale** makes a game's DLSS setting run another upscaler on the handheld's GPU: **FSR 4
Lite**, **FSR 4**, **FSR 3** or **Snapdragon GSR 2**. The game is told it has an NVIDIA RTX card
so it offers DLSS at all; pick DLSS in its graphics settings, at the quality level you want. It
only helps games that have DLSS. This is [NeuralScale](https://github.com/Steamling/neuralscale),
made for Winlator by michaelisomer-cyber. The tab shows when the NeuralScale package is
installed.

Apart from Automatic, its settings belong to one game at a time. The **Game** dropdown, which reads **Pick a game**
until you do, is the same pick as on the This Game tab (switching one switches the other), and
the game needs **Use Per-Game Settings** on. The
same settings are in the game's **Manage → Governor Settings** too.

### Games with DLSS

**Automatic**, in the **Games With DLSS** section, turns the upscaler on by itself in every game
that ships DLSS. Pick the upscaler those games get, or **Off**, which is where it starts. A game
follows it until you pick an **Upscaler** for that game, **Off** included; **Automatic** at the
top of the game's Upscaler list hands the game back to it. Whether a game ships DLSS is checked
when it starts, by looking through its files for NVIDIA's DLSS library, and the answer is kept
until Steam updates the game. The game's settings show what the check found. You still pick DLSS
in the game's own graphics settings.

### Upscaler

- **Upscaler**: which upscaler the game's DLSS runs, **Off**, or **Automatic** when the Games
  With DLSS setting is on. FSR 4 Lite is the one to try
  first; the full FSR 4 costs more, and its author has seen ghosting with it.
- **Sharpness**: how much the upscaled picture is sharpened, from **Off** to **100%**.
- **NPU Power** (only for the NPU choice): **Balanced**, **Turbo** or **Maximum**. Higher keeps
  the NPU clocked up for steadier frame times, and costs battery and heat. It's read when the
  game starts.

Keep the game's own resolution at the screen's (1920x1080 on the RP6, which is also the size FSR
4 works at) and leave Steam's Game Resolution at its default: DLSS's quality level is what lowers
the size the game draws at. Turning the upscaler on takes effect from the game's next launch (a
brand-new game sets up its Windows files on the first launch, so give it two). After that you
can switch between upscalers, change the sharpness or set it to **Off** while the game runs, and
the change shows straight away; while a game runs, a line under the settings shows which
upscaler is working and at what resolution. If a game misbehaves while it thinks it has an RTX
card, set the Upscaler back to **Off** and restart the game.

![The Upscaler list: Off, FSR 4 Lite, FSR 4, FSR 3, Snapdragon GSR 2, and FSR 4 Lite on the NPU (experimental)](images/governor-neuralscale-upscalers.jpeg)

An **FSR 4 Lite on the NPU** choice appears too once Qualcomm's QNN runtime is on the handheld;
[Qualcomm's NPU runtime](npu.md) shows how to fetch it, and the **FSR 4 Lite on the NPU** line
at the top of the tab says whether it's ready. It is experimental: the NPU code was made for newer
chips and hasn't been proven on the RP6 yet.

### Game fixes

![The game fixes under FSR 4 Lite: Color Fix off, Force Auto Exposure off, Low-Res Motion Data off](images/governor-neuralscale-fixes.jpeg)

Only for a game that looks wrong with the upscaler on; leave them alone otherwise. They show once
the Upscaler is on, and apply from the game's next launch.

- **Color Fix**: for colors that come out washed out, too dark or too bright. **Standard (sRGB)**
  suits most games; **HDR (PQ)** is for a game running in HDR.
- **Force Auto Exposure**: for a picture that flickers, or jumps between too bright and too dark.
- **Low-Res Motion Data**: for moving things that smear or leave trails.
- **Reported Video Memory**: **4**, **6** or **8 GB**, for a game that won't start, or keeps its
  textures low, because it thinks the graphics card is too small. The GPU shares the handheld's
  memory, so stay under what yours has.
- **Unlock DLSS in Red Dead Redemption 2** (only shown for that game): patches the game in memory
  so its menu offers DLSS. It only works on versions without Arxan anti-tamper.

### Troubleshooting

**Detailed Log** saves NeuralScale's step-by-step messages, along with Proton's log for the game,
to `~/.cache/steamling-neuralscale/logs/steam-<appid>.log`, from the next launch. It also lists
the DLLs the game loads, which shows whether it picked up the DLSS bridge. Turn it on when you're
reporting a problem with the upscaler, attach that file, and turn it off again after.

### Launch options

Some people would rather keep a game's settings in Steam's launch options, where they stay with
the game. **Launch Options...** builds the tab's settings into a launch options line for you, so
nothing has to be typed. Pick the settings in the menu that opens, then:

![The Launch Options section at the bottom of the NeuralScale tab, with no game picked yet, and its Launch Options... button](images/governor-neuralscale-launch-section.jpeg)

- **Copy** puts the line on the clipboard. In Steam, open the game's **Properties**, and paste it
  into **Launch Options**.
- **Add to Game** writes it into the game's launch options for you, keeping anything else that's
  already there. It's there once a game is picked in the **Game** dropdown; with none picked,
  the menu only offers Copy.
- **Remove from Game** takes NeuralScale's launch options back out.

Launch options win over the tab's settings for that game, and the tab says so when a game has
some.

![The Launch Options menu with FSR 4 Lite picked, the line it builds, and the Copy and Close buttons](images/governor-neuralscale-launch-options.jpeg)

A copied line looks like this:

```text
NEURALSCALE=fsr4_1_lite_gpu NEURALSCALE_SHARPNESS=50 steamling-game-launch %command%
```

Each setting has its own launch option:

| Launch option | Setting |
|---|---|
| `NEURALSCALE=fsr4_1_lite_gpu`, `fsr4_1_full_gpu`, `fsr3`, `sgsr2`, `fsr4_1_lite_npu` or `off` | Upscaler |
| `NEURALSCALE_SHARPNESS=0` to `100` | Sharpness |
| `NEURALSCALE_POWER=turbo` or `burst` | NPU Power (Turbo or Maximum) |
| `NEURALSCALE_COLOR=srgb` or `pq` | Color Fix |
| `NEURALSCALE_AUTO_EXPOSURE=1` | Force Auto Exposure |
| `NEURALSCALE_NO_DISPLAY_MV=1` | Low-Res Motion Data |
| `NEURALSCALE_VRAM_MB=6144` (in MB) | Reported Video Memory |
| `NEURALSCALE_RDR2=1` | Unlock DLSS in Red Dead Redemption 2 |
| `NEURALSCALE_LOG=2` | Detailed Log |

`steamling-game-launch %command%` at the end is what Governor puts in every game's launch options
anyway; it's what reads the rest.

## Performance

How hard the handheld runs, and the numbers that show whether a change helped.

### On a charger

Steam's power profile (Performance, Balanced or Powersave, in the Quick Access Menu) saves
battery by holding the chip's speed down. While the handheld is on a fast charger (one that
supports USB Power Delivery) or a powered dock, there's no battery to save, so it runs at full
Performance speed instead. Unplug it and your profile's own speed comes back. Steam keeps showing
the profile you picked the whole time.

A basic USB charger, like an old phone brick or a PC's USB port, doesn't count. It can't keep up
with a game, so the battery still drains on one, and your profile keeps applying there.

To turn this off, or to step up only to Balanced, add a `[general]` section to
`/etc/steamling/power-profiles.conf` in a terminal (create the file if it isn't there):

```ini
[general]
charger_profile =
```

Leave the value empty to turn it off, or write `Balanced`. Then run
`sudo systemctl restart steamling-perfd`.

### Performance overlay

Shows live numbers on top of the game: **FPS only**, a **Compact bar** (FPS, CPU, GPU, RAM and
battery in one line along the top), **Detailed** (adds clock speeds, temperatures and power
draw) or **Everything**. It's the same overlay as Steam's own **Performance Overlay** setting in
the Quick Access Menu, so changing either one changes it. The level you pick here stays from
game to game (Steam's own setting resets with every game it starts).

![The Performance tab: the overlay on the Compact bar, then the CPU scheduler on Autopilot and the fan curve on Moderate](images/governor-overlay.jpeg)

### CPU scheduler and fan curve

- **CPU Scheduler** (how the processor shares out its work): **Autopilot** (the default; it
  adapts to what's running) or **Performance** (keeps the processor working hard, at the cost of
  battery and heat).
- **Fan Curve** (how fast the fan spins as the handheld warms up): **Quiet**, **Moderate**, or
  **Performance**.

Both apply right away, to everything. A game with its own Performance settings on the
[This Game](#this-game) tab uses those while it runs.

### System monitor

Turn on **Show Live Readings** to see what the handheld is doing while the menu is open: how busy
the CPU is and each core cluster's clock, the GPU clock, CPU, GPU and battery temperatures, the
battery level and how much power it's drawing or taking in, memory use and the fan. It reads
every 2 seconds and only while switched on and the menu is open, so it costs nothing otherwise.
For numbers on top of the game itself, use the performance overlay above.

**Battery Health** shows how much charge the battery holds now compared with when it was new, and
how many charge cycles it has been through. Batteries slowly lose capacity with use, so a figure
in the 80s or 90s after a year or two is normal. On a new handheld it can read high or jump around
for the first few full charges while the battery learns its own capacity.

## Controller

![The Controller tab: Calibrate Controller, then Stick Response with both sticks on their calibrated dead zone and full tilt at the edge](images/governor-controller.jpeg)

- **Calibration**: **Calibrate Controller**, then **Start**, walks each stick and trigger to its edge and back, then
  shows live readings to check (a full push reads 100 at the edge, 0 at rest). **Save** keeps
  it across reboots, **Discard** drops it, **Reset to Defaults** returns to the driver's
  values. The controller is paused for Steam while it runs, so **Cancel** works by touch.
  It works on the Retroid Pocket 6 and the Nova.
- **Stick Response**: per stick, the **dead
  zone** (how far it moves before it registers, from half to three times the calibrated size)
  and **full tilt** (how far you push to reach 100%, from the edge in to 80% of the way). Raise
  the dead zone if a stick drifts; bring full tilt in if you can't quite reach the edge. They sit
  on top of the calibration, so recalibrating keeps them, and they apply everywhere, desktop
  mode included. For a response curve, use the game's controller settings in Steam.
- **Face Buttons** (on a handheld lettered the Nintendo way, like the Retroid Pocket 6): Steam's
  menus go by position, so out of the box the button printed B confirms and A goes back.
  **Menus Follow the Letters** swaps them while Steam's own menus are up, so the printed A
  confirms and B goes back. As soon as a game starts the buttons go back to where Steam and the
  game expect them, so a Steam game gets A at the bottom and the emulators keep their A on the
  right. The in-game overlay keeps the game's layout too.

  ![Face Buttons with Menus Follow the Letters switched on, between the stick settings and Rumble](images/governor-face-buttons.jpeg)
- **Back Paddles** (the Retroid Pocket 6; the Nova has none): make a paddle press another button (A, B, X,
  Y, a bumper, a stick click, Select or Start) everywhere: in game mode, desktop mode and
  emulators started outside Steam. **Confirm** and **Back** press Steam's A and B (the bottom
  and right buttons) everywhere, emulators included, so the paddles never swap sides when a game
  starts. Out of the box the right paddle is Confirm and the left one is Back. Set as **Back
  button**, Steam sees them as the Steam Deck's L4/R4 and you can map them per game in Steam
  Input instead, which is usually the better choice for Steam games.
- **Rumble**: **Enable Rumble** switches vibration on or off for every game, and **Strength**
  sets it to 25, 50, 75 or 100%. The choice is kept across reboots.
- **Gyro** (the Retroid Pocket 6): switches the gyro off or on. Gyro aiming itself is set up per
  game in Steam's controller settings; see [Supported devices](devices.md#gyro). Switching
  restarts the controller, so it drops out for a moment.
- **Stick Lights** (the Retroid Pocket 6 and Nova): **Enable**, **Link Left & Right** to give both
  sticks one colour, then **Color**, **Saturation** and **Brightness** per stick, each with a
  strip underneath showing what it picks. **Show Battery Level** keeps your colours while the
  battery is healthy and only takes over when it needs attention: yellow at 40%, orange at 30%
  and red at 20%, blinking red at 10% and below. While charging the rings are amber until the
  battery is nearly full, then your colours come back. Each ring keeps its own brightness either way.

  ![Rumble on at 50% strength, then Stick Lights, still switched off](images/governor-rumble.jpeg)

  ![Link Left & Right off: the left stick's saturation and brightness, then the right stick's own sliders](images/governor-stick-lights.jpeg)

  ![Stick Lights on with Link Left & Right on: one set of sliders, Both Sticks, for the two](images/governor-stick-lights-linked.jpeg)

## Files

### Adding non-Steam games

![The Files tab: Add Non-Steam Game, then File Sharing with Samba not installed yet (a 7.4 MB download) and its Install Samba button](images/governor-add-game.jpeg)

Steam's own **Add a Non-Steam Game** dialog does not work on Steamling, so add them here:

1. In the **Files** tab, press **Add Non-Steam Game**.
2. A file picker opens in your home folder. Find the file that starts the game (a Windows
   `.exe`, or a Linux program or script) and select it.
3. Give it a name, and choose whether to **Launch with Proton**. This switches on
   automatically for `.exe` files: Windows programs need it, Linux ones don't.
4. Press **Add to Library**. The game appears in your Steam library right away, and also
   in the **Game** dropdown on the [This Game](#this-game) tab, so you can give it settings of
   its own.

### File sharing

**Share My Home Folder** makes the handheld's files show up as a shared folder on your home
network, so you can drag ROMs, BIOS files and emulator firmware onto it from another computer. The first time, it offers a small download.
The same toggle is in **Steamling Tools** on the desktop side.

> **There is no password.** Anyone on the same network can read and write your home folder, so
> turn it off when you are done. See
> [copying files over the network](emulation-setup.md#copying-files-over-the-network) for how to
> connect.

### Remote access

**Allow SSH Logins** lets you control the handheld by typing commands on another computer
(SSH is the standard way to do that). Once it's on, it shows the exact `ssh deck@...` line to type.
It's the same switch as in **Steamling Tools**. Most people never need this.

> Every Steamling starts with the same password. Change yours before you turn this on: switch to
> desktop mode, open the **Konsole** app and run `passwd`.

![The Files tab: Samba not installed yet, then Remote Access with SSH on and the line to type](images/governor-remote-access.jpeg)

### Save sync

**Sync Emulator Saves** keeps your RetroArch saves and save states (`~/Emulation/Saves` and
`~/Emulation/States`) the same on the handheld and your PC, using
[Syncthing](https://syncthing.net). Save on one, carry on from the same spot on the other. It
works over your home network, and over the internet when the two aren't on the same one.
Nothing leaves the handheld until you pair it with a device yourself.

![Save Sync with Syncthing off, then USB File Transfer](images/governor-save-sync.jpeg)

To pair it with your PC:

1. Install Syncthing on the PC and open its web page (it opens at `http://127.0.0.1:8384`).
2. On the handheld, turn on **Sync Emulator Saves**. Its device ID appears underneath.
3. On the PC, choose **Add Remote Device** and type in the handheld's device ID.
4. Within a minute, an **Accept** button with the PC's name shows up on the handheld. Press it.
5. Back on the PC, Syncthing asks whether to add the two save folders. Say yes, and pick where
   they go on the PC. If you use RetroArch on the PC too, point them at its saves and states
   folders.

When a save is replaced by a newer one from the other device, the old copy goes to a
`.stversions` folder inside the save folder and stays there for 30 days, in case you need it
back. The standalone emulators (Dolphin, PPSSPP and the rest) keep saves in their own folders,
which aren't synced yet.

From a terminal, `steamling-sync status` shows the same information, and
`steamling-sync accept <DEVICE-ID>` accepts a device.

### USB file transfer

**Show Up on a Computer** makes the handheld show up on a computer the way a phone does: plug
it into a PC with a USB cable, and open **Steamling** in the file manager to copy ROMs, BIOS files
or screenshots. Your home folder is there, and so is the microSD card when you've installed
Steamling to internal storage. Windows and Linux need nothing extra; a Mac needs a free app such
as OpenMTP.

It stays on until you turn it off or restart. While it's on, controllers, hubs and other USB
devices plugged into that port won't work.

While a computer is connected, the handheld won't go to sleep on its own, so a long copy isn't
cut off halfway. Unplug the cable (or turn transfer off) and sleep works as usual again.

### SD card

Formats a microSD card so Steam can use it as game storage.

Steam's own button does the same job (**Settings → Storage**, pick the card, **Format SD Card**),
just like on a Steam Deck. This section is another way to get there, and it shows what's on the
card before you erase it.

The section shows the card it found (its name, size and current format); give it a name if you
like and press **Format SD Card**.

![USB file transfer, then the SD Card section showing a mounted 500 GB card](images/governor-sd-card.jpeg)

> **Formatting erases everything on the card.** The confirmation dialog makes you type
> `format` before it will run, so you cannot trigger it by accident.

The card is formatted the same way a Steam Deck formats one, and Steam can use it straight away:
it shows up as a place to install games. Cards formatted here also work in a Steam Deck, and the
other way round.

A slow card makes games load slowly, however fast the handheld is. Look for **A2** (or at
least **A1**) on the card, which means it handles the many small reads games make. Steamling keeps
the caches of games on the card (their shader caches and FEX's translation cache) on the built-in
storage, so the card only has to read the game itself; their saves stay on the card with the game. To check a game against the card, move it to built-in storage in Steam
(**Properties → Installed Files → Move install folder**) and compare.

## System

![The System tab: up to date, Check for Updates, then Rollback with the last snapshot and the packages that update changed](images/governor-updater.jpeg)

System updates, without leaving game mode:

1. **Check for Updates** lists every update that's waiting.
2. **Install Updates** downloads and installs them all. Keep the handheld charged or plugged in;
   a running game may stutter while it installs.
3. Restart when it finishes to apply everything (**Restart Now** appears right there).

That covers all of Steamling ([what an update covers](updating.md#what-an-update-covers)).

The update keeps running even if you close the Quick Access Menu; reopen the tab to check on it. If you prefer, the same update is just `sudo pacman -Syu` in a terminal, or the
**Steamling Updater** shortcut in desktop mode.

### Rolling back an update

Every update takes a snapshot first. If one breaks something, press **Roll Back Last Update**,
confirm, and **Restart Now**: the system comes back as it was before the update, and your games,
saves and settings are untouched. To go back further, or when game mode itself is broken, see
[snapshots and rollback](snapshots.md).

### Display refresh rate

The **Display** section holds the two screen settings. The first is only on screens with adjustable timing, which so far means the RP6. **Calibrate Display**, then
**Calibrate**, measures how many times a second the screen really refreshes, for up to a minute,
and adjusts it to exactly what it should be. Screens leave the factory slightly fast or slow,
which makes emulators' sound slowly drift out of step with the picture.
The result is kept across reboots; **Reset to Factory** puts the panel's own timing back.

### Quick Access Menu width

**Menu Width**, under it: **Standard** is Steam's own width; **Wide** (the default) and **Wider** make the whole quick
access menu 100 or 200 pixels wider, Steam's own pages and other plugins included, so text wraps
less on these small screens.

![The Display section: Calibrate Display on the factory timing, then Menu Width set to Wide](images/governor-display.jpeg)

### About

The bottom of the tab shows your Steamling version and the base snapshot it's on, the kernel,
and whether the bootloader on internal storage is the OpenABL this build ships. Handy when you're filing a bug.

![The About section: Steamling OS 0.1.2 (base 20261121.1), kernel 7.3.7, OpenABL 1.2 up to date, and Restart Game Mode](images/governor-about.jpeg)

Steam's own **Settings → System** page shows the same details too: the OS name, the release
codename, which handheld it is under **OS Variant**, the version, the kernel, and under **OS Build** the
Arch Linux ARM base snapshot it's on.

![Steam's System settings: Steamling OS, codename wormling, OS Variant Retroid Pocket 6 (SM8550), version 0.2.0, OS Build 20261206 and kernel 7.3.8](images/steam-settings-system.jpeg)

**Restart Game Mode** closes Steam and brings game mode back up, for the times Steam or the
screen gets stuck. Anything unsaved in a running game is lost.
