![The steamling cheering beside his Retroid Pocket 6, docked and playing on a TV](images/headers/devices.png)

# Supported devices

Steamling is made for the Retroid Pocket 6, which runs Qualcomm's Snapdragon 8 Gen 2 (SM8550).
It's the device Steamling is built and tested on every day. Game mode and desktop mode both work
on it, but it's still early (see [Known issues](known-issues.md)).

The Retroid Pocket Nova, Retroid's other handheld on the same chip, gets its own settings
automatically the first time it boots. It's a **test build**: nobody has reported back on Steamling on it
yet, so expect things like controls that need remapping or audio that needs a fix. Steamling runs
from the SD card, so Android stays as it is if you'd like to try it (see
[Help test the Nova](#help-test-the-nova) below).

| Handheld | Status |
|---|---|
| Retroid Pocket 6 (and TOP-DPAD) | Reference device: game mode and desktop mode both work |
| Retroid Pocket Nova | Test build |

The downloads for both are in the [README](../README.md#supported-devices) and on the
[latest release](https://github.com/Steamling/steamling/releases/latest).

## Docking

The Retroid Pocket 6 can show its picture on a TV or monitor over USB-C, through a dock or a USB-C
to HDMI adapter. The adapter has to support video (look for "DisplayPort Alt Mode" on the box;
most USB-C to HDMI adapters do). The Nova works the same way.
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
The volume buttons keep working the whole time. To open the Quick Access Menu (and Governor)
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

A gyro lets you aim by tilting the handheld. On the Retroid Pocket 6, the gyro shows up in Steam
as part of the built-in controller, so you can set up gyro aiming in a game's controller settings like on a
Steam Deck. The gyro calibrates itself whenever the handheld sits still for a moment.

To check it, open any game's controller settings in Steam, pick a gyro option such as **Gyro
To Joystick Camera**, and tilt the handheld.

Two settings live in `/etc/steamling/gyro.conf`, a file you create yourself. You type these in a
terminal: switch to desktop mode and open the **Konsole** app (or use
[SSH](governor.md#remote-access) from a PC).

- **Turning the gyro off.** The easy way is the **Gyro** switch in
  [Governor's Controller tab](governor.md#controller). The same thing by hand: run these three lines:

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

## The NPU

The Snapdragon 8 Gen 2 has an NPU, a Hexagon processor built for machine-learning work, beside
its CPU and GPU. Steamling sets it up (the `fastrpc` package and the RP6's DSP firmware), and
the one thing that uses it today is Governor's experimental **FSR 4 Lite on the NPU** upscaler
(see [Governor's NeuralScale tab](governor.md#neuralscale)). It needs Qualcomm's QNN runtime,
which Steamling can't ship, so you fetch it once yourself. Qualcomm's license applies to what you
download: keep it for your own use.

On the handheld, in desktop mode's **Konsole** or over [SSH](governor.md#remote-access), as the
`deck` user (not with `sudo`):

```bash
cd ~/Downloads
curl -LO https://softwarecenter.qualcomm.com/api/download/software/sdks/Qualcomm_AI_Runtime_Community/All/2.52.0.261104/v2.52.0.261104.zip
unzip -q v2.52.0.261104.zip -d qairt
LIB=$(find qairt -type d -path '*lib/aarch64-oe-linux-gcc11.2' | head -1)
SKEL=$(find qairt -path '*lib/hexagon-v73/unsigned/libQnnHtpV73Skel.so' | head -1)
mkdir -p ~/.local/share/neuralscale/qnn/adsp
cp "$LIB"/{libQnnHtp.so,libQnnHtpPrepare.so,libQnnSystem.so,libQnnHtpV73Stub.so} ~/.local/share/neuralscale/qnn/
cp "$SKEL" ~/.local/share/neuralscale/qnn/adsp/
rm -rf qairt v2.52.0.261104.zip
```

The download is close to 3 GB, and only these five files (about 115 MB) stay. That link is
the version Steamling was tried with; Qualcomm's
[AI Engine Direct SDK](https://www.qualcomm.com/developer/software/qualcomm-ai-engine-direct-sdk)
page has the current one. Then close and reopen the Quick Access Menu, and the NPU choice shows
up in the Upscaler list on Governor's NeuralScale tab. It only works with an ARM Proton
(Proton-GE, Proton-CachyOS or Valve's Proton ARM64; not Proton Experimental), and it falls back
to FSR 3 on the GPU when the NPU can't run, so the game keeps going either way.

## Getting an image

Download the `sm8550` image from the
[latest release](https://github.com/Steamling/steamling/releases/latest). Its file name starts
with the chip, like `steamling-sm8550-...-sd.img.xz`. The [install guide](install.md) walks
through putting it on an SD card.

If you'd rather build it yourself, follow the [build guide](building/README.md). The image ends
up in `build/image/sm8550/`.

## Installing on the Nova

The [install guide](install.md) is written around the Retroid Pocket 6, and the Nova installs
the same way: install the bootloader (OpenABL) once from Android, then start Steamling from the
SD card. Pick the Nova in the OpenABL menu where the guide picks the RP6.
[armada's install guide](https://armadaos.dev/getting-started/flashing-to-an-sd-card/) covers it
too.

Back up the bootloader your handheld came with (the guide shows how) before you install
anything. It's your way back.

## Help test the Nova

If you try Steamling on a Nova, please
[open an issue](https://github.com/Steamling/steamling/issues) with:

- whether it started and reached Steam, and how far it got if it didn't
- what works and what doesn't: screen and touch, controls, sound, Wi-Fi, sleep, fan
- the file `steamling-diag.txt`, if it's there. About a minute after every start, Steamling
  writes this report to the SD card, on the small drive with the `KERNEL` file. Put the card in
  your PC and it's there, even if the handheld's screen stayed black. It says which settings
  Steamling picked, and how the controls, sound, Wi-Fi, battery and screen look to the system.
- if you can get to a terminal (Konsole in desktop mode, or SSH), the system log: run
  `journalctl -b > log.txt` and attach the `log.txt` file it makes in your home folder

A short "it started, controls work, no sound" report is already useful. Fixes are even better:
the Nova's settings live in one small file,
`devices/sm8550/packages/steamling-bsp-sm8550/boards/rpnova.conf`, and
[CONTRIBUTING.md](../CONTRIBUTING.md) explains how to test a change on a running device.

When the Nova has been tried and works well, its status here changes from "test build" to
supported.
