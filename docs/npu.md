![The steamling holding up a Hexagon chip while a terminal on the PC sends Qualcomm's runtime over SSH to the handheld](images/headers/npu.png)

# Qualcomm's NPU runtime

The Snapdragon 8 Gen 2 has an NPU, a Hexagon processor for machine-learning work. Steamling sets
it up, but can't ship Qualcomm's **QNN runtime**: Qualcomm's license doesn't allow it. This page
fetches it once, straight onto the handheld, over SSH from a PC.

Only Governor's **FSR 4 Lite (NPU)** upscaler uses it (see
[NeuralScale](governor.md#neuralscale)). On the RP6 it cuts the time FSR 4 Lite takes on the GPU in
half, from 8 to 4 ms a frame. Every other upscaler works without it.

> [!NOTE]
> Qualcomm's license applies to what you download: keep it for your own use and don't share the
> files.

| Requirement | Details |
|---|---|
| **The handheld** | On Wi-Fi, in game mode or desktop mode |
| **Free space** | About 450 MB while you install it; about 120 MB stays |
| **A PC** | On the same network, with a terminal (Terminal or PowerShell on Windows, Terminal on a Mac, any on Linux) |

## 1. Turn on SSH

1. Change the default password: in desktop mode, open **Konsole** and run `passwd`.
2. In game mode, open **...** → **Governor** → **Files** and turn on **Allow SSH Logins**. It shows
   the line to type on your PC, such as `ssh deck@steamling` or `ssh deck@192.168.1.50`. See
   [Remote access](governor.md#remote-access).

## 2. Connect from your PC

In the PC's terminal, type the line Governor showed:

```sh
ssh deck@steamling
```

Type `yes` the first time, then your password. The prompt changes to `deck@steamling`; commands
now run on the handheld. If `steamling` isn't found, use the numbered address.

## 3. Download and install the runtime

Paste these lines as they are (as `deck`, not with `sudo`):

```sh
cd ~/Downloads
curl -L -o qnn.zip https://files.pythonhosted.org/packages/8d/48/7cc54d3a0b88f6f05536eb44ef2237a20799e88f3c61c6dc1640348b070b/onnxruntime_qnn-2.9.0-cp312-cp312-manylinux_2_34_aarch64.whl
unzip -q qnn.zip -d qnn
mkdir -p ~/.local/share/neuralscale/qnn/adsp
cp qnn/onnxruntime_qnn/{libQnnHtp.so,libQnnHtpPrepare.so,libQnnSystem.so,libQnnHtpV73Stub.so} ~/.local/share/neuralscale/qnn/
cp qnn/onnxruntime_qnn/libQnnHtpV73Skel.so ~/.local/share/neuralscale/qnn/adsp/
rm -r qnn qnn.zip
```

The download is about 100 MB and shows its progress. The last line removes everything but the five
files Steamling needs.

It's a package for Python programmers, [onnxruntime-qnn](https://pypi.org/project/onnxruntime-qnn/),
that happens to have the whole runtime in it (version 2.53). Its `Qualcomm_LICENSE.pdf` is the
license that applies. For a newer one, open **Download files** on that page and use the link of a
file that ends in `aarch64.whl`.

## 4. Check it

```sh
ls ~/.local/share/neuralscale/qnn ~/.local/share/neuralscale/qnn/adsp
```

You should see five files:

```
/home/deck/.local/share/neuralscale/qnn:
adsp  libQnnHtp.so  libQnnHtpPrepare.so  libQnnHtpV73Stub.so  libQnnSystem.so

/home/deck/.local/share/neuralscale/qnn/adsp:
libQnnHtpV73Skel.so
```

`libQnnHtpV73Skel.so` in `adsp` is the part that runs on the NPU. Governor hides the NPU choice
if any of the five files is missing or empty. Type `exit` to leave SSH. If you turned SSH on
just for this, turn it off again in Governor.

## 5. Pick it in Governor

Reopen the Quick Access Menu and go to Governor's **NeuralScale** tab. The **FSR 4 Lite (NPU)** line
at the bottom says **Ready**. Pick a game, turn on **Use Per-Game Settings**, choose **FSR 4 Lite
(NPU)** as its **Upscaler** and start the game.

You can also start with a GPU upscaler and switch to the NPU in Governor while playing.
Install the runtime before launching the game. If you installed it while playing, restart
the game once. NeuralScale launch options take priority over Governor's live controls.

- **It needs an ARM Proton:** Proton-CachyOS, Proton-GE, Armada Proton or Valve's Proton ARM64, not
  Proton Experimental. With another Proton, FSR 4 Lite runs on the GPU.
- **The first start takes a few seconds longer** to get the NPU ready. The GPU does all of the work
  until then, and **Right Now** on that tab says so.
- **If the NPU can't run,** FSR 4 Lite goes on on the GPU and the game keeps going. Governor shows
  the reason.

## Remove or update it

```sh
rm -rf ~/.local/share/neuralscale/qnn
```

The NPU choice disappears, and games that had it run FSR 4 Lite on the GPU. To update, remove the old
one, then repeat step 3 with the new link.

## Troubleshooting

| Problem | Fix |
|---|---|
| The NPU choice doesn't appear | Check step 4: all five files, with the skel in `adsp`. |
| The GPU does all the work | Use an ARM Proton for the game. The reason is under the upscaler's settings in Governor while the game runs. |
| Still stuck | Run `sudo steamling-diag` over SSH. Its NPU section lists the DSPs, device files, runtime files and why the last game didn't use it. Attach `/var/log/steamling-diag.txt` to a [new issue](https://github.com/Steamling/steamling/issues). |
