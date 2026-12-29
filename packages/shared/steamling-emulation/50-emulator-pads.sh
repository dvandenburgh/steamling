#!/bin/bash
# The handheld's buttons are another controller in desktop mode than in game mode, and Eden and Ryujinx
# find theirs by its id. Game mode puts it back (steamling-steam).
exec /usr/lib/steamling/steamlingd emulator-pads desktop
