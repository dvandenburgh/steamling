![A puzzled steamling studying a bug through a magnifying glass, beside a results card and a handheld showing a warning](images/headers/troubleshooting.png)

# Known issues

What doesn't work, or doesn't work well, yet. Found something that isn't listed? Open an
[issue on GitHub](https://github.com/Steamling/steamling/issues).

## Steam and game mode

| Issue | Details and workaround |
|---|---|
| **Game mode is slow to start the first time** | The first start, or the first after a Steam update, can take a long while, especially from an SD card. The steamling, or Steam's own loading screen, stays up meanwhile. Leave it be. |
| **Steam's Add a Non-Steam Game dialog doesn't work** | Use [Governor → Files](governor.md#adding-non-steam-games) instead. |
| **The performance overlay costs a little performance** | Use it to dial in settings, then turn it off to play. |
| **NeuralScale upscaling is new** | It's on by itself in games it can upscale. For DLSS it tells the game it has an NVIDIA RTX card, so a game may start with graphics settings meant for one, offer some the handheld can't run (ray tracing, Reflex) or take a path that fails. Set the game to Low yourself. If a game looks wrong, try the [Game fixes](governor.md#if-something-looks-wrong); if it crashes or still looks wrong, set **Upscaler** to **Off** and restart it. For a game you play online, set it to **Off** too: its anti-cheat may object. |
| **Recording and streaming from the handheld use the CPU** | Steam's hardware encoders are for AMD, Intel and NVIDIA. Steamling includes the VA-API driver for the Snapdragon's encoder, but nobody has checked whether Steam uses it. Expect clips and streams *from* the handheld to cost battery and a few frames. In **Settings → Game Recording**, pick **Record Manually**, and a lower quality if a game stutters. Streaming *to* the handheld isn't affected. |

## Hardware

| Issue | Details and workaround |
|---|---|
| **No battery charge limit on the RP6** | Its battery firmware refuses one (the request times out), so Steam doesn't offer the setting and it always charges to 100%. |
| **USB file transfer runs at USB 2 speed on the RP6** | The port connects at USB 2 speed even with USB 3 cables and ports. Copying [over the network](emulation-setup.md#copying-files-over-the-network), or with the card in a reader, can be quicker. |
| **Docking is new** | TV out and sound over a USB-C dock are built for the RP6 but tried on few docks and TVs. No picture, or sound stays on the handheld? Please report which dock or adapter. |
| **Gyro in emulators is new** | Cemu and Azahar are set up for motion controls, and any emulator using the cemuhook/DSU protocol can read `127.0.0.1`, port `26760`. Tried in few games: if tilting goes the wrong way, please report it. Turn it off with the **Gyro** switch in [Governor's Controller tab](governor.md#controller). Axes wrong on your unit? See [Supported devices](devices.md#gyro). |

### One Spectre protection is off

Processors can be tricked into leaking the kernel's memory through their branch history. Linux can
guard against that, but the guard slows down everything a game asks of the system, so Steamling
switches it off, as Valve does on the Steam Frame. To have it back until the next Steamling update,
run this in **Konsole** (desktop mode) and restart:

```sh
sudo sed -i 's/ nospectre_bhb//' /usr/lib/steamling/kernel-cmdline
sudo /usr/lib/steamling/steamling-cmdline-sync
```

### Stay on OpenABL 1.2

OpenABL 1.3 stopped starting the `KERNEL` file Steamling boots from, so a handheld updated to it
can't find Steamling. A handheld already on 1.3 goes back with
[Recovering the bootloader](recovering-the-bootloader.md).

Steamling can also write the kind of boot entry 1.3 looks for, but it's off until it has been
tried on an RP6. To try it from a card (nothing on internal storage changes):

1. Boot Steamling from the microSD card and run:

   ```sh
   echo STEAMLING_BOOT_BLS=1 | sudo tee -a /etc/steamling/device.conf
   sudo /usr/lib/steamling/steamling-boot-deploy
   ```

2. Restart. OpenABL 1.2 starts the new entry. If Steamling comes up and `ls /sys/firmware/efi`
   lists files, it booted the new way.
3. If it doesn't come up, put the card in a computer and delete its `loader` folder. The card boots
   the old way again.

## Retroid Pocket Nova (testing)

The Nova has an image and should start, but nobody has reported on it yet. Treat this list as a
starting point.

| Issue | Details |
|---|---|
| **Screen settings are first guesses** | Resolution, rotation and HDR brightness come from its screen driver and armada's settings. A sideways or wrongly sized picture is usually a one-line fix in its board file. |
| **The motion sensor doesn't work yet** | Gyro aiming and motion controls are unavailable on the Nova. |
