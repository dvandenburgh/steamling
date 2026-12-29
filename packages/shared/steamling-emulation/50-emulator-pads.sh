#!/bin/bash
# The handheld's buttons are another controller in desktop mode than in game mode, and Eden,
# Lichii, Ryujinx and Dolphin find theirs by its id or name. Game mode puts it back (steamling-steam).
exec /usr/lib/steamling/steamlingd emulator-pads desktop
