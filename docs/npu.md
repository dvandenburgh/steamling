![The steamling holding up a Hexagon chip while a terminal on the PC sends Qualcomm's runtime over SSH to the handheld](images/headers/npu.png)

# Qualcomm's NPU runtime

The Snapdragon 8 Gen 2 has an NPU, a Hexagon processor for machine-learning work. Steamling sets
it up, but can't ship Qualcomm's **QNN runtime**: Qualcomm's license doesn't allow it. This page
fetches it once, straight onto the handheld, over SSH from a PC.

Only Governor's experimental **FSR 4 Lite on the NPU** upscaler uses it (see
[NeuralScale](governor.md#neuralscale)). Every other upscaler works without it.

> [!NOTE]
> Qualcomm's license applies to what you download: keep it for your own use and don't share the
> files.

| Requirement | Details |
|---|---|
| **The handheld** | On Wi-Fi, in game mode or desktop mode |
| **Free space** | About 3 GB for the download; about 115 MB stays |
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
curl -LO https://softwarecenter.qualcomm.com/api/download/software/sdks/Qualcomm_AI_Runtime_Community/All/2.52.0.261104/v2.52.0.261104.zip
unzip -q v2.52.0.261104.zip -d qairt
LIB=$(find qairt -type d -path '*lib/aarch64-oe-linux-gcc11.2' | head -1)
SKEL=$(find qairt -path '*lib/hexagon-v73/unsigned/libQnnHtpV73Skel.so' | head -1)
mkdir -p ~/.local/share/neuralscale/qnn/adsp
cp "$LIB"/{libQnnHtp.so,libQnnHtpPrepare.so,libQnnSystem.so,libQnnHtpV73Stub.so} ~/.local/share/neuralscale/qnn/
cp "$SKEL" ~/.local/share/neuralscale/qnn/adsp/
rm -rf qairt v2.52.0.261104.zip
```

The download is close to 3 GB and shows its progress. The last line removes everything but the
five files Steamling needs.

This is the version Steamling was tried with. Qualcomm's
[AI Engine Direct SDK](https://www.qualcomm.com/developer/software/qualcomm-ai-engine-direct-sdk)
page has the newest; it installs the same way, with its own file name in the `curl`, `unzip` and
`rm` lines.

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

`libQnnHtpV73Skel.so` in `adsp` is the part that runs on the NPU; without it, Governor hides the
NPU choice. Type `exit` to leave SSH. If you turned SSH on just for this, turn it off again in
Governor.

## 5. Pick it in Governor

Reopen the Quick Access Menu and go to Governor's **NeuralScale** tab. The **FSR 4 Lite on the
NPU** line says it's ready, and **FSR 4 Lite on the NPU (experimental)** is in the **Upscaler**
list. Pick it for a game and start the game.

- **It needs an ARM Proton:** Proton-GE, Proton-CachyOS or Valve's Proton ARM64, not Proton
  Experimental. Other Protons get FSR 3 instead.
- **If the NPU can't run,** it falls back to FSR 3 on the GPU and the game keeps going. The NPU
  code was made for newer chips and isn't proven on the RP6 yet, so expect this.

## Remove or update it

```sh
rm -rf ~/.local/share/neuralscale/qnn
```

The NPU choice disappears, and games that had it get FSR 3. To update, remove the old one, then
repeat step 3 with the new link.

## Troubleshooting

| Problem | Fix |
|---|---|
| The NPU choice doesn't appear | Check step 4: all five files, with the skel in `adsp`. |
| The game runs on FSR 3 | Use an ARM Proton for the game. NeuralScale shows which upscaler is running. |
| Still stuck | Run `sudo steamling-diag` over SSH. Its NPU section lists the DSPs, device files, runtime files and why the last game fell back. Attach `/var/log/steamling-diag.txt` to a [new issue](https://github.com/Steamling/steamling/issues). |
