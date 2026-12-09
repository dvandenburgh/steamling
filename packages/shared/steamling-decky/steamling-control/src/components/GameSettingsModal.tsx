import { ModalRoot, ToggleField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { getConfig, saveTweaks } from "../backend";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { ConfigSection } from "./ConfigSection";
import { hw, PerfFields, TweakFields } from "./GameFields";
import { NeuralScaleFields } from "./NeuralScaleFields";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { ModalTitle } from "./widgets";

/** Standalone per-game settings, opened from the library context menu. Saves on each change
 *  (no QAM debounce lifecycle here; the modal has an explicit close). */
export function GameSettingsModal({ appid, name, closeModal }: { appid: string; name: string; closeModal?: () => void }) {
  const [config, setConfig] = useState<Config | null>(null);
  const [error, setError] = useState("");
  // Saves go out one after another, so a slow one can't land after a newer one and undo it.
  const saving = useRef<Promise<unknown>>(Promise.resolve());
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
    setError("");
    saving.current = saving.current
      .then(() => saveTweaks(next.tweaks))
      .catch((err) => setError(errorText(err)));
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
        description={enabled ? t("This game keeps its own settings, below.") : t("Off: this game uses the Default settings.")}
        checked={enabled}
        onChange={(on) => {
          update((next) => {
            next.tweaks.games[appid] = { ...(next.tweaks.games[appid] || {}), enabled: on, name };
          });
        }}
      />
      {enabled ? (
        <>
          <TweakFields config={config} appid={appid} values={values} patch={patch} />
          <PerfFields config={config} values={values} patch={patch} />
          {hw(config).upscaler ? (
            <>
              <div style={{ marginTop: "16px", fontWeight: 600 }}>{t("NeuralScale")}</div>
              <NeuralScaleFields config={config} appid={appid} values={values} patch={patch} />
            </>
          ) : null}
          <ConfigSection game={{ appid, name }} reload={() => getConfig().then(setConfig).catch(() => {})} />
        </>
      ) : null}
      {error ? <div style={{ marginTop: "8px", color: "#ff8080" }}>{t("Not saved: {error}", { error })}</div> : null}
    </ModalRoot>
  );
}
