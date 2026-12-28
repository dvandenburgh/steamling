![The steamling holding a gamepad beside its menu](images/headers/governor.png)

# Heavy PC games

Can a handheld run a big PC game? Often yes, with the graphics turned down, at about 30 fps. This
guide says what to change, what to expect, and which games can't work.

## What to change, in order

| Step | Where | Why |
|---|---|---|
| **1. Draw fewer pixels** | If the game has DLSS, FSR 2 or newer, or XeSS: turn that on in the game's menu and pick **Performance**. [NeuralScale](governor.md#neuralscale) does the rest. If not: **Game Resolution** to **1280x720** in Governor's [This Game](governor.md#this-game) tab. | It helps every game more than anything else. |
| **2. Turn the game down** | The game's own menu: everything on **Low**, ray tracing off, crowds and foliage as low as they go. | Crowds and foliage also cost the CPU, which already has to translate the game's PC code. |
| **3. Go below Low** | **Lower Graphics** in the This Game tab. | Goes below the game's menu: coarser textures in every game, a smaller picture in those with an upscaler, and most of all in Unreal Engine games. |
| **4. Cap it at 30 fps** | Steam's quick access menu, **Performance**. | A steady 30 feels better than 25 to 45, and keeps the handheld cooler. |
| **5. Fast preset** | **FEX Preset** in the This Game tab, on **Fast**. | More speed in games the CPU holds back. Go back to **Default** if the game crashes or acts odd. |

Install heavy games on the handheld's own storage if they fit. A slow microSD card makes them
stutter, however low the graphics are.

## Games people ask about

These numbers come from people playing on Android handhelds with the same chip (Snapdragon 8 Gen 2),
collected by [GameNative](https://gamenative.app/will-it-run/gpu/adreno-740/) up to December 2026.
"Works for" is the share of sessions that ran for over a minute at 15 fps or more, so it's a low bar.
Steamling can do better or worse.

| Game | Works for | Typical fps | What to set |
|---|---|---|---|
| **Dark Souls: Remastered** | 88% | 57 | Nothing |
| **Dark Souls III** | 83% | 31 | 1280x720, Low |
| **Cyberpunk 2077** | 84% | 34 | NeuralScale (DLSS), Low, Crowd Density Low |
| **Red Dead Redemption 2** | 59% | 39 | Everything on the lowest, water physics too. NeuralScale's [Unlock DLSS](governor.md#one-game) can add DLSS. Fails for many. |
| **Clair Obscur: Expedition 33** | 58% | 24 | Lower Graphics **Lowest**, NeuralScale, Low. Fails for many. |
| **Elden Ring** | No data | 15 to 32 | 1280x720, everything Low, ray tracing off. It has no upscaler. |
| **Final Fantasy VII Remake** | No data | No data | 1280x720, everything Low, and [the mod below](#final-fantasy-vii-remake). Runs well on a chip two generations newer. |
| **Death Stranding** | No data | No data | NeuralScale (DLSS), Low |

Elden Ring's low number is from a review of the RP6, its high one from handhelds with a chip two
generations newer.

Tried one on Steamling? Tell us how it went in an issue, with your settings. Good ones can become
[suggested settings](governor.md#suggested-settings) for everyone.

### Final Fantasy VII Remake

The game ignores the file **Lower Graphics** writes to, until a small mod lets it read it:

1. Start the game once and quit.
2. Download [FFVIIHook](https://www.nexusmods.com/finalfantasy7remake/mods/74) and put its
   `xinput1_3.dll` in the game's `End/Binaries/Win64` folder, next to `ff7remake_.exe`.
3. Turn on **Lower Graphics**. Steamling loads the mod by itself.

The game is close to 100 GB, so make sure it fits first.

## Games that refuse to start

Some games look at the handheld first and say no, though they would run. Steamling takes care of the
ones below by itself, whichever Proton you use:

| Game | What it does here | With Steamling |
|---|---|---|
| **Hades II**, **Final Fantasy Tactics: The Ivalice Chronicles**, **The Witcher 3** (DirectX 12), **Final Fantasy VII Rebirth** | Says the graphics card isn't good enough | Starts. Rebirth is still very heavy. |
| **Elden Ring**, **Armored Core VI** and others with Easy Anti-Cheat | The anti-cheat has no version for ARM, so it stops with "Failed to load the anti-cheat module" | Starts without it, for playing **offline**. Playing online doesn't work. |
| **Borderlands 2**, **Borderlands: The Pre-Sequel** | Stuck in 2K's launcher | Starts the game itself |

Another game says that your graphics card or DirectX 12 isn't supported? Open it in Governor's
[This Game](governor.md#this-game) tab, put this in **Environment Variables** and start it again:

```
VKD3D_FEATURE_LEVEL=12_0
```

If that doesn't do it, try `12_2` instead of `12_0`. If it works, tell us in an issue, so it can be
done for everyone. If the game crashes with it, take it out again.

Does one of these games act up since? `STEAMLING_GAME_FIXES=0` in the same place turns all of this
off for it.

## Games that can't run

No setting helps when a game needs something the handheld doesn't have:

| It needs | For example |
|---|---|
| **Ray tracing, always on** | Indiana Jones and the Great Circle, DOOM: The Dark Ages |
| **Anti-cheat, to play online** | Fortnite, Valorant, most big online shooters |

A game made for the newest consoles alone often needs more CPU than there is, even when it starts.
[Streaming it](game-streaming.md) from a PC or console, or from the [cloud](cloud-gaming.md), works
better.

## What about a real console port?

A port to a weaker console is the same game with smaller textures, simpler models and rewritten
parts, made by people who have its source code. Settings can do the first half of that, not the
second. That's why a game that's far too heavy stays too heavy, and why games that also came out on
an older console tend to do best here.
