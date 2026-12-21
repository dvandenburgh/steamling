![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Streaming games from your PC, PlayStation or Xbox

Game streaming runs a game on a machine you already own and sends the picture to the handheld,
so you can play big PC or console games from the couch or in bed. Steamling has an app for each
kind of machine:

| Streaming from | App | Comes with Steamling? |
| --- | --- | --- |
| A gaming PC | **Moonlight** | Yes, it's in your Steam library |
| A PS5 or PS4 | **chiaki-ng** | One command to install |
| An Xbox console, or Xbox Cloud Gaming | **Greenlight** | Two commands to install |

Steam's own **Remote Play** still works too, for games in your Steam library on a PC with Steam
running.

> [!NOTE]
> These apps are new on Steamling and haven't been tried on many setups yet. If something
> doesn't work for you, a bug report helps.

## Moonlight: games from your PC

Moonlight plays anything on your PC, not just Steam games: Epic, Game Pass for PC, emulators, or
the whole desktop. Your PC needs a free program called **Sunshine** that sends the picture.

1. On your PC, install Sunshine from [its download page](https://app.lizardbyte.dev/Sunshine/)
   and open its web page (it shows you the address when it starts). Pick a username and password.
2. On the handheld, open **Moonlight** from your library. Make sure both are on the same home
   network. Moonlight finds the PC on its own after a few seconds.
3. Select the PC. Moonlight shows a four-digit PIN. Type it into the **PIN** page of Sunshine's
   web page on your PC.
4. Pick **Desktop**, or a game you've added in Sunshine, and you're playing.

To stop, press **Start + Select + L1 + R1** together. That takes you back to Moonlight's list.

On the handheld, Moonlight decodes the video with the Snapdragon's video hardware, so streaming
costs little battery and adds little delay. In Moonlight's **Settings**, set the resolution to
**1080p**, leave **Video decoder** on **Automatic**, and pick **60 FPS** to start with. If the
picture breaks up, lower the bitrate a little.

## chiaki-ng: games from your PlayStation

chiaki-ng plays your PS5 or PS4 on the handheld through Sony's Remote Play. It doesn't come
installed, because it needs a large web component for signing in to PlayStation Network.

### Installing it

Switch to desktop mode (press the **Steam** button, then **Power → Switch to Desktop**), open the
**Konsole** app and type:

```bash
sudo pacman -S chiaki-ng
```

Type your password when it asks (nothing shows while you type, that's normal) and answer `Y`.
When you switch back to game mode, **chiaki-ng** is in your library.

### Setting up your console

On the PS5, open **Settings → System → Remote Play** and turn on **Enable Remote Play**. To wake
the console from rest mode, also turn on **Stay Connected to the Internet** and **Enable Turning
On PS5 from Network** under **Settings → System → Power Saving → Features Available in Rest
Mode**. The PS4 has the same options under **Settings → Remote Play Connection Settings** and
**Settings → Power Save Settings**.

### Linking the handheld

1. Open **chiaki-ng** on the handheld. It finds the console on your home network.
2. Select it, sign in with your PlayStation Network account when asked, and chiaki-ng then asks
   for a code.
3. On the console, open **Settings → System → Remote Play → Link Device** and type the code it
   shows into chiaki-ng.

After that, selecting the console connects straight away. In chiaki-ng's settings, set the
hardware decoder to **vaapi** if it isn't using it already: that's the handheld's video hardware,
and it saves a lot of battery.

## Greenlight: your Xbox, or Xbox Cloud Gaming

Greenlight streams from your own Xbox console, or plays **Xbox Cloud Gaming** with a Game Pass
Ultimate subscription. It's an app made for the job, with no browser around it.

### Installing it

In desktop mode, open **Konsole** and type these two lines, pressing Enter after each:

```bash
flatpak install --user flathub io.github.unknownskl.greenlight
flatpak override --user --filesystem=/run/udev:ro io.github.unknownskl.greenlight
```

The first installs Greenlight (answer `y` if it asks anything). The second lets it see the
controller. When you switch back to game mode, **Greenlight** is in your library.

### Using it

Open Greenlight and sign in with your Microsoft account. Your consoles and the cloud library
both show up there.

To stream from your Xbox, turn on remote play on the console first: **Settings → Devices &
connections → Remote features**, then **Enable remote features**, and set the power mode to
**Sleep** so it can wake up when you connect.

Greenlight decodes the video on the CPU, because apps from Flathub can't reach the handheld's
video hardware. It works fine, it just uses more battery than Moonlight or chiaki-ng.

## What about Xbox Game Pass and the Epic launcher?

- **Game Pass games can only be streamed.** Microsoft has no Game Pass app for Linux, so the way
  to play them on the handheld is Xbox Cloud Gaming, through Greenlight or the browser (see
  [Cloud gaming](cloud-gaming.md)), or Game Pass for PC games streamed from your own PC with
  Moonlight.
- **Epic games** already work through [Heroic](heroic.md). Epic's own Linux launcher hasn't come
  out yet, and when it does it will be for x86 PCs first.

## Good to know

- **Use 5 GHz Wi-Fi on the handheld, and a cable on the PC or console** if you can. Streaming
  wants a steady connection, and the machine you stream from being on a cable helps the most.
- **Playing away from home** works with chiaki-ng over the internet, and with Moonlight if you
  set up remote access in Sunshine (or a VPN such as Tailscale). Expect more delay than at home.
- **In the dock**, all three apps fill the TV and keep working with the controller, so a docked
  handheld makes a decent streaming box.
