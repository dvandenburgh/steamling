import asyncio

from steamling_control import calibration, panel
from steamling_control.cache import cache_info, clear_cache
from steamling_control.config import build_config
from steamling_control.configio import apply_config, config_dir, export_config, read_config
from steamling_control.device import (
    device_info,
    restart_game_mode,
    set_ssh,
    set_usb_transfer,
    ssh_status,
    usb_transfer_status,
)
from steamling_control.gamepad import sync_gamepad
from steamling_control.gyro import gyro_status, set_gyro
from steamling_control.led import (
    refresh_battery_led,
    restore_led,
    set_led,
    set_led_battery,
    set_led_enabled,
    set_led_linked,
)
from steamling_control.modes import fan_mode, lavd_mode, set_fan_mode, set_lavd_mode, sync_modes
from steamling_control.overlay import overlay_status, reassert_in_background, set_overlay
from steamling_control.paddles import paddle_status, set_face_unified, set_paddles, sync_layout
from steamling_control.rumble import restore_rumble, rumble_status, set_rumble
from steamling_control.savesync import accept_device, set_sync, sync_status
from steamling_control.sdcard import detect_sdcard, format_sdcard, set_card_folders
from steamling_control.sharing import install_samba, set_share, share_status
from steamling_control.snapshots import reboot_system, snapshot_status, start_rollback
from steamling_control.stats import system_stats
from steamling_control.touch import sync_touch
from steamling_control.tuning import set_tuning, tuning_status
from steamling_control.tweaks import load_tweaks, save_game, save_tweaks
from steamling_control.updates import check_updates, start_update, update_status
from steamling_control.upscaler import automatic_says, sync_upscaler, upscaler_status


class Plugin:
    # Appids of the games that run, as the frontend reports them, the latest last: game mode can
    # have several open. That one's settings hold, and when it ends those of the one before it.
    # Starts empty, so a (re)loaded backend turns touch back on.
    _running = ()
    _running_appid = None
    # One game's settings are all in before the next one's go in.
    _syncing = asyncio.Lock()

    # Applies settings that count while a game runs. One that fails doesn't take the others along.
    async def _sync(self, *steps):
        async with self._syncing:
            for step in steps:
                try:
                    await asyncio.to_thread(step, self._running_appid)
                except Exception as error:
                    print(f"steamling-control: {step.__name__} failed: {error}")

    # Offload blocking work to a thread so a slow call can't stall Decky's asyncio loop.
    async def get_config(self):
        return await asyncio.to_thread(build_config)

    async def _main(self):
        self._battery_led = asyncio.get_running_loop().create_task(self._watch_battery_led())
        # The session starts the overlay off; put back the level picked here.
        reassert_in_background()
        for restore in (restore_led, restore_rumble, calibration.recover):
            try:
                await asyncio.to_thread(restore)
            except Exception as error:
                print(f"steamling-control: {restore.__name__} failed: {error}")
        await self._sync(sync_touch, sync_layout)

    # The stick lights' battery mode: the charge moves slowly, so a look every 30 s is plenty, and
    # it only writes when the colour changes.
    async def _watch_battery_led(self):
        while True:
            await asyncio.sleep(30)
            try:
                await asyncio.to_thread(refresh_battery_led)
            except Exception:
                pass

    async def _unload(self):
        task = getattr(self, "_battery_led", None)
        if task:
            task.cancel()
        await asyncio.to_thread(calibration.cancel)
        await asyncio.to_thread(sync_touch, None)
        await asyncio.to_thread(sync_gamepad, None)

    async def game_lifetime(self, appid, running):
        appid = str(appid or "")
        others = [other for other in self._running if other != appid]
        await self._games_run([*others, appid] if running and appid else others)

    # What Steam says runs now, or "" for nothing. The backend outlives Steam's UI, and with it the
    # games whose end nobody reported.
    async def running_game(self, appid):
        await self._games_run([str(appid)] if appid else [])

    async def _games_run(self, appids):
        self._running = appids
        self._running_appid = appids[-1] if appids else None
        await self._sync(sync_touch, sync_gamepad, sync_layout)
        # Steam writes its own overlay level as a game starts or ends.
        reassert_in_background()

    async def detect_sdcard(self):
        return await asyncio.to_thread(detect_sdcard)

    async def format_sdcard(self, label):
        return await asyncio.to_thread(format_sdcard, label)

    async def set_card_folders(self, on):
        return await asyncio.to_thread(set_card_folders, bool(on))

    async def sync_status(self):
        return await asyncio.to_thread(sync_status)

    async def set_sync(self, on):
        return await asyncio.to_thread(set_sync, on)

    async def accept_device(self, device_id):
        return await asyncio.to_thread(accept_device, device_id)

    async def share_status(self):
        return await asyncio.to_thread(share_status)

    async def set_share(self, on):
        return await asyncio.to_thread(set_share, on)

    async def install_samba(self):
        return await asyncio.to_thread(install_samba)

    async def device_info(self):
        return await asyncio.to_thread(device_info)

    async def ssh_status(self):
        return await asyncio.to_thread(ssh_status)

    async def set_ssh(self, on):
        return await asyncio.to_thread(set_ssh, bool(on))

    async def usb_transfer_status(self):
        return await asyncio.to_thread(usb_transfer_status)

    async def set_usb_transfer(self, on):
        return await asyncio.to_thread(set_usb_transfer, bool(on))

    async def restart_game_mode(self):
        return await asyncio.to_thread(restart_game_mode)

    # The setters answer with only the fields they change, which is all the frontend reads back:
    # get_config re-reads the whole Steam library, which is slow under FEX on an x86 loader.
    @staticmethod
    def _modes():
        return {"fanMode": fan_mode(), "lavdMode": lavd_mode()}

    async def set_fan_mode(self, mode):
        await asyncio.to_thread(set_fan_mode, mode)
        return self._modes()

    async def set_lavd_mode(self, mode):
        await asyncio.to_thread(set_lavd_mode, mode)
        return self._modes()

    async def save_tweaks(self, data):
        await asyncio.to_thread(save_tweaks, data)
        await self._settings_changed()
        return {"tweaks": await asyncio.to_thread(load_tweaks)}

    async def save_game(self, appid, game):
        await asyncio.to_thread(save_game, appid, game)
        await self._settings_changed()

    # What reaches a running game straight away. A pad switch makes steamling-gamepad-target pick a
    # layout of its own: the last step puts ours back.
    async def _settings_changed(self):
        await self._sync(sync_touch, sync_gamepad, sync_upscaler, sync_modes, sync_layout)

    async def export_config(self, appid, name, basename, allow_overwrite):
        return await asyncio.to_thread(export_config, appid, name, basename, allow_overwrite)

    async def config_dir(self):
        return await asyncio.to_thread(config_dir)

    async def read_config(self, path):
        return await asyncio.to_thread(read_config, path)

    async def apply_config(self, path, source_appid, target_appid, target_name):
        imported = await asyncio.to_thread(apply_config, path, source_appid, target_appid, target_name)
        await self._settings_changed()
        return imported

    # Not get_config(): that re-parses the whole Steam library, and a colour slider
    # commits repeatedly while it is being dialled in.
    async def set_led(self, side, r, g, b, brightness):
        return await asyncio.to_thread(set_led, side, r, g, b, brightness)

    async def set_led_linked(self, linked):
        return await asyncio.to_thread(set_led_linked, linked)

    async def set_led_enabled(self, enabled):
        return await asyncio.to_thread(set_led_enabled, enabled)

    async def set_led_battery(self, on):
        return await asyncio.to_thread(set_led_battery, bool(on))

    async def check_updates(self):
        return await asyncio.to_thread(check_updates)

    async def start_update(self):
        return await asyncio.to_thread(start_update)

    async def update_status(self):
        return await asyncio.to_thread(update_status)

    async def snapshot_status(self):
        return await asyncio.to_thread(snapshot_status)

    async def start_rollback(self, snapshot_id):
        return await asyncio.to_thread(start_rollback, snapshot_id)

    async def reboot_system(self):
        return await asyncio.to_thread(reboot_system)

    async def calibration_status(self):
        return await asyncio.to_thread(calibration.status)

    async def calibration_start(self):
        return await asyncio.to_thread(calibration.start)

    async def calibration_cancel(self):
        return await asyncio.to_thread(calibration.cancel)

    async def calibration_save(self):
        return await asyncio.to_thread(calibration.save)

    async def calibration_reset(self):
        return await asyncio.to_thread(calibration.reset)

    async def panel_status(self):
        return await asyncio.to_thread(panel.status)

    async def panel_calibrate(self):
        return await asyncio.to_thread(panel.run)

    async def panel_reset(self):
        return await asyncio.to_thread(panel.reset)

    async def cache_info(self, appid):
        return await asyncio.to_thread(cache_info, str(appid))

    async def clear_cache(self, appid):
        return await asyncio.to_thread(clear_cache, str(appid), self._running_appid)

    async def gyro_status(self):
        return await asyncio.to_thread(gyro_status)

    async def set_gyro(self, enabled):
        return await asyncio.to_thread(set_gyro, bool(enabled))

    async def rumble_status(self):
        return await asyncio.to_thread(rumble_status)

    async def set_rumble(self, enabled, strength):
        return await asyncio.to_thread(set_rumble, bool(enabled), int(strength))

    async def tuning_status(self):
        return await asyncio.to_thread(tuning_status)

    async def set_tuning(self, stick, deadzone, outer):
        return await asyncio.to_thread(set_tuning, str(stick), int(deadzone), int(outer))

    async def paddle_status(self):
        return await asyncio.to_thread(paddle_status)

    async def set_paddles(self, left, right):
        return await asyncio.to_thread(set_paddles, str(left), str(right), self._running_appid)

    async def set_face_unified(self, unified):
        return await asyncio.to_thread(set_face_unified, bool(unified), self._running_appid)

    async def overlay_status(self):
        return await asyncio.to_thread(overlay_status)

    async def set_overlay(self, level):
        return await asyncio.to_thread(set_overlay, str(level))

    async def upscaler_status(self, appid):
        return await asyncio.to_thread(upscaler_status, str(appid))

    # Whether the game ships something Automatic can upscale with, as its last launch found: true,
    # false, "gave-up" if the game wouldn't run with it, or null if not known yet.
    async def suits_automatic(self, appid):
        return await asyncio.to_thread(automatic_says, str(appid))

    async def system_stats(self):
        return await asyncio.to_thread(system_stats)
