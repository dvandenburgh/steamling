# neuralscale

Built from Steamling/neuralscale, our fork of michaelisomer-cyber/Winlator-NeuralScale. The fork
imports upstream's layer (`app/src/main/cpp/fsr4npu`), bridge DLLs (`app/src/main/cpp/fsr4npu_win`)
and assets (`app/src/main/assets/fsr4`) unchanged at upstream `fbd2a01`, and keeps its own changes
as commits on top, so a newer upstream drops in by re-importing those three folders:

- A top-level CMake build for Linux (aarch64 and x86_64), plus small stand-ins for the Android
  headers the layer includes (`layer/compat/`): logging to stderr, AHardwareBuffer calls that
  fail so the layer takes its host-memory paths, the SoC name from `/sys/devices/soc0/machine`.
- Assets fall back to `/usr/share/neuralscale` instead of Winlator's app folder.
- The NPU code builds on Linux and may try the SM8550's Hexagon v73, but only once a
  `libQnnHtpV73Skel.so` has been supplied. x86 builds never try the NPU. The container-side
  libcdsprpc is loaded from `WINLATOR_FSR4_NATIVELIB_DIR/preload`.

Left out on purpose:

- Qualcomm's QNN runtime and Hexagon skels: Qualcomm's binaries, under Qualcomm's terms.
- Upstream's frame-generation DLLs (`wl_ffx_fg_dx12.dll`, `wl_optifg_dxgi.dll`) and per-game mod
  packs (`upscaler_mods/`): prebuilt with no source in the repo.
- The `nvapi64.dll` shim is built and shipped but not put in a prefix: Proton links its own
  dxvk-nvapi into `system32` on every launch, and the layer's RTX spoof is what dxvk-nvapi needs.
- The FSR 2/3/4 and XeSS bridges are shipped in `/usr/share/neuralscale/dll` but not put in a
  prefix: games load those from their own folder first, and Proton sets `WINEDLLPATH` itself,
  so only a copy into the game's folder would catch them.
