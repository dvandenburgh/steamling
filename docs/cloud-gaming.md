![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Cloud gaming and the web browser

Cloud gaming services run the game on their own computers and stream the picture to you, so the
handheld only has to show a video and send your button presses. **Xbox Cloud Gaming** and
**GeForce NOW** both work this way in a web browser. All you need is the browser, a good Wi-Fi
connection and an account with the service.

> [!NOTE]
> This is new on Steamling and hasn't been tried on many setups yet. If a step doesn't work for
> you, a bug report helps.

## The browser that comes with Steamling

Steamling comes with **Firefox**. Find it in the app list in desktop mode (press the **Steam**
button, then **Power → Switch to Desktop**). It's fine for everyday browsing.

For cloud gaming, **Chromium** is the better pick: Xbox Cloud Gaming only supports Chrome-style
browsers, and GeForce NOW works best in them.

## Installing Chromium

In desktop mode, open the **Konsole** app and type these two lines, pressing Enter after each:

```bash
flatpak install --user flathub org.chromium.Chromium
flatpak override --user --filesystem=/run/udev:ro org.chromium.Chromium
```

The first installs Chromium (answer `y` if it asks anything). The second lets Chromium see the
controller; without it, cloud games don't notice your button presses.

## Playing from game mode

To start a cloud service straight from your Steam library, make a small file that opens it, then
add that file as a non-Steam game.

1. Still in Konsole, type this for Xbox Cloud Gaming:

   ```bash
   mkdir -p ~/Cloud
   printf '#!/bin/sh\nexec flatpak run org.chromium.Chromium --kiosk https://www.xbox.com/play\n' > ~/Cloud/xbox-cloud-gaming.sh
   chmod +x ~/Cloud/xbox-cloud-gaming.sh
   ```

   and this for GeForce NOW:

   ```bash
   mkdir -p ~/Cloud
   printf '#!/bin/sh\nexec flatpak run org.chromium.Chromium --kiosk https://play.geforcenow.com\n' > ~/Cloud/geforce-now.sh
   chmod +x ~/Cloud/geforce-now.sh
   ```

   `--kiosk` opens the page full screen, with no address bar or tabs.
2. Sign in once while you're still in desktop mode: run the file you made (type
   `~/Cloud/xbox-cloud-gaming.sh` or `~/Cloud/geforce-now.sh` in Konsole) and log in to your
   account. Chromium remembers you after that. Close it with **Alt+F4** (on the on-screen
   keyboard, or a real one).
3. Go back to game mode and add the file with Governor:
   **Files → Add Non-Steam Game**, open the **Cloud** folder, pick the file, give it a name like
   *Xbox Cloud Gaming*, and leave **Launch with Proton** off.
   [Adding non-Steam games](governor.md#adding-non-steam-games) has the details.

It's now in your library. Start it like any game; to leave, press the **Steam** button and pick
**Exit Game**.

## Good to know

- **Use 5 GHz Wi-Fi.** Cloud gaming wants a steady connection more than a fast one, and sitting
  close to the router helps more than anything else.
- **It uses more battery than you might expect.** The browser decodes the video on the CPU, so a
  long session drains the battery faster than playing an emulator.
- **The controller.** Steam passes your controls to the browser as an Xbox controller, so the
  buttons match what the service shows. If nothing responds, check you ran the `flatpak override`
  line above, then restart the game.
- **GeForce NOW's own Linux app** doesn't run on Steamling: it's made for x86 PCs like the Steam
  Deck, and the handheld has an ARM chip. The website does the same job.
- **Other Chrome-style browsers** from Flathub (Microsoft Edge, Google Chrome) are only made for
  x86 PCs, so Chromium is the one to use.
- **There's an app for Xbox Cloud Gaming too.** Greenlight plays it without a browser, and
  also streams from your own Xbox. [Game streaming](game-streaming.md) has the steps, along with
  Moonlight for your PC and chiaki-ng for your PlayStation.
