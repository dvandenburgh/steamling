![The steamling peeking up over the edge at a panel of sliders and switches](images/headers/governor.png)

# Governor

Governor is Steamling's control panel inside Steam's game mode. It tunes the handheld and looks
after the system, with no terminal needed. It runs on Decky, the plugin system for Steam's game
mode. (It used to be called Steamling Control.)

**To open it:** press **...** for the Quick Access Menu, go to the tab with the Governor icon (a
little steam-engine governor; plain Decky shows a plug there) and pick **Governor**.

![The Decky tab with the Governor icon: Governor at the top, then Decky Store and Decky Settings](images/governor-decky-tab.jpeg)

Switch tabs with **L1**/**R1** or by tapping the icons. The open tab shows its name:

| Tab | Icon | What it controls |
|---|---|---|
| [This Game](#this-game) | Cartridge | One game's settings, or the defaults for every game: tweaks, performance, shader cache, sharing |
| [NeuralScale](#neuralscale) | Small frame scaled up | The upscaler that takes over a game's DLSS, FSR or XeSS, its sharpness, game fixes and launch options |
| [Performance](#performance) | Gauge | The performance overlay, CPU scheduler, fan curve and a live system monitor |
| [Controller](#controller) | Gamepad | Calibration, stick response, buttons and paddles, rumble, gyro and stick lights |
| [Files](#files) | Folder | Non-Steam games, file transfer by network or cable, save sync, SSH and SD card formatting |
| [System](#system) | Gear | Updates and rollback, display calibration, menu width, versions, restarting game mode |

Settings save as you change them. Governor only shows what your handheld has: no fan, no fan
curve.

## This Game

![The This Game tab with Default picked: every game without settings of its own uses these, then Game Tweaks](images/governor-this-game.jpeg)

Pick **Default** in the **Game** list to set every game at once, or pick one game and turn on
**Use Per-Game Settings** to override the defaults for it. The list has every installed Steam game
and non-Steam shortcut (marked `· non-Steam`). A game you start is picked for you, and your pick
stays until you start another.

A game's settings are also in its library page under **Manage → Governor Settings**.

### Game tweaks

![Game Tweaks for the Default: audio buffer, Xalia, the touchscreen, and no environment variables set](images/governor-games.jpeg)

Tweaks apply the next time the game starts, except **Controller Type** and **Touchscreen**, which
apply at once.

| Tweak | Choices | What it does |
|---|---|---|
| **Proton Version** *(per game)* | Installed Proton versions | The compatibility tool the game runs with. Same as **Properties → Compatibility**. Steamling comes with Proton-CachyOS, Proton-GE and Armada Proton, and Steam can download Valve's own. If a game won't start with one, try another. |
| **Lower Graphics** *(per game)* | **Automatic** (default), **Off**, **Low**, **Lowest** | See [below](#lower-graphics) for the games that get lighter settings automatically. |
| **Game Resolution** *(per game)* | **Default**, **1280x720**, **960x540** | The size the game draws at; the screen is [filled either way](#games-smaller-than-the-screen). Same as **Properties → Game Resolution**. **Lower Graphics** moves it to 720p and back for you. Leave it on **Default** with NeuralScale. |
| **FEX Preset** | **Default**, **Fast**, **Compatible** | How FEX translates PC code. **Fast** trades accuracy for frame rate. **Compatible** is more careful: try it when a game crashes, won't start, or has odd physics or sound. **Default** follows Proton, including Valve's per-game FEX settings. |
| **Mesa Version** *(per game)* | Installed Turnip builds | Runs the game on another GPU driver build, when more than one is installed. |
| **Audio Buffer** | **Default**, **60**, **90**, **120 ms** | A bigger buffer stops crackling in busy scenes; 120 ms clears it in most games. Keep it low for rhythm and fighting games. |
| **Controller Type** *(per game)* | **Steam Deck** (default), **Xbox 360**, **Xbox Series**, **DualSense** | The controller the game sees. Only matters with Steam Input off for the game. Pick DualSense for native PlayStation support, or an Xbox pad for a game that can't find the controller. |
| **Touchscreen** | On (default), off | Off turns touch off everywhere while the game runs, so a resting thumb can't tap. Works for every game, emulators included. |
| **Xalia** | Off (default), on | Xalia is Proton's controller-navigation helper. It costs CPU in every game, so turn it on only for a game that needs it. |
| **Environment Variables** | Text | Extra settings passed to the game at launch, like a Steam launch option. They win over the other settings here. For advanced users. |

#### Lower Graphics

**Automatic** uses the **Low** settings in `Engine.ini` for Final Fantasy VII Remake,
Final Fantasy VII Rebirth, Expedition 33 and Black Myth Wukong on Steam. It leaves
resolution, video memory and upscaling alone. Other games keep their own settings.
Choose **Off** for a game to opt out, or **Low** or **Lowest** for the full changes below.

| The game | What it does |
|---|---|
| Made with **Unreal Engine** | Smaller and fewer shadows, simpler lighting and fog, less foliage and smaller textures. The game controls view distance and detail mode. **Lowest** also turns off Lumen, which can leave some places darker or flatter. |
| With an upscaler that [NeuralScale](#neuralscale) runs | Draws a smaller picture than the game's menu offers: at most 58% of the width and height with **Low**, 42% with **Lowest**, whatever quality level the game is set to. |
| Any Windows game | Coarser textures and simpler texture filtering, no ray tracing, and less tessellation. The game sees 4 GB of video memory, so that it leaves some for itself. **Lowest** also turns off anti-aliasing in DirectX 10 and 11 games. Use the game's own menu for the rest. |

- [Heavy PC games](heavy-games.md) says what else to change.
- If Proton needs to create the game's Windows folders, the settings take effect on the next launch.
- Set the game's own menu to Low as well.
- With an upscaler on, keep **Game Resolution** on **Default**. If the upscaler came after **Lower
  Graphics**, it may still be on 720p; Governor says so there.
- **Off** puts everything back the next time the game starts. Your own changes to the game's
  `Engine.ini` are kept, and win.
- Final Fantasy VII Remake and Rebirth don't read `Engine.ini` by themselves, so they miss out on the
  first row. To get it, put `xinput1_3.dll` from the FFVIIHook mod in the game's `End/Binaries/Win64`
  folder. Steamling loads your copy with **Automatic**, **Low** or **Lowest**.
- A few games send their settings to your other computers through Steam's cloud. If one looks low on
  your PC, set this to **Off**, then start and close the game on the handheld once.
- As a Steam launch option it's `STEAMLING_GRAPHICS=low`, `lowest` or `off`, before `%command%`.

#### Games smaller than the screen

An old game, or one with a smaller **Game Resolution**, is made to fill the screen with Snapdragon GSR,
so it's sharp instead of blurry. There's nothing to turn on.

- Steam's quick access menu has more ways to do it, under **Performance → Scaling Filter**: **Pixel**
  suits pixel art, and **Sharp** sharpens more.
- It takes the graphics chip a little work for each frame. To have the display do it for free, and
  softer, run this in a terminal and restart Steam:

```bash
mkdir -p ~/.config/gamescope/scripts
echo 'gamescope.convars.linear_means_sgsr.value = false' > ~/.config/gamescope/scripts/soft-scaling.lua
```

**Performance** *(per game)*: the CPU and fan modes while this game runs. Changes apply at once, also in
the middle of the game. **Don't change** keeps the ones from the [Performance](#performance) tab.

### Suggested settings

If a game has known-good settings on file, picking it shows **Suggested Settings**: what they
change, why, and which handheld they were tested on. **Use Suggested Settings** turns on per-game
settings and fills them in. You can change anything afterwards.

The shipped list starts empty: suggestions should come from people playing the game on these
handhelds. To add your own, create `/etc/steamling/game-suggestions.json`:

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

| Field | Meaning |
|---|---|
| The number | The game's Steam app ID, from its store page address |
| `settings` | The per-game tweak names: `lowerGraphics` (`low`, `lowest`), `fexProfile` (`default`, `fast`, `compatible`), `audioLatency` (`60`, `90`, `120`), `mesaVersion`, `fanMode`, `lavdMode`, `gamepadType`, `disableXalia`, `touchDisabled`, `envVars` |
| `proton` | Optional Proton version |

Found a setup that works well? Share it in an issue so it can join the shipped list
(`packages/shared/steamling-decky/steamling-control/py_modules/steamling_control/game-suggestions.json`).

### Shader cache

Steam keeps the shaders (small graphics programs) a game builds, so it doesn't build them again.
With a game picked, **Clear Shader Cache** shows how much Steam has kept and deletes it. This fixes
some glitches and stutter after a driver or game update. Expect a little stutter while the game
rebuilds them. Not available while the game runs.

### Sharing a game's config

Under **Share Settings**, **Export** saves a game's own settings and Proton pick to
`~/SteamlingGameConfigs/<name>.steamling.json`. **Import** reads such a file, turns **Use Per-Game
Settings** on and replaces what the game had. The fan curve and the Default settings aren't part of it.

If a file sets environment variables, the import shows them first. Some of those can make a game run
commands, so only import them from someone you trust.

## NeuralScale

![The top of the NeuralScale tab: what it does, the Game picker reading Pick a game, and the FSR 4 Lite on the NPU line saying it's ready](images/governor-neuralscale.jpeg)

NeuralScale lets a game draw a smaller picture and makes it big and sharp on the handheld's GPU. It
takes over the upscaler a game already has, and runs our own **Steamling Upscaler**, **FSR 4 Lite**,
**FSR 3** or **Snapdragon GSR 2** in its place. You turn the game's own upscaling on in its graphics settings.

| The game has | Works | Good to know |
|---|---|---|
| **DLSS** | Yes | The game is told it has an NVIDIA RTX card, so that it offers DLSS. |
| **FSR 2, 3 or 4, or XeSS** | Often | Only when the game keeps it in a file of its own, and with Proton 11 or newer. Some games have FSR built into their program, where nothing can reach it. |
| **None of them** | No | It's still [made sharp](#games-smaller-than-the-screen) when it draws smaller than the screen. |

A game that has DLSS and others gets it through DLSS.

It's [NeuralScale](https://github.com/Steamling/neuralscale), Steamling's own upscaler, which started
as michaelisomer-cyber's. The tab shows when the NeuralScale package is installed.

Settings are per game, except **Automatic**. The **Game** list is shared with the This Game tab,
and the game needs **Use Per-Game Settings** on. The same settings are in **Manage → Governor
Settings**.

### Automatic

**Automatic** turns the upscaler on in every game with one it can take over, so there's nothing to set
up here. Those games get the **Steamling Upscaler** unless you pick another. **Off** leaves every game
alone that has no upscaler of its own picked below.

- A game follows Automatic until you pick an **Upscaler** for it (**Off** included). Picking
  **Automatic** in its list hands it back.
- The game's folder is checked for DLSS, FSR and XeSS when it starts. Pick the game under **One Game**
  to see the result. If a busy microSD card makes that take too long, the check finishes while you
  play, and the upscaler comes on the next time you start the game.
- While the game runs, **Right Now** there says whether the upscaler is working.
- Games with anti-cheat are upscaled like any other. If you play one online, set its **Upscaler** to
  **Off**, since the anti-cheat may take an upscaler that isn't the game's own for a cheat.
- **You still turn on DLSS, FSR or XeSS in the game's own graphics settings.** Its quality level sets how
  small the game draws: **Quality** for the best picture, **Performance** for the most speed.
- If a game closes within 45 seconds twice in a row, Automatic takes it that the game doesn't run
  with it, and leaves it alone until the game, its Proton or NeuralScale is updated, or the game is on
  another drive. **One Game** says so. Pick an **Upscaler** for it to try again.

### One game

Pick a **Game** and turn on **Use Per-Game Settings** to set its own upscaler:

| Setting | Choices | Notes |
|---|---|---|
| **Upscaler** | **Automatic**, **Off**, **Steamling Upscaler**, **FSR 4 Lite**, **FSR 3**, **Snapdragon GSR 2** or **FSR 4 Lite (NPU)** | The **Steamling Upscaler** costs least and suits most games. **FSR 4 Lite** can look a little better, for games with time to spare: it takes almost five times as long. |
| **Sharpness** | **Off** to **100%** | How much the upscaled picture is sharpened. |
| **NPU Power** *(NPU only)* | **Balanced**, **Turbo**, **Maximum** | Higher keeps the NPU clocked up for steadier frame times, at the cost of battery and heat. Read at game start. |

**For the best result:**

- Keep the game's resolution at the screen's (1920x1080 on the RP6, the size FSR 4 Lite works at)
  and leave Steam's **Game Resolution** at its default. The quality level of DLSS, FSR or XeSS sets
  the size the game draws at.
- Turning the upscaler on takes effect at the next launch.
- After that, switching upscaler, sharpness or **Off** takes effect while the game runs. **Right
  Now** shows which upscaler is working, and at what resolution.
- If a game misbehaves while it thinks it has an RTX card, set **Upscaler** to **Off** and restart
  it.

**FSR 4 Lite (NPU)** appears once Qualcomm's QNN runtime is installed (see
[Qualcomm's NPU runtime](npu.md)). The tab says whether it's ready. When the NPU can't be used, the
GPU does all the work, and **Right Now** says why. The picture
comes one frame later than with the GPU alone.

**What each one costs,** measured on the RP6 with the GPU at full speed. A game running at 60 fps has
16.7 ms for everything:

| Upscaler | GPU time for a 1080p frame |
|---|---|
| **Steamling Upscaler** | 1.6 ms |
| **Snapdragon GSR 2** | 1.7 to 1.9 ms |
| **FSR 3** | 1.9 to 2.0 ms |
| **FSR 4 Lite (NPU)** | 4.3 ms, and 4 to 7 ms on the NPU at the same time |
| **FSR 4 Lite** | 7.6 ms |

### If something looks wrong

![The game fixes under FSR 4 Lite: Color Fix off, Force Auto Exposure off, Low-Res Motion Data off](images/governor-neuralscale-fixes.jpeg)

Only for a game that looks wrong upscaled. They appear once an upscaler is on, and apply at the next
launch.

| Fix | Use it when |
|---|---|
| **Color Fix** | Colors look washed out, too dark or too bright. **Standard (sRGB)** suits most games; **HDR (PQ)** is for a game running in HDR. |
| **Force Auto Exposure** | The picture flickers, or jumps between too bright and too dark. |
| **Low-Res Motion Data** | Moving things smear or leave trails. |
| **Reported Video Memory** | A game won't start, or keeps textures low, because it thinks the card is too small. Pick **4**, **6** or **8 GB**, below what your handheld has. |
| **Unlock DLSS** | Shown only for Red Dead Redemption 2. Patches it in memory so its menu offers DLSS. Versions with Arxan anti-tamper aren't supported. |

**Detailed Log** saves NeuralScale's messages and Proton's log for the game to
`~/.cache/steamling-neuralscale/logs/steam-<appid>.log`, from the next launch. It also lists the
DLLs the game loads, which shows whether it picked up the DLSS bridge. Turn it on when reporting
a problem, attach the file, then turn it off.

### Launch options

To keep a game's upscaler settings in Steam's launch options instead, press **Build Launch
Options**, pick the settings, then:

![The Launch Options section at the bottom of the NeuralScale tab, with no game picked yet, and its button](images/governor-neuralscale-launch-section.jpeg)

| Button | Does |
|---|---|
| **Copy** | Copies the line. Paste it into the game's **Properties → Launch Options**. |
| **Add to Game** | Writes it into the game's launch options, keeping what's there. Needs a game picked. |
| **Remove from Game** | Takes NeuralScale's options back out. |

Launch options win over the tab's settings, and the tab says when a game has some.

![The Launch Options menu with FSR 4 Lite picked, the line it builds, and the Copy and Close buttons](images/governor-neuralscale-launch-options.jpeg)

A copied line looks like this:

```text
NEURALSCALE=fsr4_1_lite_gpu NEURALSCALE_SHARPNESS=50 steamling-game-launch %command%
```

| Launch option | Setting |
|---|---|
| `NEURALSCALE=fsr4_1_lite_gpu`, `fsr3`, `sgsr2`, `steamling`, `fsr4_1_lite_npu` or `off` | Upscaler |
| `NEURALSCALE_SHARPNESS=0` to `100` | Sharpness |
| `NEURALSCALE_POWER=turbo` or `burst` | NPU Power (Turbo or Maximum) |
| `NEURALSCALE_COLOR=srgb` or `pq` | Color Fix |
| `NEURALSCALE_AUTO_EXPOSURE=1` | Force Auto Exposure |
| `NEURALSCALE_NO_DISPLAY_MV=1` | Low-Res Motion Data |
| `NEURALSCALE_VRAM_MB=6144` (in MB) | Reported Video Memory |
| `NEURALSCALE_RENDER=42` (in percent) | The most of the picture's width and height the game may draw. Lower Graphics sets it. |
| `NEURALSCALE_TEXTURES=low` or `lowest` | Coarser textures. Lower Graphics sets it. |
| `NEURALSCALE_RDR2=1` | Unlock DLSS in Red Dead Redemption 2 |
| `NEURALSCALE_LOG=2` | Detailed Log |

`steamling-game-launch %command%` is what Governor puts in every game's launch options anyway; it
reads the rest.

## Performance

### On a charger

Steam's power profiles (Performance, Balanced, Powersave) save battery by holding the chip back.
On a fast charger (USB Power Delivery) or a powered dock there's no battery to save, so the
handheld runs at full Performance speed. Unplug it and your profile applies again. Steam keeps
showing the profile you picked.

A basic USB charger (an old phone brick, a PC's USB port) doesn't count: it can't keep up with a
game, so your profile still applies.

To turn this off, or to step up only to Balanced, add this to
`/etc/steamling/power-profiles.conf` (create it if needed):

```ini
[general]
charger_profile =
```

Leave the value empty to turn it off, or write `Balanced`. Then run
`sudo systemctl restart steamling-perfd`.

### Battery charge limit

Steam's own **Battery Charge Limit** (**Settings > Power**) works here. The battery firmware can't
stop at a level by itself, so Steamling does it: once the battery reaches the limit, it stops
charging and the charger runs the handheld, and once the battery has dropped 5% below the limit, it
charges again. Battery status then reads **Not charging**, which is the battery resting, not a
fault. Turn the limit off and the battery charges to 100% again.

While the handheld sleeps, Steamling may not get to stop the charging, so a battery that goes to
sleep below the limit can be above it in the morning.

### Performance overlay

![The Performance tab: the overlay on its compact bar, then the CPU scheduler on Autopilot and the fan curve on Moderate](images/governor-overlay.jpeg)

| Level | Shows |
|---|---|
| **FPS only** | Frame rate |
| **Compact** | FPS, CPU, GPU, RAM and battery in one line along the top |
| **Detailed** | Adds clock speeds, temperatures and power draw |
| **Everything** | All of it |

With [Qualcomm's NPU runtime](npu.md) installed, every level but **FPS only** also shows how busy the
NPU is. It stays at 0% unless a game runs **FSR 4 Lite (NPU)**, the only thing that uses it.
**Detailed** and **Everything** add how long the NPU takes for each frame.

It's the same overlay as Steam's own **Performance Overlay** setting, so changing one changes the
other. The level you pick here stays from game to game; Steam's resets with every game.

### CPU scheduler and fan curve

| Setting | Choices |
|---|---|
| **CPU Scheduler** | **Autopilot** (default; adapts to what's running), **Performance** (keeps the CPU working hard, at the cost of battery and heat) |
| **Fan Curve** | **Quiet**, **Moderate**, **Performance** |

Both apply at once, everywhere. A game with its own Performance settings on [This Game](#this-game)
uses those while it runs.

**Performance** also speeds the fan up when the GPU gets close to the temperature where it would slow
down. If a heavy game gets slower after a while, pick it for that game.

### System monitor

**Show Live Readings** shows, every 2 seconds while the menu is open: CPU load and each core
cluster's clock, the GPU clock, CPU, GPU and battery temperatures, battery level and power flow,
memory use and the fan. It costs nothing when off. For numbers over the game, use the overlay.

Under **Battery**, health is what the battery holds against new, followed by its charge cycles and
temperature. 80–90% after a year or two is normal. A new handheld can read high or jump around for
its first few full charges.

## Controller

![The Controller tab: Calibrate Controller, then Stick Response with both sticks on their calibrated dead zone and full tilt at the edge](images/governor-controller.jpeg)

| Setting | Handhelds | What it does |
|---|---|---|
| **Calibration** | RP6, Nova | Walks each stick and trigger to its edge and back |
| **Stick Response** | All | Dead zone and full tilt per stick |
| **Menus Follow the Letters** | Nintendo-lettered, like the RP6 | Makes Steam's menus follow the printed letters |
| **Back Paddles** | RP6 (the Nova has none) | What each paddle presses |
| **Rumble** | All | Vibration on or off, and its strength |
| **Gyro** | RP6 | Gyro on or off |
| **Stick Lights** | RP6, Nova | Colors, brightness and battery warnings |

**Calibration.** Press **Calibrate Controller**, then **Start**. When it's done, check it live: each
stick's dot should reach the rim at a full push and come back to the middle, and the triggers should
go from 0 to 100%. **Save** keeps it across reboots, **Discard**
drops it, **Reset to Defaults** returns to the driver's values. The controller is paused for Steam
meanwhile, so **Cancel** works by touch.

**Stick Response.** Per stick:

- **Dead Zone**: how far the stick moves before it registers, from half (50%) to three times (300%)
  the calibrated size. Raise it if a stick drifts.
- **Full Tilt**: how far you push to reach 100%, from the edge (100%) in to 80%. Bring it in if you can't
  reach the edge.

Both sit on top of calibration (recalibrating keeps them) and apply everywhere, desktop mode
included. For a response curve, use the game's controller settings in Steam.

**Menus Follow the Letters.** Steam's menus go by position, so on a Nintendo-lettered pad the printed
B confirms and A goes back. This swaps them in Steam's menus only. When a
game starts, the buttons go back to where Steam and the game expect them: Steam games get A at the
bottom, and emulators keep A on the right. The in-game overlay keeps the game's layout.

![Menus Follow the Letters switched on, between the stick settings and Rumble](images/governor-face-buttons.jpeg)

**Back Paddles.** Make a paddle press A, B, X, Y, a bumper, a stick click, Select or Start,
everywhere: game mode, desktop mode and emulators started outside Steam.

- **Confirm** and **Back** press Steam's A and B (bottom and right) everywhere, so they never swap
  sides when a game starts. By default the right paddle is Confirm and the left is Back.
- **L4 (Steam)** and **R4 (Steam)** leave them as the Steam Deck's back buttons, to map per game in
  Steam Input.
  Usually the better choice for Steam games.

**Rumble.** Switches vibration on or off for every game; **Rumble Strength** sets 25, 50, 75 or
100%. Kept across reboots.

**Gyro.** Switches the gyro on or off. Aiming is set up per game in Steam's controller settings;
see [Supported devices](devices.md#gyro). Switching restarts the controller, so it drops out for
a moment.

**Stick Lights.** Turn on **Lights**, then set **Color**, **Saturation** and **Brightness** per stick.
Each slider's track shows what it runs through. **Link Left & Right** gives both sticks one set of sliders. **Show Battery
Level** keeps your colors until the battery needs attention:

| Battery | Rings |
|---|---|
| Above 40% | Your colors |
| 40% | Yellow |
| 30% | Orange |
| 20% | Red |
| 10% and below | Blinking red |
| Charging | Amber until nearly full, then your colors |

Each ring keeps its own brightness either way.

![Rumble on at 50% strength, then Stick Lights, still switched off](images/governor-rumble.jpeg)

![Link Left & Right off: the left stick's saturation and brightness, then the right stick's own sliders](images/governor-stick-lights.jpeg)

![Stick Lights on with Link Left & Right on: one set of sliders for the two](images/governor-stick-lights-linked.jpeg)

## Files

### Adding non-Steam games

![The Files tab: Add Non-Steam Game, then File Sharing with Samba not installed yet (a 7.4 MB download) and its Install Samba button](images/governor-add-game.jpeg)

Steam's own **Add a Non-Steam Game** dialog doesn't work on Steamling. Use this instead:

1. Press **Add Non-Steam Game**. A file picker opens in your home folder.
2. Select the file that starts the game: a Windows `.exe`, or a Linux program or script.
3. Name it, and choose **Launch with Proton** (on by default for `.exe` files; Windows programs
   need it, Linux ones don't).
4. Press **Add to Library**. It appears in your library and in the [This Game](#this-game) list.

### File sharing

**Share My Home Folder** shares your home folder on your home network, so you can drag ROMs, BIOS
files and firmware onto it from another computer. The first time, press **Install File Sharing**: a
small download (Samba), plus any system updates that are waiting. The same switch is in **Steamling
Tools** in desktop mode.

> [!WARNING]
> There is no password. Anyone on your network can read and change your home folder. Turn it off
> when you're done. See [copying files over the network](emulation-setup.md#copying-files-over-the-network)
> for how to connect.

### Remote access

**Allow SSH Logins** lets you run commands on the handheld from another computer. When on, it
shows the exact `ssh deck@...` line to type. The same switch is in **Steamling Tools**.

> [!IMPORTANT]
> Every Steamling starts with the same password. Change it first: in desktop mode, open
> **Konsole** and run `passwd`.

![The Files tab: Samba not installed yet, then Remote Access with SSH on and the line to type](images/governor-remote-access.jpeg)

### Save sync

**Sync Emulator Saves** keeps RetroArch's saves and save states (`~/Emulation/Saves` and
`~/Emulation/States`) the same on the handheld and your PC, with
[Syncthing](https://syncthing.net). It works on your home network, and over the internet when the
two are apart. Nothing leaves the handheld until you pair a device.

![Save Sync with Syncthing off, then USB File Transfer](images/governor-save-sync.jpeg)

To pair with your PC:

1. Install Syncthing on the PC and open its web page (`http://127.0.0.1:8384`).
2. On the handheld, turn on **Sync Emulator Saves**. Its device ID appears below.
3. On the PC, choose **Add Remote Device** and enter the handheld's device ID.
4. Within a minute, an **Accept** button with the PC's name appears on the handheld. Press it.
5. On the PC, accept the two save folders and pick where they go. If you use RetroArch on the PC,
   point them at its saves and states folders.

A save replaced by a newer one from the other device is kept in a `.stversions` folder for 30
days. Standalone emulators (Dolphin, PPSSPP and the rest) keep saves in their own folders, which
aren't synced yet.

From a terminal: `steamling-sync status`, and `steamling-sync accept <DEVICE-ID>`.

### USB file transfer

**USB File Transfer** makes the handheld appear on a computer like a phone does. Connect a USB
cable and open **Steamling** in the file manager. Your home folder is there, and the microSD card
too when Steamling runs from internal storage. Windows and Linux need nothing extra; a Mac needs a
free app such as OpenMTP.

- It stays on until you turn it off or restart.
- While on, other USB devices on that port (controllers, hubs) don't work.
- While a computer is connected, the handheld doesn't sleep on its own, so long copies finish.

### SD card

Formats a microSD card for Steam game storage, the same way a Steam Deck does. Cards formatted
here work in a Steam Deck and the other way round. Steam's own **Settings → Storage → Format SD
Card** does the same; this section also shows what's on the card first.

![USB file transfer, then the SD Card section showing a mounted 500 GB card](images/governor-sd-card.jpeg)

1. Check the card it found: its name, how much is free, and whether Steam can use it.
2. Close any game that's running, or Governor asks you to.
3. Press **Format SD Card**, change the name if you like, and type `format` to confirm.

> [!CAUTION]
> Formatting erases everything on the card, and its games' Windows folders on the handheld. Saves that
> aren't in Steam Cloud are lost.

**Windows Folders on the Handheld** is on by default. You still install games on the card as usual.
Only the small Windows folder each one gets from Proton (about half a GB) is kept on built-in
storage, so games start faster and their saves don't slow down the card.

- Folders move by themselves while no game is running. Until then a game runs from the card.
- When you close a game, its saves are copied to the card, so the card works in another Steamling
  handheld or a Steam Deck. What you save there comes back with the card.
- If the same save changed in both places, the newer one counts. The other is kept in
  `~/.local/share/steamling/cards/`, in the card's `conflicts` folder.
- At least 5 GB of built-in storage always stays free.
- Turn it off and everything moves back to the card.

> [!TIP]
> Card speed matters. Buy a known brand with **A2** (or at least **A1**) and **V30** on it. Steamling
> also keeps each game's shader cache and FEX cache on built-in storage, so the card mostly just
> reads the game. To compare, move a game to built-in storage in Steam (**Properties → Installed
> Files → Move install folder**).

## System

![The System tab: up to date, Check for Updates, then Rollback with the last snapshot and the packages that update changed](images/governor-updater.jpeg)

### Updates

1. **Check for Updates** lists what's waiting.
2. **Install Updates** downloads and installs it all. Keep the handheld charged; a running game
   may stutter meanwhile.
3. Press **Restart Now** when it finishes. It's also there after a kernel update from a terminal.

This covers all of Steamling ([what an update covers](updating.md#what-an-update-covers)). It
keeps running if you close the menu; reopen the tab to check on it. The same update is
`sudo pacman -Syu` in a terminal, or the **Steamling Updater** app in desktop mode.

### Rolling back an update

Every update takes a snapshot first. If one breaks something, press **Roll Back Last Update**,
confirm, and **Restart Now**. The system returns to how it was, and with it anything you changed in
Governor since. Games, saves and Steam's settings are untouched. To go back further, or if game mode
won't start, see [Snapshots and rollback](snapshots.md).

### Display refresh rate

Screens leave the factory slightly fast or slow, which makes emulator sound drift out of step
with the picture. **Calibrate Display**, then **Calibrate**, measures the real refresh rate for up
to a minute and corrects it. The result is kept across reboots; **Reset to Factory** restores the
panel's own timing. Only on screens with adjustable timing (so far, the RP6).

### Quick Access Menu width

**Menu Width** widens the whole Quick Access Menu, Steam's pages and other plugins included, so
text wraps less:

| Choice | Width |
|---|---|
| **Standard** | Steam's own |
| **Wide** (default) | 100 pixels wider |
| **Wider** | 200 pixels wider |

![Calibrate Display on the factory timing, then Menu Width set to Wide](images/governor-display.jpeg)

### About

Shows your Steamling version and base snapshot, the kernel, and whether the bootloader on internal
storage is the OpenABL this build ships. Useful for bug reports.

![The About section: Steamling OS 0.1.2 (base 20261121.1), kernel 7.3.7, OpenABL 1.2 up to date, and Restart Game Mode](images/governor-about.jpeg)

Steam's **Settings → System** page shows the same: OS name, release codename, the handheld under
**OS Variant**, the version, the kernel, and the Arch Linux ARM base snapshot under **OS Build**.

![Steam's System settings: Steamling OS, codename wormling, OS Variant Retroid Pocket 6 (SM8550), version 0.2.0, OS Build 20261206 and kernel 7.3.8](images/steam-settings-system.jpeg)

**Restart Game Mode** closes Steam and starts game mode again, for when Steam or the screen gets
stuck. Unsaved progress in a running game is lost.
