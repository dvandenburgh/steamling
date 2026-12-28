![The steamling in profile holding a stopwatch, beside a bar chart and a handheld](images/headers/benchmarking.png)

# Measuring changes

`steamling-bench` takes the same measurements before and after a change (a new kernel, a setting,
a new build), so you can judge it by numbers rather than feel. It's for testing and bug reports,
not for playing.

It's preinstalled. Run its commands in **Konsole** (desktop mode) or over
[SSH](governor.md#remote-access); `sudo` ones ask for your password.

Each run saves a small text file in `~/steamling-bench/`, headed with what was running (Steamling
version, kernel, graphics driver and so on), so runs can be told apart later.

## Tests

| Command | Measures | Takes |
|---|---|---|
| `steamling-bench boot` | Time from power-on to game mode, for the last boot | Instant |
| `sudo steamling-bench sleep 30` | Battery drain while asleep, and what woke it | 30 minutes |
| `steamling-bench load 10` | CPU and GPU clocks, temperatures, battery power and fan while you play | 10 minutes |
| `sudo steamling-bench input 10` | How often and how evenly the controller reports | 10 seconds |
| `steamling-bench frames` | Frame times from a MangoHud log | Instant |
| `steamling-bench video` | Whether the video decoder works, and the CPU it saves | About a minute |
| `steamling-bench info` | Just the header: what's running now | Instant |

### Boot

Reads the current boot's log: systemd's startup times, then each step of game mode starting, in
seconds since power-on and since game mode's launcher began. The last step, "Steam's
menus are up", is when Steam appears. In desktop mode there are no game mode steps.

### Sleep

Unplug the charger first; drain means nothing while charging.

```sh
sudo steamling-bench sleep 30
```

The handheld sleeps at once and wakes itself after 30 minutes (if it can't, it says so and waits
for you). Add `--manual` to sleep and wake it with the power button yourself.

It reports drain in percent per hour (and milliwatts, where the battery says), the share of time
actually asleep, and which wakeup sources fired. Many wakeups or a low asleep share point to the
cause of poor sleep battery life. The battery reports whole percent steps, so sleep at least 30
minutes; longer is better.

### Load

Start the command, then your game, and play normally:

```sh
steamling-bench load 10
```

Every second it records each CPU cluster's clock, the GPU clock, temperatures, fan speed and
battery power. You get averages, peaks and the share of time the GPU spent at its top clock, plus
a `.csv` of every sample for a spreadsheet. Ctrl-C stops early.

> [!TIP]
> Compare the same game, scene and settings every time. Two different games tell you nothing
> about a kernel.

### Input

```sh
sudo steamling-bench input 10
```

Circle both sticks for the full 10 seconds. It reports the controller's update rate and how even
the gaps are; the RP6 should show close to 250 Hz with a tight spread. It measures the first
controller nothing else holds exclusively (the pad InputPlumber passes to Steam). To pick one, name
it: `sudo steamling-bench input 10 "X-Box"`.

This is the time between the controller's own reports, not thumb-to-screen delay; that needs a
camera.

### Frames

Turns a MangoHud frame log into average fps, 1% and 0.1% lows, frame-time spread and a stutter
count.

1. Set the game's **Properties → Launch Options** to:

   ```
   MANGOHUD_CONFIG=no_display,autostart_log=5,log_duration=60,output_folder=/home/deck/steamling-bench/mangohud mangohud %command%
   ```

2. Start the game. From five seconds in, it records 60 seconds, with nothing on screen.
3. Run `steamling-bench frames`. It reads the newest log.
4. Remove the launch options.

### Video

The chip's video decoder plays H.264, HEVC and VP9 without loading the CPU. Apps reach it through
FFmpeg directly (Moonlight) or through VA-API (Firefox, mpv, GStreamer apps).
`steamling-bench video` decodes a 10-second 1080p60 test clip on the CPU, on the chip directly,
and through VA-API, and shows each one's speed and CPU use. Both chip lines should use far less
CPU. A `failed` line, or `none` for `ffmpeg hardware decoders` or `VA-API driver`, means that route
isn't working; include the output in a bug report.

## Comparing runs

```sh
steamling-bench list
steamling-bench compare 20261103-101500-load.txt 20261104-093000-load.txt
```

The runs print side by side, with the change in percent beside each number that moved.

**Routine for a new kernel or setting:**

1. Run the tests on the old one.
2. Install the change and reboot.
3. Run the same tests again.
4. Compare.

Run each test twice. If two runs on the same setup differ as much as the change does, the change
made no measurable difference.

## Power history

Besides `steamling-bench`, the handheld always keeps a light record: every 10 seconds, battery
draw, the hottest CPU and GPU temperatures, CPU and GPU clocks, and the busiest program. It answers
"it ran hot tonight; was that new?"

```sh
steamling-power-report       # the last week's play sessions on battery
steamling-power-report 30    # the last 30 days
```

```
session                  length  game            kernel      median   busy  cpu avg/peak  gpu avg  top core
Mon 11-23 21:04            48m  eden            7.3.6         6.4W   8.8W       63/68C      55C       61%
Tue 11-24 21:10            52m  eden            7.3.5         5.1W   6.6W       58/63C      54C       33%
```

| Column | Meaning |
|---|---|
| session | A stretch on battery of five minutes or more, named after its busiest program |
| median | Typical power draw |
| busy | Draw in the busiest tenth of the session |
| top core | Share of time the fastest CPU cluster sat at its top clock |
| kernel | The kernel the session ran on, so kernel updates show up here |

Sessions are kept for 30 days in `/var/log/steamling/power/`, which a [rollback](snapshots.md)
leaves alone. As with `steamling-bench`, compare the same game in the same place.

## Experiments

Try each with the load and frames tests before and after. Preemption and page size go back to
normal at the next reboot; disk settings are kept until you reset them.

### Lazy preemption

How readily the kernel interrupts a task for a more urgent one. `full` (default) is the most
responsive; `lazy` interrupts less, which can smooth frame times.

```sh
echo lazy | sudo tee /sys/kernel/debug/sched/preempt   # try it
echo full | sudo tee /sys/kernel/debug/sched/preempt   # back to default
```

`steamling-bench info` records which model each result used.

### 64 KB pages

Steamling backs memory with 64 KB blocks where it can, instead of only 4 KB pages. The CPU then
needs far fewer lookups in a big game's memory, which helps emulators and Windows games most.

```sh
echo never | sudo tee /sys/kernel/mm/transparent_hugepage/hugepages-64kB/enabled    # turn off
echo always | sudo tee /sys/kernel/mm/transparent_hugepage/hugepages-64kB/enabled   # back on
```

Memory a game already has keeps its size, so restart the game after each switch.

### Disk scheduler

Steamling uses mq-deadline on internal storage and the microSD card (reads ahead of deferrable
writes) and reads 256 KB ahead instead of the kernel's 128 KB. It also cleans up after disk
transfers in batches ("lazy"), where the kernel makes the CPU wait after each one ("strict"). Big
writes, such as a download, are held back while a game is reading. CachyOS's adaptive ADIOS
scheduler is built in too. Changes are kept across reboots and apply at once, except `dma strict`,
which waits for the next boot:

```sh
steamling-storage                         # what each disk uses now
sudo steamling-storage scheduler adios    # or mq-deadline, kyber, bfq, none
sudo steamling-storage readahead 128      # the kernel's own readahead
sudo steamling-storage dma strict         # the kernel's own cleanup (lazy is Steamling's)
sudo steamling-storage reset              # back to Steamling's defaults

# Until the next reboot: don't hold writes back
echo 0 | sudo tee /sys/block/sda/queue/wbt_lat_usec
```

| Setting | How to measure it |
|---|---|
| Readahead | Time a game from launch to its main menu, or a save loading, several times each |
| DMA cleanup | Time the same launch or load with each setting, rebooting in between |
| Scheduler | Start a big Steam download, then run the frames test with each scheduler and compare stutter |
