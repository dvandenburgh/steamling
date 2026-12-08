# InputPlumber patches

Applied on top of v0.86.0, unchanged from 0.85.0. They come from armada's InputPlumber package (`0005-`, `0006-`, `0008-`
and `0009-` there), rebased from 0.83.0. Numbers are never reused.

- `0001-feat-ssc-qualcomm-sensor-core-support.patch`: the FastRPC IMU source, from
  ShadowBlip/InputPlumber pull request 590, commit 3caa7902d92e, with armada's fixes on top. The
  Cargo.lock entry for libloading is added here, so `cargo fetch --locked` works.
  Rebased onto 0.85.0, which finds devices through a udev monitor instead of inotify: the monitor
  now also watches the `misc` subsystem and passes on only `fastrpc*` nodes, so the sensor core's
  node is still picked up when it appears after InputPlumber has started.
- `0002-feat-ssc-gyro-auto-calibration.patch`: armada.
- `0003-feat-ssc-suspend-source-devices-across-system-sleep.patch`: armada. Rebased: InputPlumber has no
  `ResetEffects` source command, which armada adds in a patch not carried here.
- `0004-feat-ssc-mount-correction-from-the-environment.patch`: armada.
- `0005-fix-Hardware-Support-KONKR-Pocket-FIT-MCU-system-buttons.patch`: armada's `0004-`, verbatim.
  Some Pocket FIT units send Menu, Equals, K and the LC/RC pair over the controller MCU's UART
  (the kernel's konkr_sysbtn device) instead of the "AYANEO DEVICE" keyboard, and enumerate the
  Xbox mode pad on port 2.
- `0006-feat-Hardware-Support-SSC-gyro-on-the-AYN-Odin-3-and-KONKR-Pocket-FIT.patch`: the FastRPC IMU
  source on upstream's Odin 3 and Pocket FIT configs, with the mount matrices from armada's `0007-`,
  as `passthrough` like Steamling's own RP6 config. Only the boards whose firmware package ships
  sensor data get the source turned on.
- `0007-feat-Hardware-Support-SSC-gyro-on-the-AYANEO-Pocket-S2.patch`: the same source on upstream's
  Pocket S2 config, with the Pocket DS mount matrix armada's `0007-` gives it (armada 4062110,
  checked with a tilt test), as `passthrough`.
- `0008-revert-steam-deck-imu-axis-order.patch`: reverts upstream b3599bd from 0.86.0, which swaps
  yaw and roll (and flips one of them) in the Steam Deck targets. The mount matrices above were
  checked on hardware against the old order, so the gyro would come out with yaw and roll
  swapped. Drop it once a tilt test in Steam on an SSC board shows which order is right.
