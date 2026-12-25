import { Router } from "@decky/ui";
import type { Config, DropdownChoice, GameRef } from "../types";
import { t } from "../i18n";

function gameDisplayName(game: GameRef | null | undefined): string {
  if (!game?.appid) return "";
  return game.name || t("App {appid}", { appid: game.appid });
}

// The backend lists every appmanifest in steamapps, tools included. app_type 4 = tool in
// Steam's appStore overview; this name pattern is the fallback when no overview exists.
const NON_GAME_NAME = /^(Proton[ 0-9]|Proton (Hotfix|EasyAntiCheat|BattlEye)|Steam Linux Runtime|Steamworks Common)/i;

export function isGame(appid: string, name = ""): boolean {
  try {
    const overview: any = window.appStore?.GetAppOverviewByAppID?.(Number(appid));
    if (typeof overview?.app_type === "number") return overview.app_type !== 4;
  } catch (error) {
  }
  return !NON_GAME_NAME.test(name);
}

export function installedSteamGames(config: Config): string[] {
  return (config.installedGames || [])
    .filter((game) => game?.appid && isGame(String(game.appid), game.name || ""))
    .map((game) => String(game.appid));
}

// Non-Steam shortcuts have no appmanifest, so only deckDesktopApps sees them. Their appids are
// unsigned and above 2^31, hence the >>> 0: some builds hand out the signed-int32 form.
export function nonSteamShortcuts(): GameRef[] {
  try {
    const ids = window.collectionStore?.deckDesktopApps?.apps;
    if (!ids?.values) return [];
    const shortcuts: GameRef[] = [];
    for (const id of Array.from(ids.values() as Iterable<any>)) {
      const appid = String(Number(id) >>> 0);
      if (!appid || appid === "0") continue;
      let name = "";
      try {
        name = window.appStore?.GetAppOverviewByAppID?.(Number(appid))?.display_name || "";
      } catch (error) {
      }
      shortcuts.push({ appid, name: name || t("App {appid}", { appid: appid }), nonSteam: true });
    }
    return shortcuts;
  } catch (error) {
    return [];
  }
}

export function availableGames(config: Config): GameRef[] {
  const games = new Map<string, GameRef>();
  for (const game of config.installedGames || []) {
    if (game?.appid && isGame(String(game.appid), game.name || "")) {
      games.set(String(game.appid), { appid: String(game.appid), name: game.name || t("App {appid}", { appid: game.appid }) });
    }
  }
  for (const shortcut of nonSteamShortcuts()) {
    games.set(shortcut.appid, shortcut);
  }
  // Saved tweaks keep a game listed even when the lookups above miss it, so existing
  // per-game config can never become unreachable.
  for (const [appid, game] of Object.entries(config.tweaks?.games || {})) {
    if (game && typeof game === "object" && !games.has(String(appid))) {
      games.set(String(appid), { appid: String(appid), name: game.name || t("App {appid}", { appid: appid }), nonSteam: Number(appid) >= 0x80000000 });
    }
  }
  return Array.from(games.values()).sort(
    (a, b) => (a.nonSteam ? 1 : 0) - (b.nonSteam ? 1 : 0) || gameDisplayName(a).localeCompare(gameDisplayName(b))
  );
}

/** Is this game in the Game list? One that was removed isn't any more. */
export const isListed = (config: Config, appid: string) => availableGames(config).some((game) => game.appid === appid);

export function editTargetOptions(games: GameRef[]): DropdownChoice[] {
  return [
    { data: "", label: t("Default") },
    ...games.map((game) => ({
      data: game.appid,
      label: game.nonSteam ? t("{name} · non-Steam", { name: gameDisplayName(game) }) : gameDisplayName(game),
    })),
  ];
}

export function currentGame(): GameRef | null {
  const running = (Router as any)?.MainRunningApp || window.Router?.MainRunningApp;
  const appid = running?.appid;
  if (!appid) return null;
  // Unsigned, like every other appid here: a shortcut's can come in the signed-int32 form.
  const id = String(Number(appid) >>> 0);
  if (id === "0") return null;
  let name = running?.display_name || running?.displayName || "";
  try {
    const details: any = window.appDetailsStore?.GetAppDetails?.(Number(id));
    name = details?.strDisplayName || details?.strName || details?.name || name;
  } catch (error) {
  }
  return { appid: id, name: name || t("App {appid}", { appid: id }) };
}
