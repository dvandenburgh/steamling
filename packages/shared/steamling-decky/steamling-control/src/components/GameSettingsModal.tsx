import { ModalRoot, ToggleField } from "@decky/ui";
import { useEffect, useState } from "react";
import { getConfig, saveTweaks } from "../backend";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { ConfigSection } from "./ConfigSection";
import { PerfFields, TweakFields } from "./GameFields";
import { t } from "../i18n";
import { ModalTitle } from "./widgets";

/** Standalone per-game settings, opened from the library context menu. Saves on each change
 *  (no QAM debounce lifecycle here; the modal has an explicit close). */
export function GameSettingsModal({ appid, name, closeModal }: { appid: string; name: string; closeModal?: () => void }) {
  const [config, setConfig] = useState<Config | null>(null);
  useEffect(() => {
    getConfig()
      .then(setConfig)
      .catch(() => closeModal?.());
  }, []);
  if (!config) return <ModalRoot closeModal={closeModal}>{t("Loading…")}</ModalRoot>;

  const gameSettings = config.tweaks.games[appid] || {};
  const enabled = gameSettings.enabled === true;
  const values = enabled ? { ...config.tweaks.global, ...gameSettings } : config.tweaks.global;
  const update = (mutate: (next: Config) => void) => {
    const next = clone(config);
    mutate(next);
    setConfig(next);
    saveTweaks(next.tweaks).catch(() => {});
  };
  const patch = (fields: Record<string, any>) =>
    update((next) => {
      const existing = next.tweaks.games[appid] || {};
      next.tweaks.games[appid] = { ...existing, enabled: true, name, ...fields };
    });

  return (
    <ModalRoot closeModal={closeModal}>
      <ModalTitle>{name || t("App {appid}", { appid })}</ModalTitle>
      <ToggleField
        label={t("Use Per-Game Settings")}
        checked={enabled}
        onChange={(on) => {
          update((next) => {
            next.tweaks.games[appid] = { ...(next.tweaks.games[appid] || {}), enabled: on, name };
          });
        }}
      />
      {enabled ? (
        <>
          <PerfFields config={config} values={values} patch={patch} />
          <TweakFields config={config} appid={appid} values={values} patch={patch} />
          <ConfigSection game={{ appid, name }} reload={() => getConfig().then(setConfig).catch(() => {})} />
        </>
      ) : null}
    </ModalRoot>
  );
}
