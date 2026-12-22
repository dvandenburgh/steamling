from pathlib import Path

from .touch import touchscreens

# What this handheld actually has, so the panel only offers controls that do something here.
HWMON = Path("/sys/class/hwmon")
SCX_LAVD = Path("/usr/bin/scx_lavd")
SCHED_EXT = Path("/sys/kernel/sched_ext")
LAVD_MODE = Path("/usr/bin/steamling-lavd-mode")
INPUTPLUMBER = Path("/usr/bin/inputplumber")
GAMEPAD_TARGET = Path("/usr/bin/steamling-gamepad-target")
NEURALSCALE = Path("/usr/share/neuralscale/VERSION")
CDSPRPC = Path("/usr/lib/libcdsprpc.so.1")
# The compute DSP's fastrpc node: it appears once the cDSP has booted its firmware.
CDSP_NODE = Path("/dev/fastrpc-cdsp")
QNN_RUNTIME = Path("/home/deck/.local/share/neuralscale/qnn/libQnnHtp.so")
MEMINFO = Path("/proc/meminfo")


def has_fan(hwmon=HWMON):
    # The same test steamling-fancontrol makes before it does anything.
    return any(hwmon.glob("hwmon*/pwm1"))


def has_scheduler(binary=SCX_LAVD, sched_ext=SCHED_EXT, helper=LAVD_MODE):
    # scx_lavd ships separately (scx-scheds) and needs a kernel with sched_ext.
    return binary.exists() and sched_ext.is_dir() and helper.exists()


def has_pad_switch(daemon=INPUTPLUMBER, tool=GAMEPAD_TARGET):
    # Picking a controller type per game swaps InputPlumber's virtual pad; without it the pick
    # would be saved and do nothing.
    return daemon.exists() and tool.exists()


def has_upscaler(data=NEURALSCALE):
    # The NeuralScale package; steamling-game-launch turns it on per game.
    return data.exists()


def has_npu_upscaler(data=NEURALSCALE, fastrpc=CDSPRPC, runtime=QNN_RUNTIME, node=CDSP_NODE):
    # The NPU upscaler also needs fastrpc, a compute DSP that is up, and a Qualcomm QNN runtime,
    # which only the owner can supply: the libraries, and in adsp/ the v73 skel that runs on the
    # SM8550's compute DSP. Without any of them the layer never reaches the NPU and runs the same
    # upscaler on the GPU.
    skel = runtime.parent / "adsp" / "libQnnHtpV73Skel.so"
    return data.exists() and fastrpc.exists() and node.exists() and runtime.exists() and skel.exists()


def memory_mb(meminfo=MEMINFO):
    # The RAM the system sees, which the GPU shares: NeuralScale's Reported Video Memory offers
    # only sizes below it. 0 when it can't be read.
    try:
        for line in meminfo.read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) // 1024
    except (OSError, ValueError, IndexError):
        pass
    return 0


def hardware():
    return {
        "fan": has_fan(),
        "scheduler": has_scheduler(),
        "touchscreen": bool(touchscreens()),
        "padSwitch": has_pad_switch(),
        "upscaler": has_upscaler(),
        "npuUpscaler": has_npu_upscaler(),
        "memoryMb": memory_mb(),
    }
