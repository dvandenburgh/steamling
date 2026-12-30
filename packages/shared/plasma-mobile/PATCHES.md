# plasma-mobile patches

Applied on top of v6.8.4. Each one is a fix from upstream's Plasma/6.8 branch that landed after
the 6.8.4 tag, taken verbatim, so all of them go away with 6.8.5. 0004 is the exception: it is only
on upstream's master so far, so check for it before dropping it. Numbers are never reused.

- `0001-taskswitcher-work-around-qt-6.12.patch`: upstream 8e8ad172b. With Qt 6.12, which the base
  carries, the task switcher doesn't load. This drops the type on one function argument in
  TaskList.qml that Qt 6.12 trips over.
- `0002-actiondrawer-avoid-shadowing-quick-settings-enabled.patch`: upstream 80769148b. The quick
  settings tiles named their on/off state `enabled`, which hides the item's own `enabled`, so a tile
  that was switched off also stopped taking input. The state is now called `toggleEnabled`.
- `0003-lockscreen-disable-content-behind-open-keypad.patch`: upstream 8256da0df. With
  notifications on the lock screen, the list behind the open PIN keypad still took touches, so PIN
  digits went missing.
- `0004-screenbrightnessplugin-fix-brightness-slider-initialization-races.patch`: upstream
  826bfa2d7c. When the shell started before the power service was ready, the brightness slider
  stayed hidden, or showed the wrong level, until the shell was restarted. Two lines of its context
  are adapted to 6.8, which sets the brightness with another call.
