![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Android apps (Waydroid)

**Waydroid** runs Android apps alongside Steamling. Each app opens full screen in desktop mode,
like any other app.

## First-time setup

Waydroid downloads its copy of Android once:

1. Switch to desktop mode (**Steam** → **Power** → **Switch to Desktop**) and open **Konsole**.
2. Run this (it asks for your password):

   ```sh
   sudo waydroid init
   ```

3. When the download finishes, open **Waydroid** from the app list. Android takes a minute or two
   to start the first time.

## Installing apps

| Way | How |
|---|---|
| **Aurora Store** (recommended) | A free app store with the same apps as Google Play, no Google sign-in needed. Download its `.apk` from [auroraoss.com](https://auroraoss.com/), install it as below, then use it like any store. |
| **An `.apk` file** | In the file manager, open it with **Open With → Install with Waydroid**. It starts Android if needed and installs the app. |
| **Google Play Store** | Needs Android with Google's apps: `sudo waydroid init -s GAPPS -f`, then a one-time [registration with Google](https://docs.waydro.id/faq/google-play-certification). |

> [!WARNING]
> `sudo waydroid init -s GAPPS -f` erases your existing Android apps and data.

> [!TIP]
> To install `.apk` files with a double-click, run this once in Konsole:
>
> ```sh
> xdg-mime default waydroid-apk-install.desktop application/vnd.android.package-archive
> ```

Every app you install gets its own entry in desktop mode's app list, however you installed it.
Waydroid's own system apps stay hidden.

## Using apps

- Apps open full screen, with Android's **back** button at the bottom.
- Swipe, or use the desktop's app switcher, to move between apps.
- Closing an app's window returns to the desktop.

## Files

Files Android apps save are in `~/.local/share/waydroid/data/media/0/`. The `.local` folder is
hidden; turn on hidden files in the file manager to see it.

> [!CAUTION]
> Running `waydroid init` again erases your Android apps and their data. Back up anything
> important inside apps first.
