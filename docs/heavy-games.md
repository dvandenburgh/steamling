![The steamling holding a gamepad beside its menu](images/headers/governor.png)

# Heavy PC games

Big PC games ask a lot of a handheld. This guide says what to turn down, and in which order.

How a game runs, or whether it runs, differs from game to game and can change with an update.
Nothing here says that a certain game will work.

## What to change, in order

| Step | Where | Why |
|---|---|---|
| **1. Draw fewer pixels** | If the game has DLSS, FSR 2 or newer, or XeSS: turn that on in the game's menu and pick **Performance**. [NeuralScale](governor.md#neuralscale) does the rest. If not: **Game Resolution** to **1280x720** in Governor's [This Game](governor.md#this-game) tab. | The graphics chip has less than half as much to draw. |
| **2. Turn the game down** | The game's own menu: everything on **Low**, ray tracing off, crowds and foliage as low as they go. | Crowds and foliage also cost the CPU, which already has to translate the game's PC code. |
| **3. Go below Low** | **Lower Graphics** in the This Game tab. | Goes below the game's menu: coarser textures in any Windows game, a smaller picture in those with an upscaler, and most of all in Unreal Engine games. |
| **4. Cap the frame rate** | Steam's quick access menu, **Performance**. | A steady frame rate feels better than one that jumps up and down, and keeps the handheld cooler. |
| **5. Fast preset** | **FEX Preset** in the This Game tab, on **Fast**. | Less work for the CPU. Go back to **Default** if the game crashes or acts odd. |

Install heavy games on the handheld's own storage if they fit. A slow microSD card can make them
stutter, however low the graphics are.

Found settings that suit a game? Share them in an issue. Good ones can become
[suggested settings](governor.md#suggested-settings) for everyone.

## When a game says no to the graphics card

Some games check the graphics card before they start, and stop when it isn't one they know. If a game
says that your graphics card or DirectX 12 isn't supported, open it in Governor's
[This Game](governor.md#this-game) tab, put this in **Environment Variables** and start it again:

```
VKD3D_FEATURE_LEVEL=12_0
```

If that doesn't do it, try `12_2` instead of `12_0`. This only gets a game past its own check. It may
still not run, and if it crashes, take the line out again.

For some games Steamling does this, and a few steps like it, by itself. To turn that off for a game,
put `STEAMLING_GAME_FIXES=0` in the same place.

## What the handheld doesn't have

No setting helps when a game needs one of these:

| It needs | What that means here |
|---|---|
| **Ray tracing, always on** | The graphics chip is far too slow at it. |
| **Anti-cheat, to play online** | Easy Anti-Cheat and BattlEye don't come in a version for Proton on ARM. Steamling always starts a game without Easy Anti-Cheat, so you can play it offline if the game allows that. `STEAMLING_GAME_FIXES=0`, as above, gives the game its own launcher back. |

[Streaming](game-streaming.md) from a PC or console, or from the [cloud](cloud-gaming.md), is another
way to play such a game.
