![The steamling pointing up at open desktop windows and a mouse pointer](images/headers/apps.png)

# Android apps (Waydroid)

Steamling can run Android apps through **Waydroid**, which runs a copy of Android alongside
Steamling. Each app opens full screen in desktop mode, so it feels much like any other app.

## First-time setup

The first time, Waydroid needs to download its copy of Android. Switch to desktop mode (press the
**Steam** button, then **Power → Switch to Desktop**), open the **Konsole** app, type this and
press Enter (it asks for your password):

```bash
sudo waydroid init
```

It takes a while to download. When it's done, open **Waydroid** from the app list. Android takes
a minute or two to start the first time.

## Installing apps

You have two easy options:

**Aurora Store (recommended).** Aurora is a free app store that gets its apps from Google Play, so
you can find and install the same apps as on the Play Store, without signing in to Google.
Download Aurora's `.apk` file (the file Android apps come in) once from
[auroraoss.com](https://auroraoss.com/), install it the way the next option describes, then use
it like any app store.

**Install an `.apk` file yourself.** Download the app's `.apk` file, then in the file manager open
it with **Open With → Install with Waydroid**. It installs the app (starting Android first if it
isn't running) and adds it to your app list.

> To install `.apk` files with a simple double-click instead, run this once in Konsole:
> ```bash
> xdg-mime default waydroid-apk-install.desktop application/vnd.android.package-archive
> ```

## Google Play Store (optional)

Aurora gets you the same apps more simply, but Google's own Play Store works too. It needs a
version of Android with Google's apps in it (`sudo waydroid init -s GAPPS -f`, which **erases your
existing Android apps and data**), and you have to register the handheld with Google once: follow
Waydroid's [Google Play certification guide](https://docs.waydro.id/faq/google-play-certification).

## App shortcuts appear automatically

Every app you install, however you install it, automatically gets its own entry in desktop mode's
app list. Launch an Android
app from there just like any other app, and it opens in its own window. Waydroid's built-in
system apps stay hidden so they do not clutter your app list. No manual shortcut setup needed.

## Using apps

- Apps open full screen, with an Android **back** button at the bottom.
- Swipe, or use the desktop's app switcher, to move between apps.
- Closing an app window returns you to the desktop.

## Files and storage

- Files an Android app downloads (what Android calls its internal storage) are in your home
  folder under `.local/share/waydroid/data/media/0/`. The `.local` folder is hidden: turn on
  showing hidden files in the file manager to see it.
- Your Android apps and data stay put normally, but **running `waydroid init` again erases them**,
  so back up anything important inside apps first.
