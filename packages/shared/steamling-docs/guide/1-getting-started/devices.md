# Supported devices

Steamling is made for Retroid's Snapdragon 8 Gen 2 (SM8550) handhelds. One image covers both, and
each picks up its own settings on the first start.

| Handheld | Chip | Support | Notes |
|---|---|---|---|
| **Retroid Pocket 6** (and TOP-DPAD) | Snapdragon 8 Gen 2 (SM8550) | **Supported** | Reference device. Built and tested on daily. |
| **Retroid Pocket Nova** | Snapdragon 8 Gen 2 (SM8550) | **Testing** | Should start, but nobody has reported on it yet. |

**Supported** means tested every day. **Testing** means an image is ready, but expect things like
controls that need remapping or sound that needs a fix. Steamling runs from the SD card, so
Android stays as it is if you try it.

Downloads are in the [README](https://github.com/Steamling/steamling/blob/main/README.md#download). See also [Known issues](../4-when-something-is-wrong/known-issues.md).

## Hardware status

| Feature | Retroid Pocket 6 | Retroid Pocket Nova |
|---|---|---|
| Game mode and desktop mode | Works | Untested |
| Wi-Fi and Bluetooth | Works | Untested |
| Built-in controls | Works | Untested |
| Gyro | Works ([details](#gyro)) | Not working yet |
| Sound | Works | Untested |
| Screen | Works, with HDR | Settings are first guesses |
| TV out over USB-C | Works; new, few docks tried | Untested |
| HDR on a TV | Not supported | Not supported |
| Video decoding in hardware | Works | Untested |
| Video encoding in hardware | Not yet; recording uses the CPU | Not yet |
| NPU | Works, with [Qualcomm's runtime](../2-playing/npu.md) | Untested |
| Battery charge limit | Not supported by the battery firmware | Untested |
| USB file transfer | USB 2 speed | Untested |

## Docking

The handheld can drive a TV or monitor over USB-C, through a dock or a USB-C to HDMI adapter. The
adapter must carry video ("DisplayPort Alt Mode"; most USB-C to HDMI adapters do).

- **Plug in** while game mode runs, and Steam and the sound move to the TV.
- **Unplug**, and Steam returns to the handheld's screen.
- **A headset** plugged into the handheld keeps the sound while docked.
- **A charging dock** runs the handheld at full speed while connected (see
  [Governor](../2-playing/governor.md#on-a-charger)).

Steam remembers the resolution and refresh rate for each TV. Its **Display** page names the TV
you're on, with that screen's scaling settings.

> **Note:**
> HDR works on the handheld's own screen only. A TV gets a normal picture, even if Steam shows its
> HDR switch. Steamling can't turn on a TV's HDR mode over USB-C yet.

### Controllers while docked

Connect a controller while docked and it becomes player 1. The built-in controls step aside until
you undock or turn the controller off. The volume buttons keep working.

| On the controller | Opens |
|---|---|
| **Home** | The Steam menu |
| Hold **Home**, press **A** | The Quick Access Menu (and Governor) |

To keep the built-in controls as a second player instead, run this in **Konsole** (desktop mode):

```sh
sudo touch /etc/steamling/keep-builtin-pad-docked
```

Then use Steam's **Reorder Controllers** (controller settings, while a game runs) to pick
player 1.

Xbox, PlayStation, Switch Pro and 8BitDo controllers work as soon as they connect. The 8BitDo
Ultimate 2C Wireless, for example, works all three ways:

| Connection | How |
|---|---|
| **2.4 GHz adapter** | Plug the adapter into the dock or handheld and turn the controller on. |
| **USB cable** | Connect it with a USB-C cable. |
| **Bluetooth** | Pair it in Steam's Bluetooth settings. |

> **Tip:**
> Laggy over the 2.4 GHz adapter? Move the adapter away from the dock with a short USB extension
> cable. A dock's USB 3 ports and HDMI cable put out radio noise on the same band. To check the
> link, run `sudo steamling-bench input 10 8BitDo` while moving the sticks; a good link reports
> hundreds of times a second.

The drivers for these are included too, though nobody has tried them on the handheld yet:

- The **Switch 2 Pro Controller** by USB cable, **Wii Remotes**, and **Stadia**, **Shield** and
  **Logitech** controllers
- **Steering wheels** from Logitech and Thrustmaster, with force feedback
- **Webcams**, **USB network adapters**, and external **SSDs** at full speed

## Gyro

Tilt the handheld to aim. On the Retroid Pocket 6 the gyro is part of the built-in controller in
Steam, so you set up gyro aiming in a game's controller settings, as on a Steam Deck. It
recalibrates itself whenever the handheld sits still for a moment.

**To test it:** open a game's controller settings, pick a gyro option such as **Gyro To Joystick
Camera**, and tilt the handheld.

**To turn it off:** use the **Gyro** switch in [Governor's Controller tab](../2-playing/governor.md#controller).

**If the axes are wrong** (the camera turns the wrong way, or on the wrong axis), your unit may have
its sensor mounted differently. Please [open an issue](https://github.com/Steamling/steamling/issues)
with what you see: if every unit of your model does it, the fix belongs in Steamling.

**Setting it by hand in /etc/steamling/gyro.conf**

Run these in **Konsole** (desktop mode) or over [SSH](../2-playing/governor.md#remote-access).

Turn the gyro off:

```sh
sudo mkdir -p /etc/steamling
echo 'STEAMLING_GYRO=0' | sudo tee /etc/steamling/gyro.conf
sudo systemctl restart inputplumber
```

To turn it back on, delete the file (`sudo rm /etc/steamling/gyro.conf`) and restart InputPlumber
the same way.

Correct the axes with `STEAMLING_GYRO_CORRECTION` in the same file: three rows of three numbers
that rotate the axes before Steam sees them, for example
`STEAMLING_GYRO_CORRECTION="0, 1, 0; -1, 0, 0; 0, 0, 1"`.

## NPU

The Snapdragon 8 Gen 2 has an NPU, a Hexagon processor for machine-learning work. Steamling sets
it up, and Governor's experimental **FSR 4 Lite on the NPU** upscaler uses it (see
[NeuralScale](../2-playing/governor.md#neuralscale)). It needs Qualcomm's QNN runtime, which Steamling can't
ship. [Qualcomm's NPU runtime](../2-playing/npu.md) shows how to fetch it once.

## Installing on the Nova

The Nova installs like the RP6: follow the [install guide](install.md) and pick the Nova in the
OpenABL menu where the guide picks the RP6. [armada's install
guide](https://armadaos.dev/getting-started/flashing-to-an-sd-card/) covers it too.

> **Important:**
> Back up the stock bootloader before you install anything (the install guide shows how). It's
> your way back.

## Help test the Nova

Tried Steamling on a Nova? Please [open an issue](https://github.com/Steamling/steamling/issues)
with:

- **How far it got:** did it start and reach Steam?
- **What works and what doesn't:** screen and touch, controls, sound, Wi-Fi, sleep, fan.
- **`steamling-diag.txt`**, if it's there. About a minute after every start, Steamling writes this
  report to the small drive on the SD card (the one with the `KERNEL` file). Put the card in your
  PC to get it, even if the screen stayed black.
- **The system log**, if you can reach a terminal (Konsole or SSH): run `journalctl -b > log.txt`
  and attach `log.txt` from your home folder.

A short "it starts, controls work, no sound" already helps. Fixes are even better: the Nova's
settings live in one small file,
`devices/sm8550/packages/steamling-bsp-sm8550/boards/rpnova.conf`, and
[CONTRIBUTING.md](https://github.com/Steamling/steamling/blob/main/CONTRIBUTING.md) explains how to test a change on a running device.

Once the Nova has been tried and works well, it moves from **Testing** to **Supported**.

## Building an image

The [build guide](../5-building/building.md) walks through it. The image ends up in
`build/image/sm8550/`.
