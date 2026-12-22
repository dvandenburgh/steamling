![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Streaming games from your PC, PlayStation or Xbox

Run a game on a machine you own and play it on the handheld. Steamling has an app for each:

| Stream from | App | Install | Video decoding |
| --- | --- | --- | --- |
| A gaming PC | **Moonlight** | Included, in your Steam library | Hardware |
| A PS5 or PS4 | **chiaki-ng** | One command | Hardware (VA-API) |
| An Xbox, or Xbox Cloud Gaming | **Greenlight** | Two commands | CPU |

Steam's own **Remote Play** also works, for Steam games on a PC running Steam.

> [!NOTE]
> These apps are new on Steamling and haven't been tried on many setups. If something doesn't
> work, please report it.

## Moonlight: your PC

Moonlight plays anything on your PC: Epic, Game Pass for PC, emulators or the whole desktop. The PC
needs **Sunshine**, a free program that sends the picture.

1. On the PC, install [Sunshine](https://app.lizardbyte.dev/Sunshine/), open its web page (it
   shows the address) and set a username and password.
2. On the handheld, open **Moonlight**. On the same home network, it finds the PC in a few
   seconds.
3. Select the PC. Enter the four-digit PIN it shows on the **PIN** page of Sunshine's web page.
4. Pick **Desktop**, or a game you've added in Sunshine.

To stop, press **Start + Select + L1 + R1** together.

**Recommended settings:** resolution **1080p**, **Video decoder** on **Automatic**, **60 FPS**. If
the picture breaks up, lower the bitrate a little.

## chiaki-ng: your PlayStation

chiaki-ng plays your PS5 or PS4 through Sony's Remote Play. It isn't preinstalled because it needs
a large web component to sign in to PlayStation Network.

**Install:** in desktop mode, open **Konsole** and run:

```sh
sudo pacman -S chiaki-ng
```

Enter your password (nothing shows as you type) and answer `Y`. It appears in your library.

**Set up the console:**

| Console | Remote Play | Wake from rest mode |
|---|---|---|
| PS5 | **Settings → System → Remote Play → Enable Remote Play** | **Settings → System → Power Saving → Features Available in Rest Mode**: turn on **Stay Connected to the Internet** and **Enable Turning On PS5 from Network** |
| PS4 | **Settings → Remote Play Connection Settings** | **Settings → Power Save Settings** |

**Link the handheld:**

1. Open **chiaki-ng**. It finds the console on your network.
2. Select it and sign in to PlayStation Network. chiaki-ng asks for a code.
3. On the console, open **Settings → System → Remote Play → Link Device** and enter the code it
   shows.

After that, selecting the console connects at once. In chiaki-ng's settings, set the hardware
decoder to **vaapi**: that's the handheld's video hardware, and it saves a lot of battery.

## Greenlight: your Xbox, or Xbox Cloud Gaming

Greenlight streams from your Xbox, or plays **Xbox Cloud Gaming** with Game Pass Ultimate, as an app
rather than in a browser.

**Install:** in desktop mode, open **Konsole** and run:

```sh
flatpak install --user flathub io.github.unknownskl.greenlight
flatpak override --user --filesystem=/run/udev:ro io.github.unknownskl.greenlight
```

The first line installs it (answer `y` if asked); the second lets it see the controller. It
appears in your library.

**Use:** open Greenlight and sign in with your Microsoft account. Your consoles and the cloud
library show up.

To stream from your Xbox, on the console open **Settings → Devices & connections → Remote
features**, turn on **Enable remote features**, and set the power mode to **Sleep** so it can wake
when you connect.

Greenlight decodes video on the CPU (Flathub apps can't reach the video hardware), so it uses more
battery than Moonlight or chiaki-ng.

## Game Pass and Epic

| Service | How to play on the handheld |
|---|---|
| **Game Pass** | There's no Game Pass app for Linux. Stream with Xbox Cloud Gaming (Greenlight or the [browser](cloud-gaming.md)), or stream Game Pass for PC games from your PC with Moonlight. |
| **Epic** | Use [Heroic](heroic.md). Epic's own Linux launcher isn't out yet, and will target x86 PCs first. |

## Good to know

- **Connection:** use 5 GHz Wi-Fi on the handheld and, if you can, a cable on the PC or console.
  The cable helps most.
- **Away from home:** chiaki-ng works over the internet. Moonlight does too with Sunshine's remote
  access or a VPN such as Tailscale. Expect more delay.
- **Docked:** all three apps fill the TV and work with a controller.
