import { ModalRoot, ToggleField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { getConfig, saveGame } from "../backend";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { ShareSettings } from "./ConfigSection";
import { hw, PerfFields, TweakFields } from "./GameFields";
import { NeuralScaleFields } from "./NeuralScaleFields";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { ModalHeading, ModalTitle, Note, Problem } from "./widgets";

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
      .catch((err) => setError(errorText(err)));
  }, []);
  if (!config) {
    return (
      <ModalRoot closeModal={closeModal}>
        {error ? <Problem>{t("Governor couldn't read its settings: {error}", { error })}</Problem> : t("Loading…")}
      </ModalRoot>
    );
  }

  const gameSettings = config.tweaks.games[appid] || {};
  const enabled = gameSettings.enabled === true;
  const values = enabled ? { ...config.tweaks.global, ...gameSettings } : config.tweaks.global;
  const update = (mutate: (next: Config) => void) => {
    const next = clone(config);
    mutate(next);
    setConfig(next);
    setError("");
    saving.current = saving.current
      .then(() => saveGame(appid, next.tweaks.games[appid]))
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
        description={enabled ? t("This game keeps its own settings.") : t("This game uses the Default settings.")}
        checked={enabled}
        onChange={(on) => {
          update((next) => {
            next.tweaks.games[appid] = { ...(next.tweaks.games[appid] || {}), enabled: on, name };
          });
        }}
      />
      {enabled ? (
        <>
          <ModalHeading>{t("Game Tweaks")}</ModalHeading>
          <Note>{t("Changes apply the next time the game starts.")}</Note>
          <TweakFields config={config} appid={appid} values={values} patch={patch} />
          {hw(config).fan || hw(config).scheduler ? (
            <>
              <ModalHeading>{t("Performance")}</ModalHeading>
              <Note>{t("Only while this game runs. Changes apply at once.")}</Note>
            </>
          ) : null}
          <PerfFields config={config} values={values} patch={patch} />
          {hw(config).upscaler ? (
            <>
              <ModalHeading>{t("NeuralScale")}</ModalHeading>
              <NeuralScaleFields config={config} appid={appid} values={values} patch={patch} />
            </>
          ) : null}
        </>
      ) : null}
      <ModalHeading>{t("Share Settings")}</ModalHeading>
      <ShareSettings game={{ appid, name }} own={enabled} reload={() => getConfig().then(setConfig).catch(() => {})} />
      <Problem>{error ? t("Not saved: {error}", { error }) : ""}</Problem>
    </ModalRoot>
  );
}
