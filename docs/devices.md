![The steamling pointing excitedly at a shelf of different handhelds](images/headers/devices.png)

# Supported devices

Steamling runs on handhelds with a Qualcomm Snapdragon chip. Handhelds with the same chip share
one image, which picks the right settings for yours when it starts. The lists below are grouped
by chip, so find your handheld to know which image to download.

**Please read this before you install anything.** Only the Retroid Pocket 6 is a reference
device: it's the one Steamling is made and tested on every day. Game mode and desktop mode both
work on it, but it's still early (see [Known issues](known-issues.md)). Every other handheld
below is on a **test build**. That means:

- There's a **ready-made image** for it: every chip has one on the
  [latest release](https://github.com/Steamling/steamling/releases/latest).
- It **should start**: the support for these handhelds comes from
  [armada](https://github.com/armada-os/armada), another project they already run on, and
  Steamling uses the same bootloader.
- **Nobody has reported back on it yet.** Expect things like a wrong screen rotation, controls
  that need remapping, or audio that needs a fix. It might work perfectly, it might not.

If you own one of these and you're happy to try an SD card, you can help a lot just by trying it
and telling me what happened. Steamling runs from the card, so Android stays as it is. See [Help test a device](#help-test-a-device) below.

## The list

### Snapdragon 8 Gen 2 (SM8550): the `sm8550` image

| Handheld | Status |
|---|---|
| Retroid Pocket 6 (and TOP-DPAD) | Reference device: game mode and desktop mode both work |
| Retroid Pocket Nova | Test build |
| AYN Odin 2 | Test build |
| AYN Odin 2 Mini | Test build |
| AYN Odin 2 Portal | Test build |
| AYN Thor | Test build (top screen only for now) |
| AYANEO Pocket ACE | Test build |
| AYANEO Pocket DMG | Test build |
| AYANEO Pocket DS | Test build (top screen only for now) |
| AYANEO Pocket EVO | Test build |
| AYANEO Pocket S (1K and 2K) | Test build |

### Snapdragon 865 (SM8250): the `sm8250` image

| Handheld | Status |
|---|---|
| Retroid Pocket 5 (both panel types) | Test build |
| Retroid Pocket Flip 2 (both panel types) | Test build |
| Retroid Pocket Mini | Test build |
| Retroid Pocket Mini V2 | Test build |
| AYN Thor Lite | Test build (top screen only for now) |
| MANGMI Air Y Pro | Test build |
| MANGMI Pocket Max | Test build |
| AYANEO Pocket MICRO 2 | Test build |

### Snapdragon 8 Gen 3 (SM8650): the `sm8650` image

| Handheld | Status |
|---|---|
| AYANEO Pocket S2 | Test build |
| KONKR Pocket FIT | Test build |

### Snapdragon 8 Elite (SM8750): the `sm8750` image

| Handheld | Status |
|---|---|
| AYN Odin 3 | Test build |
| AYN Odin 3 Portal | Test build |
| KONKR Pocket FIT Elite | Test build |

## Docking

The Retroid Pocket 6 can show its picture on a TV or monitor over USB-C, through a dock or a USB-C
to HDMI adapter. The adapter has to support video (look for "DisplayPort Alt Mode" on the box;
most USB-C to HDMI adapters do). Other handhelds whose USB-C port carries video work the same way.
Plug it in while game mode is running and
Steam moves to the big screen, with sound following it. Unplug it and Steam comes back to the
handheld's own screen. A headset plugged into the handheld still gets the sound while docked.

Steam remembers the resolution and refresh rate you pick for each TV in its display settings.
Its **Display** page names the TV you're on, with that screen's scaling settings under it.
HDR works on the handheld's own screen only: a TV gets a normal (non-HDR) picture, even when it
supports HDR and Steam shows its HDR switch. Steamling can't tell a TV to turn its HDR mode on
over USB-C yet.

![Steam's Display settings while docked: the TV's own scaling section, Automatically Set Resolution on and Maximum Game Resolution at Native (1920x1080)](images/steam-settings-display-docked.jpeg)

If the dock also charges the handheld, it runs at full speed while it's connected, since battery
life doesn't matter then (see [Governor](governor.md#on-a-charger)).

### Playing with a controller while docked

Plug in or pair a controller while the handheld is driving a TV, and it becomes player 1. The
built-in controller steps aside for as long as you're docked with that controller connected, so
games and emulators answer to the controller in your hands rather than the one sitting by the
TV. Unplug the TV, or turn the controller off, and the built-in controls come straight back.
The volume buttons keep working the whole time. To open the Quick Access menu (and Governor)
from the controller, hold its Home button and press A; Home on its own opens the Steam menu.

If you'd rather keep the built-in controller as a second player while docked, switch to desktop
mode, open the **Konsole** app and run `sudo touch /etc/steamling/keep-builtin-pad-docked` (it
creates an empty file that turns this on). Steam's **Reorder Controllers**, in the controller
settings while a game runs, then picks who is player 1.

Controllers that work as soon as they're connected include Xbox, PlayStation, Switch Pro and
8BitDo pads. The 8BitDo Ultimate 2C Wireless, for example, works all three ways:

- **Wireless adapter (2.4G):** plug the adapter into the dock or the handheld and turn the controller on.
- **Cable:** connect it with a USB-C cable.
- **Bluetooth:** pair it from Steam's Bluetooth settings like any other controller.

![Steam's Controller settings while docked: the 8BitDo Ultimate 2C Wireless Controller connected over USB, as the only controller](images/steam-settings-controller-8bitdo.jpeg)

## Gyro

A gyro lets you aim by tilting the handheld. On the Retroid Pocket 6, the AYN Odin 3 and Odin 3
Portal, the AYANEO Pocket S2 and the KONKR Pocket FIT, the gyro shows up in Steam as part of the
built-in controller, so you can set up gyro aiming in a game's controller settings like on a
Steam Deck. The gyro calibrates itself whenever the handheld sits still for a moment.

To check it, open any game's controller settings in Steam, pick a gyro option such as **Gyro
To Joystick Camera**, and tilt the handheld.

Two settings live in `/etc/steamling/gyro.conf`, a file you create yourself. You type these in a
terminal: switch to desktop mode and open the **Konsole** app (or use
[SSH](governor.md#remote-access) from a PC).

- **Turning the gyro off.** Run these three lines:

  ```bash
  sudo mkdir -p /etc/steamling
  echo 'STEAMLING_GYRO=0' | sudo tee /etc/steamling/gyro.conf
  sudo systemctl restart inputplumber
  ```

  To turn it back on, delete the file (`sudo rm /etc/steamling/gyro.conf`) and restart
  InputPlumber the same way.
- **Axes the wrong way round.** If tilting the handheld moves the camera the wrong way, or turns
  it when you tilt the other axis, your unit may have its sensor mounted differently.
  `STEAMLING_GYRO_CORRECTION` in the same file rotates the axes before Steam sees them, written as
  three rows of three numbers, for example
  `STEAMLING_GYRO_CORRECTION="0, 1, 0; -1, 0, 0; 0, 0, 1"`. Working out the right rows is fiddly,
  so please [open an issue](https://github.com/Steamling/steamling/issues) with what you see
  instead: if every unit of your model does it, the fix belongs in Steamling.

## Getting an image for your handheld

Every chip has a ready-made image: download the one for your chip from the
[latest release](https://github.com/Steamling/steamling/releases/latest). Its file name starts with the chip, like
`steamling-sm8250-...-sd.img.xz` for the Snapdragon 865 handhelds.

If you'd rather build it yourself, follow the [build guide](building/README.md), but add your
chip from the list above to the build command. For example, for a Retroid Pocket 5:

```bash
./build.sh --sm8250
```

The image ends up in `build/image/sm8250/` (the folder is named after the chip).

## Installing on something other than the RP6

The [install guide](install.md) is written around the Retroid Pocket 6. It works the same way on
the others: install the bootloader (OpenABL) once from Android, then start Steamling from the SD
card. What differs between brands is where Android keeps its "run script as root" tool, and the
handheld model you pick in the OpenABL menu. [armada's install guide](https://armadaos.dev/getting-started/flashing-to-an-sd-card/)
covers the model-specific bits for every handheld above, and the same steps apply here.

Back up the bootloader your handheld came with (the guide shows how) before you install
anything. It's your way back.

To open the OpenABL menu, hold **Volume −** while powering on, as on the RP6. The AYANEO Pocket
DMG is the exception: hold the **...** button above the volume wheel instead.

## Help test a device

If you try Steamling on one of the test builds, please
[open an issue](https://github.com/Steamling/steamling/issues) with:

- which handheld, and which panel version if it has more than one
- whether it started and reached Steam, and how far it got if it didn't
- what works and what doesn't: screen and touch, controls, sound, Wi-Fi, sleep, fan
- the file `steamling-diag.txt`, if it's there. About a minute after every start, Steamling
  writes this report to the SD card, on the small drive with the `KERNEL` file. Put the card in
  your PC and it's there, even if the handheld's screen stayed black. It says which settings
  Steamling picked for your handheld, and how the controls, sound, Wi-Fi, battery and screen look
  to the system.
- if you can get to a terminal (Konsole in desktop mode, or SSH), the system log: run
  `journalctl -b > log.txt` and attach the `log.txt` file it makes in your home folder

A short "it started, controls work, no sound" report is already useful. Fixes are even better:
most per-handheld settings live in one small file, `devices/<chip>/packages/steamling-bsp-<chip>/boards/<board>.conf`,
and [CONTRIBUTING.md](../CONTRIBUTING.md) explains how to test a change on a running device.

When a handheld has been tried and works well, its status here changes from "test build" to
supported.
