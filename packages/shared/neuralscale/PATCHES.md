# neuralscale

Built from [Steamling/neuralscale](https://github.com/Steamling/neuralscale), which is our own code,
so there are no patches. It started as michaelisomer-cyber's Winlator-NeuralScale. The shaders and
networks still come from there; the Vulkan layer and the DLL were written again in Rust, for Linux,
and nothing is taken from Winlator any more.

Left out on purpose:

- Qualcomm's QNN runtime and Hexagon skels: Qualcomm's binaries, under Qualcomm's terms.
  `docs/npu.md` shows how to add them.
- The DLL is only put in a prefix as `nvngx.dll` and `_nvngx.dll`. It also stands in for FSR 2, 3
  and 4 and XeSS, but games load those from their own folder first, and Proton sets `WINEDLLPATH`
  itself, so only a copy into the game's folder would catch them. The names they'd need are in
  `/usr/share/neuralscale/dll`.
