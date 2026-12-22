![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Cloud gaming and the web browser

**Xbox Cloud Gaming** and **GeForce NOW** run games on their own servers and stream them to a web
browser. The handheld only shows the video and sends your buttons. You need a browser, good Wi-Fi
and an account with the service.

> [!NOTE]
> This is new on Steamling and hasn't been tried on many setups. If a step doesn't work, please
> report it.

## Browsers

| Browser | Use it for |
|---|---|
| **Firefox** (included) | Everyday browsing, in desktop mode |
| **Chromium** (install below) | Cloud gaming. Xbox Cloud Gaming only supports Chrome-style browsers, and GeForce NOW works best in them. |

Microsoft Edge and Google Chrome on Flathub are x86-only, so Chromium is the one to use.

## Install Chromium

In desktop mode, open **Konsole** and run:

```sh
flatpak install --user flathub org.chromium.Chromium
flatpak override --user --filesystem=/run/udev:ro org.chromium.Chromium
```

The first line installs Chromium (answer `y` if asked). The second lets it see the controller;
without it, games ignore your buttons.

## Add a service to your Steam library

1. In Konsole, make a launcher for the service:

   Xbox Cloud Gaming:

   ```sh
   mkdir -p ~/Cloud
   printf '#!/bin/sh\nexec flatpak run org.chromium.Chromium --kiosk https://www.xbox.com/play\n' > ~/Cloud/xbox-cloud-gaming.sh
   chmod +x ~/Cloud/xbox-cloud-gaming.sh
   ```

   GeForce NOW:

   ```sh
   mkdir -p ~/Cloud
   printf '#!/bin/sh\nexec flatpak run org.chromium.Chromium --kiosk https://play.geforcenow.com\n' > ~/Cloud/geforce-now.sh
   chmod +x ~/Cloud/geforce-now.sh
   ```

   `--kiosk` opens the page full screen, with no address bar or tabs.
2. Sign in once from desktop mode: run `~/Cloud/xbox-cloud-gaming.sh` or `~/Cloud/geforce-now.sh`
   and log in. Chromium remembers you. Close it with **Alt+F4**.
3. In game mode, open **Governor → Files → Add Non-Steam Game**, open the **Cloud** folder, pick
   the file, name it (say, *Xbox Cloud Gaming*), and leave **Launch with Proton** off. See
   [Adding non-Steam games](governor.md#adding-non-steam-games).

Start it like any game. To leave, press **Steam** and pick **Exit Game**.

## Good to know

| Topic | Details |
|---|---|
| **Wi-Fi** | Use 5 GHz and sit close to the router. A steady connection matters more than a fast one. |
| **Battery** | The browser decodes video on the CPU, so it drains faster than an emulator. |
| **Controller** | Steam presents it as an Xbox controller, so buttons match the service. Nothing responds? Check you ran the `flatpak override` line, then restart the game. |
| **GeForce NOW's app** | x86-only, so it doesn't run here. The website does the same job. |
| **Without a browser** | Greenlight plays Xbox Cloud Gaming as an app. See [Game streaming](game-streaming.md). |
