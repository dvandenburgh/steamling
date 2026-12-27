![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Using the controller in desktop mode

In desktop mode, the controller works as a keyboard and mouse, so you can get around without
touching the screen. When a game or emulator starts, it gets a normal controller; when it closes,
the desktop controls come back.

**Desktop mode:** press **Steam** → **Power** → **Switch to Desktop**. **Back to game mode:** open
the **Return to Game Mode** app.

## Controls

Face buttons are listed by position, since the printed letters differ between devices.

| Control | Does |
|---|---|
| D-pad | Arrow keys: move between icons, list items and on-screen keyboard keys |
| Bottom face button | Enter: open the highlighted app, press the highlighted key |
| Right face button | Escape: close a dialog or menu |
| Left face button | Hide the on-screen keyboard |
| Top face button | Space |
| Left or right stick | Move the pointer |
| R2 / L2 | Left click / right click (press fully) |
| L1 / R1 | Ctrl / Alt (hold, then press another button) |
| Start | Windows key: opens the app menu |

## Home screen

Press the D-pad to highlight an app, keep pressing to move, and press the bottom button to open
it. On a fresh install the apps are on the dock along the bottom, so press down to reach them.

On desktop Plasma (the PC-style desktop you can add from Steamling Tools) this works on desktop
icons too, after you click an empty spot on the desktop.

## Typing

Tap a text field to bring up the on-screen keyboard. Then:

| Control | Does |
|---|---|
| D-pad | Moves a highlight over the keys |
| Bottom face button | Presses the highlighted key |
| Left face button | Hides the keyboard |

Tap the field again to bring it back. It only appears when you tap with a finger, not when you
click with the pointer.

## Turning it off

Run this in Konsole, then switch to game mode and back:

```sh
kwriteconfig6 --file kwinrc --group Plugins --key gamecontrollerEnabled false
```

Set it to `true` (or delete the line from `~/.config/kwinrc`) to turn it back on.

KDE's own **Game Controller** page is hidden from the settings app for now. It kept the controller
to itself for as long as settings was open, which stopped the pointer.

The on-screen keyboard's D-pad navigation is a separate switch: **Keyboard navigation** in the
virtual keyboard's settings.
