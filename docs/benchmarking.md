![The steamling in profile holding a stopwatch, beside a bar chart and a handheld](images/headers/benchmarking.png)

# Measuring changes

`steamling-bench` takes the same few measurements on the handheld before and after a change: a
new kernel, a different setting, a new build. That way you can tell whether a change helped from
numbers, not from how it feels on one evening. You don't need it to play: it's for testing
changes and reporting problems. It's already installed. You type its commands in a terminal: the
**Konsole** app in desktop mode, or [SSH](governor.md#remote-access) from a PC. Copy each command
below, paste it in, and press Enter (`sudo` ones ask for your password).

Every run saves one small text file in `~/steamling-bench/`. Each file starts with what was
running at the time (the Steamling version, the kernel, the graphics driver and so on), so you can
always tell two runs apart later.

## The tests

| Command | What it measures | How long |
|---|---|---|
| `steamling-bench boot` | How long the last boot took, from power on to game mode | Instant |
| `sudo steamling-bench sleep 30` | Battery drain while asleep, and what woke the handheld | 30 minutes |
| `steamling-bench load 10` | CPU and GPU clocks, temperatures, battery power and fan while you play | 10 minutes |
| `sudo steamling-bench input 10` | How often the controller reports, and how evenly | 10 seconds |
| `steamling-bench frames` | Frame times from a MangoHud log | Instant |
| `steamling-bench video` | Whether the video decoder chip works, and how much CPU it saves | About a minute |
| `steamling-bench info` | Just the header: what is running right now | Instant |

### Boot

Run it any time after the handheld has started. It reads this boot's log, so it only knows about
the most recent boot. You get systemd's own startup times, then each step of game mode starting,
timed twice: in seconds since the handheld was switched on, and in seconds since game mode's
launcher began. The last step, "Steam window mapped", is when Steam is on screen. In desktop mode
there are no game mode steps to show, and it says so.

### Sleep

Unplug the charger first: a charging battery says nothing about drain. Then:

```bash
sudo steamling-bench sleep 30
```

The handheld goes to sleep straight away and wakes itself after 30 minutes. If it can't wake
itself, it says so and waits for you instead. Add `--manual` to use the power button from the
start: it then waits for you to sleep and wake the handheld yourself.

You get the drain in percent per hour and, where the battery reports it, in milliwatts. You also
get what share of the time it actually spent asleep, and which wakeup sources fired. A long list
of wakeups, or a low asleep share, is where to look when battery life asleep is poor. The battery
percentage moves in whole steps, so sleep for at least 30 minutes; longer gives a better number.

### Load

Start the command, then start your game, and play normally:

```bash
steamling-bench load 10
```

Every second it records each CPU cluster's clock, the GPU clock, the temperatures, the fan speed
and how much power the battery is giving. At the end you get averages and peaks, plus how much of
the time the GPU spent at its top clock. A `.csv` file with every sample sits next to the result,
which any spreadsheet can chart. Ctrl-C stops it early.

Use the same game, the same scene and the same settings every time you compare. Two different
games say nothing about a kernel.

### Input

```bash
sudo steamling-bench input 10
```

Move both sticks in circles for the whole 10 seconds. It reports how many times a second the
controller sends an update and how even the gaps between updates are. The RP6's controller should
show close to 250 Hz with a tight spread. It picks the first controller nothing else holds
exclusively: InputPlumber takes the built-in pad and passes it on to Steam as another one, and
that one is what gets measured. To measure a particular device, name it, for example
`sudo steamling-bench input 10 "X-Box"`.

This measures the time between the controller's own reports, not the whole delay from your thumb
to the screen. That needs a camera.

### Frames

MangoHud can write a log of every frame's time, and `steamling-bench frames` turns that log into
average fps, 1% and 0.1% lows, the spread of frame times and a count of stutters.

To record one, open the game's **Properties** in Steam and set its **Launch Options** to:

```
MANGOHUD_CONFIG=no_display,autostart_log=5,log_duration=60,output_folder=/home/deck/steamling-bench/mangohud mangohud %command%
```

Start the game. Five seconds in, it records the next 60 seconds, without showing anything extra
on screen. Then run `steamling-bench frames`, which reads the newest log. Remove the launch options
again when you're done.

### Video

The SoC has a video decoder chip that plays H.264, HEVC and VP9 video without loading the CPU.
Apps reach it in one of two ways: straight through FFmpeg, as Moonlight does for streaming games
from your PC, or through VA-API, the usual Linux route that Firefox, mpv and GStreamer apps take.
`steamling-bench video` makes a 10 second 1080p60 test clip and decodes it on the CPU, on the chip
directly, and on the chip through VA-API, and shows the speed and CPU use of each. Both chip
lines should use far less CPU than the software one. If a line says `failed`, or `ffmpeg hardware
decoders` or `VA-API driver` says `none`, that way to the chip isn't working on your handheld, and
the output is useful in a bug report.

## Comparing two runs

```bash
steamling-bench list
steamling-bench compare 20261103-101500-load.txt 20261104-093000-load.txt
```

The two runs are printed side by side, with the change in percent next to each number that moved.

A sensible routine for a new kernel or setting:

1. Run the tests on the old one.
2. Install the change and reboot.
3. Run exactly the same tests again.
4. Compare.

Run each test twice. If the two runs on the same setup differ by about as much as the change
does, the change made no difference you can measure.

## Every session, without asking

`steamling-bench` measures when you ask it to. The handheld also keeps a quieter record all the
time: every 10 seconds it notes the battery draw, the hottest CPU and GPU temperatures, the CPU
and GPU clocks, and which program was busiest. That's for the question that comes up after the
fact: "it ran hot tonight, was that new?" To see the last week's play sessions on battery:

```bash
steamling-power-report
steamling-power-report 30    # the last 30 days
```

The output looks like this (two evenings of the same game on two kernels):

```
session                  length  game            kernel      median   busy  cpu avg/peak  gpu avg  top core
Mon 11-23 21:04            48m  eden            7.3.6         6.4W   8.8W       63/68C      55C       61%
Tue 11-24 21:10            52m  eden            7.3.5         5.1W   6.6W       58/63C      54C       33%
```

A session is a stretch on battery of at least five minutes, named after the program that used the
most CPU in it. `median` is the typical draw and `busy` the draw in its busiest tenth. `top core`
is how much of the time the fastest CPU cluster sat at its top clock. The kernel comes from the
boot the session was in, so a kernel update shows up as a change in that column. Sessions are
kept for 30 days in `/var/log/steamling/power/`, which a [rollback](snapshots.md) leaves alone.

Compare the same game in the same place, as with `steamling-bench`. A quiet menu and a busy town
in one game are as different as two games.

## Trying lazy preemption

The kernel can be told at boot, or while running, how readily it interrupts a running task for a
more urgent one. `full`, the default, is the most responsive. `lazy` interrupts less often, which
can smooth frame times. To try it until the next reboot:

```bash
echo lazy | sudo tee /sys/kernel/debug/sched/preempt
```

Then run the load and frames tests, put it back with `echo full | sudo tee
/sys/kernel/debug/sched/preempt`, and run them again. `steamling-bench info` shows the model in
use, so every result records which one it was measured with.

## Trying 64 KB pages

Steamling has the kernel back memory with 64 KB blocks wherever it can, instead of only 4 KB
pages. The processor then needs far fewer lookups to find its way around a big game's memory,
which tends to help emulators and Windows games most. You can check whether it helps on your
handheld. To turn it off until the next reboot:

```bash
echo never | sudo tee /sys/kernel/mm/transparent_hugepage/hugepages-64kB/enabled
```

Run the load and frames tests, put it back with `echo always | sudo tee
/sys/kernel/mm/transparent_hugepage/hugepages-64kB/enabled`, and run them again. Memory a game
already has keeps the size it got, so restart the game after each switch.

## Trying another disk scheduler

The disk scheduler decides which reads and writes the storage gets to first. Steamling uses
mq-deadline on the built-in storage and the microSD card, which puts reads ahead of writes that
can wait, and reads 256 KB ahead instead of the kernel's 128 KB. ADIOS, the adaptive scheduler
CachyOS uses, is built in too. `steamling-storage` shows what each disk is using and switches it
straight away, no reboot needed:

```bash
steamling-storage                         # what each disk uses now
sudo steamling-storage scheduler adios    # or mq-deadline, kyber, bfq, none
sudo steamling-storage readahead 128      # the kernel's own readahead
sudo steamling-storage reset              # back to Steamling's defaults
```

Your choice is kept across reboots. Readahead shows up in loading times: time a game from launch
to its main menu, or a save loading, a few times with each setting. For the scheduler, the case
it's meant for is a game running while Steam downloads: start a big download, then run the frames
test with each scheduler and compare the stutter.
