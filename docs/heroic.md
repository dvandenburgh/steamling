![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Heroic Games Launcher

[Heroic](https://heroicgameslauncher.com) plays your **Epic**, **GOG** and **Amazon** games. It
comes with Steamling and is in your Steam library as **Heroic Games Launcher**, and in the app
list in desktop mode.

> [!NOTE]
> Heroic on Steamling is new and hasn't been tried with many games. If a game won't start, see
> [below](#when-a-game-wont-start), and please report it with the game's name.

## First run

1. In game mode, start **Heroic Games Launcher** from your library. The controller and touch
   screen both work.
2. Choose **Log in** in the sidebar and sign in to Epic, GOG or Amazon (or all three).
3. Pick a game and press **Install**.

To install to a microSD card, set the install folder in **Settings → General** first.

## Set up Proton (once)

Most Epic and GOG games are Windows games. Heroic runs them through Proton, and needs a build made
for ARM chips:

1. Open **Wine Manager** and pick the **Proton-CachyOS** tab.
2. Install the newest version. Heroic only lists ARM builds here, so any is right.
3. In **Settings → Game Defaults**, set **Wine Version** to it.

The Proton builds Steam already has are listed too, and work as well.

## Add a game to Steam

On the game's page in Heroic, open **⋮** and pick **Add to Steam**. Back in game mode, it has its
own tile in your library, and Governor's per-game settings work for it.

## When a game won't start

| Try | How |
|---|---|
| **Another Proton** | Install a second version in Wine Manager and switch the game to it in its settings. |
| **Turn off umu** | umu is a helper Heroic uses to start Proton. In the game's settings, tick **Disable umu**. |
| **Check the log** | The game's settings have a **Log** tab. Include it in a bug report. |
