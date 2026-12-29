import { gameLifetime, runningGame } from "../backend";
import { currentGame } from "./games";

// Anything else in the panel that cares when a game starts or stops listens here, instead of
// polling for it.
const listeners = new Set<() => void>();

export function onGameLifetime(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

// How long Steam gets to know what runs, after its UI came up or a game started.
const SETTLE_MS = 5000;

// Reports game start/stop to the backend, which owns the touchscreen tweak (touch.py). Covers
// every Steam launch, Proton or not, since the appid comes from Steam itself. Shortcut appids
// are unsigned above 2^31, hence the >>> 0 (see nonSteamShortcuts).
export function registerTouchLifetime(): () => void {
  const report = (appid: string, running: boolean) => gameLifetime(appid, running).catch(() => {});
  // A plugin reload mid-game misses the start notification.
  const running = currentGame();
  if (running) report(running.appid, true);
  // The backend doesn't restart with Steam: a game that went down along with it never ended there.
  let timer: number | undefined;
  const look = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => runningGame(currentGame()?.appid ?? "").catch(() => {}), SETTLE_MS);
  };
  look();
  try {
    const handle = window.SteamClient?.GameSessions?.RegisterForAppLifetimeNotifications?.((update: any) => {
      const appid = Number(update?.unAppID) >>> 0;
      if (appid) {
        window.clearTimeout(timer);
        report(String(appid), !!update?.bRunning);
      } else {
        look();
      }
      for (const listener of listeners) {
        try {
          listener();
        } catch (error) {
        }
      }
    });
    return () => {
      window.clearTimeout(timer);
      handle?.unregister?.();
    };
  } catch (error) {
    return () => window.clearTimeout(timer);
  }
}
