![A puzzled steamling studying a bug through a magnifying glass, beside a results card and a handheld showing a warning](images/headers/troubleshooting.png)

# Known issues

Things that are known not to work, or not to work well yet. Something missing from this list?
Open an [issue on GitHub](https://github.com/Steamling/steamling/issues).

## Steam and game mode

- **Game mode can take a long time to come up.** The first time it starts, or after a Steam update,
  Steam can take a *long* while to get ready, especially when running from an SD card. The
  Steamling logo stays on screen while it does; a short black gap before the logo appears
  is normal. Leave the device alone and it will get there.
- **Steam's "Add a Non-Steam Game" dialog does not work.** Use **Governor → Files** to add
  one instead.
- **The performance overlay (MangoHud) costs a little performance.** It's fine for dialing in
  settings, but turn it off
  for real play. Honestly, consider this a feature: stop staring at the numbers and enjoy the
  game 😃

- **The Upscaler is new and still being tried.** It works by telling the game it has an NVIDIA
  RTX card, and a game that believes that can offer settings the handheld can't run (ray tracing,
  NVIDIA Reflex) or take a code path that fails. If a game looks wrong with the Upscaler on, try
  the **Game Fixes** on Governor's NeuralScale tab; if it crashes, or still looks wrong, set the
  Upscaler back to **Off** there and restart the game. Games with anti-cheat may object to it too. The full FSR 4 can leave trails behind moving things; FSR 4 Lite doesn't as
  much.

## Hardware

- **No battery charge limit on the Retroid Pocket 6.** Its battery firmware refuses a charge
  limit (the request times out), so Steam doesn't offer the setting and the battery always charges
  to 100%.
- **USB file transfer runs at USB 2 speed on the Retroid Pocket 6.** The port connects to a
  computer at USB 2 speed even with a USB 3 cable and port, so big copies take a while. Copying
  [over the network](emulation-setup.md#copying-files-over-the-network) or with the microSD card
  in a card reader can be quicker.
- **Docking is new.** Moving game mode to a TV over a USB-C dock, and sound following it, are built
  for the Retroid Pocket 6 but haven't been tried on many docks and TVs yet. If yours doesn't show
  a picture, or the sound stays on the handheld, please say which dock or adapter you used.
- **Gyro works through Steam's controller settings only.** On the RP6, the gyro works for gyro
  aiming set up in Steam's controller settings, in any game. Emulators that read motion themselves (motion controls
  in Wii U and 3DS games) don't get it yet, because they see Steam's virtual controller rather
  than the handheld's. The Nova's motion sensor isn't working yet. To turn it off, use the
  **Gyro** switch in Governor's Controller tab. If it reads its axes turned on your unit, see
  `/etc/steamling/gyro.conf` in [Supported devices](devices.md#gyro).

## The Nova (test build)

The Retroid Pocket Nova has an image and should start, but nobody has reported back on it yet,
so treat this as a starting point rather than the whole story.

- **Screen settings are first guesses.** Resolution, rotation and HDR brightness come from its
  screen's driver and armada's settings. If the picture is sideways or the wrong size, the fix is
  usually one line in its board file.
