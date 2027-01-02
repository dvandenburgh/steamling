# neuralscale

Built from [Steamling/neuralscale](https://github.com/Steamling/neuralscale).
It started as michaelisomer-cyber's Winlator-NeuralScale. The FSR and SGSR 2
shaders and the network still come from there. The Steamling Upscaler is our own, and the Vulkan layer
and the DLL were written again in Rust, for Linux. Nothing is taken from Winlator any more.

`0001-neuralscale-frame.patch` keeps Vulkan descriptor writes on the stack, leaves a ready
upscaler in place and gives the exposure image a single reader and writer. Build and
validate `measure.spv` from the patched shader before packaging the assets.

Left out on purpose:

- Qualcomm's QNN runtime and Hexagon skels: Qualcomm's binaries, under Qualcomm's terms.
  `docs/npu.md` shows how to add them.

How the DLL reaches a game (`gamelaunch/upscaler.rs` in steamlingd):

- For DLSS it goes in the prefix as `nvngx.dll` and `_nvngx.dll`.
- FSR and XeSS come in the game's own folder, which stays as it is. Wine takes
  `/usr/share/neuralscale/wine` first when `WINEDLLPATH` names it. Proton 11, GE and CachyOS pass that
  on; Proton 10 and older put their own in its place.
- AMD's library also has frame generation in it, so the DLL gets a copy of the game's own to pass
  that on to. It has to be a copy: Wine sees through a link.
