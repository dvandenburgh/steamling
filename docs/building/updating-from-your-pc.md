![The steamling in a yellow hard hat holding a wrench, beside gears and packages](../images/headers/building.png)

# Updating a handheld from your own build

Handhelds normally update from Steamling's package repo ([Updating Steamling](../updating.md)). To
test your own build on a handheld before publishing, your PC shares the packages it built over your
home network, and the handheld installs them in place of the repo's. Nothing is wiped, and it takes
a few minutes.

> [!TIP]
> For a single package, copying it over and installing it with `pacman -U` is quicker. See
> [Building just a package](advanced.md#building-just-a-package).

| Requirement | Details |
|---|---|
| **Your build PC** | On the same network as the handheld |
| **SSH on the handheld** | Build with `--ssh`, or turn on **Allow SSH Logins** in **Governor → Files** |
| **The handheld** | Already running Steamling |

The examples use the RP6 (chip family `sm8550`) and a build PC at `192.168.1.50`. On the PC,
`ls build/localrepo` shows the family folder, and `ip -4 addr` (`ipconfig` on Windows) shows the
address.

## 1. Build the packages

On the PC, in your Steamling folder:

```sh
./build.sh --update
```

It builds only what changed (the kernel too, if it changed) and makes no image. Check the end of
the output: a package that failed to build stays at its old version on the handheld.

## 2. Share them on your network

On the PC:

```sh
cd build/localrepo
python3 -m http.server 8080
```

Leave it running until the handheld has updated.

**Building in WSL?** The handheld can't see WSL directly. With the server running, forward the port
from an **admin PowerShell**:

```powershell
$wslip = (wsl hostname -I).Trim().Split(' ')[0]
netsh interface portproxy delete v4tov4 listenaddress=0.0.0.0 listenport=8080 2>$null
netsh interface portproxy add v4tov4 listenaddress=0.0.0.0 listenport=8080 connectaddress=$wslip connectport=8080
New-NetFirewallRule -DisplayName "Steamling packages" -Direction Inbound -Protocol TCP -LocalPort 8080 -Action Allow
```

The firewall rule is needed once. WSL's address changes on restart, so run the first three lines
again after a reboot. On the handheld, use the Windows PC's address.

## 3. Point the handheld at your PC (once)

Log in with `ssh deck@steamling` and run, with your PC's address on the first line:

```sh
PC=192.168.1.50
FAMILY=sm8550
sudo awk -v pc="$PC" -v fam="$FAMILY" '
  /^\[/ { drop = ($0 == "[steamling]" || $0 == "[steamling-shared]") }
  !done && /^\[/ && !drop && $0 != "[options]" {
    print "[steamling]\nSigLevel = Never\nServer = http://" pc ":8080/" fam "\n"
    print "[steamling-shared]\nSigLevel = Never\nServer = http://" pc ":8080/shared\n"
    done = 1
  }
  !drop { print }' /etc/pacman.conf > /tmp/pacman.conf && sudo cp /tmp/pacman.conf /etc/pacman.conf
sudo sed -i '/^IgnorePkg/d' /etc/pacman.conf
```

The first command puts your PC in place of the package repo, first in pacman's list, so Steamling's
own packages come from your build. The second drops a hold that images built from live Arch Linux
ARM carry; with your PC first, it's not needed.

Check the handheld reaches the PC; both lines should say `200 OK`:

```sh
curl -sI http://192.168.1.50:8080/sm8550/steamling.db | head -1
curl -sI http://192.168.1.50:8080/shared/steamling-shared.db | head -1
```

## 4. Update

```sh
sudo pacman -Syu
sudo reboot
```

- Answer `Y`, including to replacing packages.
- If asked which package should provide something (once after a `--cores` build), press Enter:
  the first answer is your build's.
- A [snapshot](../snapshots.md) is taken first; `sudo steamling-rollback` undoes the update.
- A rebuilt kernel gets its boot image redone during the update.

## Next time

Repeat steps 1, 2 and 4. The handheld remembers your PC.

On a handheld built from live Arch Linux ARM, `pacman -Syu` also brings Arch's updates since. The
build refuses packages that don't fit together, but if an update misbehaves, roll it back.

## Going back to the package repo

Over SSH:

```sh
sudo steamling-base repo
sudo pacman -Syu
```

The first command swaps your PC's sections for the repo's and trusts the repo's signing key. You can
stop the server afterwards. Packages from your build that are newer than the repo's stay until the
repo has something newer.

## Switching an older handheld to the package repo

A handheld from a build made before the package repo existed (November 2026) doesn't know the repo.
Update it from your PC once, as above, to get a `steamling-base` that does, then run the two
commands in [Going back to the package repo](#going-back-to-the-package-repo).
