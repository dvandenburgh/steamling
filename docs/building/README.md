![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Building Steamling

From nothing to a Steamling SD card image. You don't need to know Linux: copy each command, paste
it into the terminal, press Enter, and wait for it to finish before the next.

> [!TIP]
> **Only want to install Steamling?** You don't need to build. Download the ready-made image from
> the [README](../../README.md#download) and follow the [install guide](../install.md). Building is
> for changing Steamling yourself.

Already know your way around? [advanced.md](advanced.md) has every option and target.

## Requirements

| Requirement | Details |
|---|---|
| **PC** | Linux, or Windows 10/11 (Linux runs inside it). Any modern 64-bit PC. |
| **Memory** | 16 GB is comfortable; 8 GB works, slower. |
| **Disk space** | About 100 GB free |
| **Internet** | The build downloads a few gigabytes. |
| **Time** | A few hours the first time, mostly the kernel; published parts are downloaded rather than built. Later builds only redo what changed. |
| **microSD card** | 128 GB or larger is best, and a way to plug it into the PC |

## 1. Open a Linux terminal

**On Linux:** open your terminal. Ubuntu, Debian, Fedora, Arch and their relatives all work.

**On Windows:**

1. Click Start, type **PowerShell**, right-click it and choose **Run as administrator**.
2. Run:

   ```powershell
   wsl --install -d Ubuntu-24.04
   ```

3. Restart the PC if asked.
4. Open **Ubuntu 24.04** from the Start menu and pick a username and password. Nothing shows while
   you type a password; that's normal.

Everything from here happens in that Ubuntu window. [wsl.md](wsl.md) has more on the Windows side.

## 2. Install git

| Distro | Command |
|---|---|
| Ubuntu, Debian (and Windows from step 1) | `sudo apt update && sudo apt install -y git` |
| Fedora | `sudo dnf install -y git` |
| Arch | `sudo pacman -S --needed git` |

## 3. Download Steamling

```sh
cd ~
git clone https://github.com/Steamling/steamling
cd steamling
```

> [!IMPORTANT]
> On Windows, do this in the Ubuntu window, in your Linux home folder. Building from `C:` doesn't
> work.

## 4. Build

```sh
./build.sh
```

- It asks for your password once, and installs the tools it needs the first time.
- The bottom line shows what it's doing and roughly how long is left. The first estimate is a
  guess.
- Lots of text scrolls past. Only a red **error** line means trouble.

Interrupted (window closed, PC restarted)? Run the same command again; it picks up where it left
off:

```sh
cd ~/steamling
./build.sh
```

### Wi-Fi in the image (recommended)

Steam needs the internet to sign in. Give the build your Wi-Fi and the handheld joins it on its
first start:

```sh
./build.sh --wifi "YourNetworkName" --wifi-psk "YourPassword" --wifi-country US
```

Use your own two-letter country code (US, GB, DE…); 5 GHz networks need it. Add `--ssh` to turn
on SSH in the image. Without these, you pick a network during Steam's first-run setup.

The Retroid Pocket Nova uses the same image, so this build covers it too (it's in testing; see
[Supported devices](../devices.md)).

## 5. Find your image

```
~/steamling/build/image/sm8550/steamling-sm8550-sd.img
```

On Windows, copy it to your Downloads folder (replace `YOURNAME` with your Windows username):

```sh
cp ~/steamling/build/image/sm8550/steamling-sm8550-sd.img /mnt/c/Users/YOURNAME/Downloads/
```

## 6. Write it to the card

1. Install [balenaEtcher](https://etcher.balena.io/) and put the microSD card in your PC.
2. In balenaEtcher, choose **Flash from file** → `steamling-sm8550-sd.img`, select the SD card as
   the target, and click **Flash**.

> [!CAUTION]
> Everything on the target is erased. Double-check you picked the SD card.

Then follow the [install guide](../install.md).

## Good to know

| Topic | Details |
|---|---|
| **Default password** | `root` and `deck` both use `root`. Change them after the first start (see the install guide). |
| **All options** | `./build.sh --help`, or [advanced.md](advanced.md) |
| **Update your copy** | `cd ~/steamling && git pull && ./build.sh` |

## Something went wrong?

1. Look up the error in [troubleshooting.md](troubleshooting.md).
2. A random "Killed" error means it ran out of memory. On Windows,
   [wsl.md](wsl.md#2-give-wsl-enough-memory-and-disk) shows how to give Ubuntu more.
3. Still stuck? Open an [issue](https://github.com/Steamling/steamling/issues) with the last 30 or
   so lines from the terminal and what kind of PC you use.

## More build guides

| Guide | Covers |
|---|---|
| [advanced.md](advanced.md) | How the build works, every option, building single packages |
| [linux-host.md](linux-host.md) | Setting up a Linux build machine by hand |
| [wsl.md](wsl.md) | Windows and WSL2 in depth |
| [troubleshooting.md](troubleshooting.md) | Common errors and what they mean |
| [own-base.md](own-base.md) | Building from live Arch Linux ARM, and hosting your own frozen base |
| [publishing.md](publishing.md) | Releasing packages and SD images |
| [updating-from-your-pc.md](updating-from-your-pc.md) | Putting your build on a handheld without a new card |
