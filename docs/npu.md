![The steamling holding up a Hexagon chip while a terminal on the PC sends Qualcomm's runtime over SSH to the handheld](images/headers/npu.png)

# Qualcomm's NPU runtime

The Snapdragon 8 Gen 2 in the Retroid Pocket 6 and Nova has an NPU: a Hexagon processor built
for machine-learning work, beside the CPU and GPU. Steamling sets it up already (the `fastrpc`
package and the handheld's DSP firmware). What it can't ship is the runtime that runs the
upscaler's model on the NPU, Qualcomm's **QNN runtime**, because Qualcomm's license doesn't let
others hand it out. So you fetch it once yourself, straight onto the handheld.

Today one thing uses it: Governor's experimental **FSR 4 Lite on the NPU** upscaler (see
[Governor's NeuralScale tab](governor.md#neuralscale)). Without the runtime, every other upscaler
still works; only that one choice stays hidden.

Qualcomm's license applies to what you download: keep it for your own use, and don't share the
files.

This page does it the way Steamling's own handhelds were set up: over SSH from a PC, with the
handheld downloading the runtime itself, so nothing has to be copied across by hand.

## What you need

- The handheld on Wi-Fi, in game mode or desktop mode.
- About 3 GB free on the handheld for the download. Only about 115 MB stays once it's done.
- A PC on the same network with a terminal: **Terminal** or **PowerShell** on Windows 10 and
  11, **Terminal** on a Mac, any terminal on Linux. All of them have `ssh` built in.

## 1. Turn on SSH

Every Steamling starts with the same password, so change yours first. Switch to desktop mode,
open the **Konsole** app and run:

```bash
passwd
```

Then go back to game mode, open the Quick Access Menu (the **...** button), pick **Governor**,
open the **Files** tab and turn on **Allow SSH Logins** under **Remote Access**. It shows the
exact line to type on your PC, something like `ssh deck@steamling` or `ssh deck@192.168.1.50`.
[Remote access](governor.md#remote-access) has more on that switch.

## 2. Connect from your PC

On the PC, open the terminal and type the line Governor showed you:

```bash
ssh deck@steamling
```

The first time, `ssh` asks whether you trust the handheld: type `yes`. Then enter the password
you set. The prompt changes to `deck@steamling`, and from here on every command runs on the
handheld. If `steamling` isn't found, use the address with the numbers instead.

## 3. Download and install the runtime

Paste these lines into the same window, as they are (as `deck`, not with `sudo`):

```bash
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

The download is close to 3 GB, so the `curl` line takes a while; it shows its progress as it
goes. The last line throws away everything but the five files Steamling needs.

That link is the version Steamling was tried with. Qualcomm's
[AI Engine Direct SDK](https://www.qualcomm.com/developer/software/qualcomm-ai-engine-direct-sdk)
page has the newest one; a newer version installs the same way, with its own file name in the
`curl`, `unzip` and `rm` lines.

## 4. Check it

```bash
ls ~/.local/share/neuralscale/qnn ~/.local/share/neuralscale/qnn/adsp
```

You should see these five files:

```
/home/deck/.local/share/neuralscale/qnn:
adsp  libQnnHtp.so  libQnnHtpPrepare.so  libQnnHtpV73Stub.so  libQnnSystem.so

/home/deck/.local/share/neuralscale/qnn/adsp:
libQnnHtpV73Skel.so
```

`libQnnHtpV73Skel.so` in `adsp` matters most: it's the part that runs on the NPU itself, and
without it Governor keeps the NPU choice hidden. Type `exit` to close the SSH session.

## 5. Pick it in Governor

Close and reopen the Quick Access Menu, then open Governor's **NeuralScale** tab. The **FSR 4 Lite
on the NPU** line at the top now says it's ready, and **FSR 4 Lite on the NPU (experimental)** is in the
**Upscaler** list. Pick it for a game and start the game.

Two things to know:

- It only works with an ARM Proton: Proton-GE, Proton-CachyOS or Valve's Proton ARM64, not Proton
  Experimental. A game on another Proton gets FSR 3 instead.
- If the NPU can't run, the upscaler falls back to FSR 3 on the GPU and the game keeps going.
  The NPU code was made for newer chips and hasn't been proven on the RP6 yet, so expect that.

## Turning SSH off again

If you only turned on SSH for this, turn **Allow SSH Logins** off again in Governor's **Files**
tab.

## Removing it, or installing a newer version

To remove the runtime, connect over SSH as above and run:

```bash
rm -rf ~/.local/share/neuralscale/qnn
```

The NPU choice disappears from Governor, and a game that had it picked gets FSR 3. For a newer
version, remove the old one this way, then do step 3 again with the new link.

## If it doesn't work

- **The NPU choice doesn't show up:** check step 4. All five files have to be there, with the
  skel in `adsp`.
- **The game runs, but on FSR 3:** check that the game uses an ARM Proton. Governor's NeuralScale
  tab shows which upscaler is actually running.
- **Still stuck:** run `sudo steamling-diag` over SSH. Its NPU section lists the DSPs, the device
  files, the runtime files it found, and the reason the last game fell back from the NPU. Attach
  `/var/log/steamling-diag.txt` to a
  [new issue](https://github.com/Steamling/steamling/issues).
