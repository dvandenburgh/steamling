steamling - Your Games Folder
===========================

This folder (~/Emulation) is where everything goes. Copy your files into the
matching subfolder and they are picked up automatically the next time ES-DE starts.

1. ROMS -> ~/Emulation/ROMs/<system>/
   Put each game in the folder for its system, e.g.
     ROMs/snes/    Super Nintendo games
     ROMs/psx/     PlayStation 1 games
     ROMs/ps2/     PlayStation 2 games
     ROMs/switch/  Nintendo Switch games
     ROMs/switch2/ Nintendo Switch 2 games
   (One subfolder per system was created for you. Empty systems stay hidden in the
   menu until you add a game.)

   MORE ROOM ON A MICROSD CARD -> <card>/Emulation/ROMs/<system>/
   Put a microSD card in and the same folders appear on it. Games on the card
   and games here show up together in ES-DE. Take the card out and its games
   just drop off the list until it's back.
   (ES-DE reads ~/Emulation/Library, which holds links to both. Don't put games
   there: use ROMs/ here or the card's Emulation/ROMs/.)

2. BIOS FILES -> ~/Emulation/BIOS/
   Some systems need original BIOS/firmware files. Every emulator looks here.
   Exact filenames matter:
     PS2:       rename your BIOS dump to  ps2-bios.bin
     PS1:       scph5501.bin (and friends) as dumped
     Dreamcast: dc/dc_boot.bin + dc/dc_flash.bin (note the dc subfolder)
     GBA:       gba_bios.bin (optional - improves accuracy)
     Saturn:    saturn_bios.bin
     Xbox:      mcpx_1.0.bin + Complex_4627.bin (the hard disk image is already there)
   If a game won't boot, it's usually a missing or misnamed BIOS - the emulator's
   error message names the exact file it wants.

3. NINTENDO SWITCH
   Steamling ships no Switch emulator. Drop your own Eden, Lichii or Ryujinx build in
   (section 4) and it is set up for you: controller, fullscreen, vsync and resolution come
   pre-configured. They need your own keys and firmware, in their own folders (not BIOS/):
     Eden:     keys prod.keys + title.keys -> ~/.local/share/eden/keys/
               firmware .nca files          -> ~/.local/share/eden/nand/system/Contents/registered/
     Lichii:   the same two folders under ~/.local/share/lichii/. Start it once in desktop mode
               first: if you have Eden, it offers to copy Eden's keys, firmware and saves.
     Ryujinx:  keys -> ~/.config/Ryujinx/system/    firmware: install it from Ryujinx's own menu
   Switch 2 games always run in Lichii. Switch games run in Eden; to pick another, go to
   Other Settings -> Alternative Emulators in ES-DE.
   Lichii starts in Handheld mode for both consoles. Pick Docked in a game's Properties
   for an original Switch game at 1080p. Switch 2 games can run out of memory even after
   starting. Lichii recommends 16 GB. Close other games first and save often.

4. YOUR OWN EMULATOR BUILDS -> ~/Emulation/emulators/<name>/
   Every standalone emulator has a folder here. Put ONE file in it (an AppImage or a
   binary) and Steamling launches that instead of its own build, from ES-DE and from Steam
   alike, with the same pre-made settings. Remove the file to go back to the built-in one.
   Folders: eden, lichii, ryujinx, armsx2, rpcs3, vita3k, xemu, dolphin, cemu, azahar, ppsspp.

5. GET IT INTO YOUR STEAM LIBRARY
   In ES-DE, press the Favorite button on any game to star it. Starred games are
   added to your Steam library automatically (in a "Steamling" collection) - no manual
   setup. Un-star to remove it again. New/removed favorites appear next time you
   enter Game Mode.

6. BUTTONS THAT WORK IN EVERY EMULATOR
   Hold Select and press the other one:
     Select + Start (hold for a second)   close the game, back to ES-DE or Steam
     Select + X                           the emulator's menu
     Select + R1 / L1                     save state / load state
     Select + R2                          fast forward
   Not every emulator has all of them.

Saves and save-states live in ~/Emulation/Saves and ~/Emulation/States, so a single
copy of this ~/Emulation folder is fully self-contained and portable.

MOVING YOUR ROMS (e.g. to an SD card): ES-DE Menu -> Other Settings -> ROM directory,
pick the new location, move the files there. Everything else follows automatically.

You (and only you) are responsible for supplying game and BIOS files you legally own.
