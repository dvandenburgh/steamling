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

## Hardware

- **No battery charge limit on the Retroid Pocket 6.** Its battery firmware refuses a charge
  limit (the request times out), so Steam doesn't offer the setting and the battery always charges
  to 100%. Other handhelds that support one, like the Odin 3, get the setting in Steam.
- **USB file transfer runs at USB 2 speed on the Retroid Pocket 6.** The port connects to a
  computer at USB 2 speed even with a USB 3 cable and port, so big copies take a while. Copying
  [over the network](emulation-setup.md#copying-files-over-the-network) or with the microSD card
  in a card reader can be quicker.
- **Docking is new.** Moving game mode to a TV over a USB-C dock, and sound following it, are built
  for the Retroid Pocket 6 but haven't been tried on many docks and TVs yet. If yours doesn't show
  a picture, or the sound stays on the handheld, please say which dock or adapter you used.
- **Gyro works through Steam's controller settings only.** On the handhelds that have one (the
  RP6, Odin 3, Odin 3 Portal, Pocket S2 and Pocket FIT), the gyro works for gyro aiming set up in
  Steam's controller settings, in any game. Emulators that read motion themselves (motion controls
  in Wii U and 3DS games) don't get it yet, because they see Steam's virtual controller rather
  than the handheld's. The other handhelds' motion sensors aren't working yet. If the gyro reads its axes turned on your unit, or you'd rather have it
  off, see `/etc/steamling/gyro.conf` in [Supported devices](devices.md#gyro).

## Test builds

Everything below applies to the handhelds marked "test build" in
[Supported devices](devices.md). They have an image and should start, but nobody has reported
back on them yet, so treat this list as a starting point rather than the whole story.

- **Second screens stay dark.** The AYN Thor, AYN Thor Lite and AYANEO Pocket DS show Steam on
  the top screen only; the bottom screen's touch input is switched off so it doesn't land on the
  top one.
- **Older Windows games on the Snapdragon 865 (SM8250) handhelds.** Windows games made for
  DirectX 9, 10 or 11 (most Windows games, apart from newer DirectX 12 ones) won't start on these
  handhelds yet. The translation layer Proton uses for them (DXVK 3) needs graphics features this
  chip's GPU doesn't have, and an older version that works hasn't been packaged yet. Linux games
  and DirectX 12 games are not affected.
- **AYANEO and KONKR controls.** Their controllers are switched into the right mode when the
  handheld starts. Some AYANEO extras (the custom buttons, the gamepad mode switch) need drivers
  that Steamling's Snapdragon 8 Gen 2 system doesn't have yet.
- **Screen settings are first guesses.** Resolution, rotation and HDR brightness for each
  handheld come from its screen's driver and armada's settings. If the picture is sideways or the
  wrong size, the fix is usually one line in that handheld's board file.
