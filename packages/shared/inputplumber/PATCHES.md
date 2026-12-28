# InputPlumber patches

Applied on top of v0.86.1. Its manager fixes touch the files 0001 adds the FastRPC source to, so 0001's import line and one manager.rs hunk were refreshed (the result is the same code); 0002-0008 are unchanged from 0.86.0. 0001-0004 come from armada's InputPlumber package (`0005-`, `0006-`, `0008-`
and `0009-` there), rebased from 0.83.0. Numbers are never reused.

- `0001-feat-ssc-qualcomm-sensor-core-support.patch`: the FastRPC IMU source, from
  ShadowBlip/InputPlumber pull request 590, commit 3caa7902d92e, with armada's fixes on top. The
  Cargo.lock entry for libloading is added here, so `cargo fetch --locked` works.
  Rebased onto 0.85.0, which finds devices through a udev monitor instead of inotify: the monitor
  now also watches the `misc` subsystem and passes on only `fastrpc*` nodes, so the sensor core's
  node is still picked up when it appears after InputPlumber has started.
- `0002-feat-ssc-gyro-auto-calibration.patch`: armada.
- `0003-feat-ssc-suspend-source-devices-across-system-sleep.patch`: armada. Rebased: InputPlumber has no
  `ResetEffects` source command, which armada adds in a patch not carried here. The hooks are called
  by upstream's `inputplumber-suspend.service`, which steamling-bsp-common pulls into sleep.target and
  gives a 5 s limit; without it the gyro streamed through every sleep (227 ADSP wakeups a second and
  37 mA over ten minutes on the RP6).
- `0004-feat-ssc-mount-correction-from-the-environment.patch`: armada.
- `0005`-`0007` were the KONKR Pocket FIT button fix and the SSC gyro on the Odin 3, Pocket FIT and
  Pocket S2 (armada); retired with those boards.
- `0008-revert-steam-deck-imu-axis-order.patch`: reverts upstream b3599bd from 0.86.0, which swaps
  yaw and roll (and flips one of them) in the Steam Deck targets. The RP6's gyro config
  (the family BSP's RSInput config) was set up against the old order, so the gyro would come out with yaw
  and roll swapped. Drop it once a tilt test in Steam on the RP6 shows which order is right.
- `0009-feat-source-wait-for-evdev-input-instead-of-polling.patch` (ours): source drivers whose device
  hands them a file descriptor wait for input with poll(2) instead of sleeping a fixed 2.5 ms between
  polls; the evdev gamepad and keyboard devices do. Measured on the RP6, the built-in pad's and the
  gpio buttons' threads each woke about 400 times a second at idle, and an event waited up to 2.5 ms
  to be read. With 0010 a command wakes the driver at once (without it, the driver woke every 10 ms
  to look for one); it keeps the timed sleep while the translator has delayed events, and falls back to it if the
  descriptor errors or hangs up; the FastRPC IMU source has no descriptor and polls as before.
  Tests for the wait cover input waiting, the timeout and a hung-up descriptor. Worth sending upstream.
- `0010-feat-source-wake-a-waiting-driver-for-its-commands.patch` (ours): 0009's wait couldn't see the
  command channel, so force feedback and LED commands waited for the wait to time out, up to 10 ms
  for every rumble Steam sends. Each driver now has a doorbell, an eventfd its SourceDeviceClient
  writes after every command, and waits on it beside the device, so commands are handled at once and
  the wait can run to 100 ms at idle. A test checks a client command wakes the wait. The FastRPC IMU
  source still polls: its samples arrive through the GLib loop it pumps from poll(). Goes upstream
  with 0009.
- `0011-feat-target-let-a-device-with-nothing-to-poll-sleep.patch` (ours): the other side of 0009. The
  virtual keyboard's driver ran every 8 ms for nothing, 125 wake-ups a second for as long as the
  handheld is on; it now waits for a key to send. The controller target keeps its 250 reports a
  second, which Steam expects of a Steam Deck. The idea is RetroForge's (their 0005, which does the
  same for targets not used here). Goes upstream with 0009.
- `0012-feat-source-follow-a-gamepad-whose-ranges-change.patch` (ours): the ranges of the axes were read
  once, when the pad was opened, and a calibration or a new stick response in Governor changes them.
  Until the next restart every value was then scaled by the old range: with Full Tilt at 80%, a full
  push came out as 80%. The gamepad driver now sends SYN_CONFIG with a new range (kernel patch 1356)
  and the source reads the ranges again. Tests cover the scaling and the signal. Goes upstream with
  0009.
