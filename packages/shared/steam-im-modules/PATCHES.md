# steam-im-modules patches

Applied on top of Valve's `jupiter-20240131` tag. Numbers are never reused.

- `0001-Build-the-Qt-plugin-against-Qt-6.patch`: ours. Valve's build looks for Qt 5, which the
  system doesn't carry, and a Qt 6 app can't load a Qt 5 plugin anyway. It finds Qt 6 instead
  (and Qt 6.10's separate GuiPrivate package), uses ECM's plain KDE compiler settings in place of
  the framework ones (current ECM wants a `metainfo.yaml` for those), and raises the CMake
  minimum to 3.16, since CMake 4 refuses anything below 3.5. The plugin's code is unchanged.
- `0002-Type-a-letter-once-in-GTK-3-apps-that-handle-keys-them.patch`: ours. The GTK 3 module
  committed a letter when its key came up and left the key going down to the app. GTK's own text
  fields ignore that, but a Chromium-based app like Heroic types it, so every letter came out
  twice. The module now builds on GTK's simple input method, which commits on the press and tells
  the app so. Checked with Chrome under Xvfb: "Hello 12" was "Hheelllloo 1122" before.
