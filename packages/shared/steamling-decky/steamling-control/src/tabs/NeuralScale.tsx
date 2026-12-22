import { ButtonItem, PanelSection, PanelSectionRow, ToggleField, showModal } from "@decky/ui";
import { useEffect, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { hw } from "../components/GameFields";
import { LaunchOptionsModal } from "../components/LaunchOptionsModal";
import { FixFields, LogField, UpscalerFields } from "../components/NeuralScaleFields";
import { Info, SelectEdit } from "../components/widgets";
import { useGameEditor } from "../hooks/useGameEditor";
import { useQamVisible } from "../hooks/useQamVisible";
import { getLaunchOptions, neuralScaleTokens } from "../lib/launchOptions";
import { autoOptions, automaticUpscaler } from "../lib/neuralscale";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { t } from "../i18n";

// NeuralScale, the upscaler that turns a game's DLSS into FSR 4 Lite, FSR 3 or Snapdragon GSR 2. Its
// settings belong to one game, so this tab edits the game the This Game tab has picked.
export function NeuralScale({ config, setConfig }: {
  config: Config;
  setConfig: Dispatch<SetStateAction<Config | null>>;
}) {
  const { targetOptions, game, editingDefault, perGameEnabled, values, patchSettings, setPerGameEnabled, setSelectedGame } =
    useGameEditor(config, setConfig);
  const gameOptions = targetOptions.filter((option) => option.data !== "");
  const appid = editingDefault ? "" : game!.appid;
  const editing = !!appid && perGameEnabled;
  const fields = { config, appid, values, patch: patchSettings };
  // Launch options set in Steam win over everything here, so say when the game has some. Read
  // again on every open: they can be changed in the game's Properties meanwhile.
  const visible = useQamVisible();
  const [onGame, setOnGame] = useState<string[]>([]);
  const [checked, setChecked] = useState(0);
  useEffect(() => {
    setOnGame([]);
    if (!appid || !visible) return;
    let live = true;
    getLaunchOptions(appid).then((current) => {
      if (live) setOnGame(current ? neuralScaleTokens(current) : []);
    });
    return () => {
      live = false;
    };
  }, [appid, visible, checked]);
  // Automatic belongs to every game, so it's saved with the settings for every game, whichever
  // game is picked here.
  const setAutomatic = (upscaler: string) =>
    setConfig((current) => {
      if (!current) return current;
      const next = { ...current, tweaks: clone(current.tweaks) };
      next.tweaks.global.upscalerAuto = upscaler;
      return next;
    });
  const openLaunchOptions = () =>
    showModal(
      <LaunchOptionsModal
        config={config}
        game={appid ? game : null}
        initial={editing ? values : {}}
        onChange={() => setChecked((n) => n + 1)}
      />
    );
  return (
    <>
      <PanelSection title={t("NEURALSCALE")}>
        <div className="steamling-note">
          {t("Turns a game's DLSS setting into FSR 4 Lite, FSR 3 or Snapdragon GSR 2. The game is told it has an RTX card, so pick DLSS in its graphics settings.")}
        </div>
        <SelectEdit label={t("Game")} value={appid} options={gameOptions} onChange={setSelectedGame} placeholder={t("Pick a game")} />
        {!appid ? (
          <div className="steamling-note">{t("Each game keeps its own upscaler settings.")}</div>
        ) : !perGameEnabled ? (
          <ToggleField
            label={t("Use Per-Game Settings")}
            description={t("The upscaler is set for one game at a time, so this game needs its own settings.")}
            checked={false}
            onChange={setPerGameEnabled}
          />
        ) : null}
        {onGame.length ? (
          <div className="steamling-note">
            {t("This game's Steam launch options set NeuralScale ({tokens}), and they win over the settings here.", { tokens: onGame.join(" ") })}
          </div>
        ) : null}
        <Info
          label={t("FSR 4 Lite on the NPU")}
          description={hw(config).npuUpscaler
            ? t("Ready. It's in the Upscaler list for games that run on an ARM Proton; in other games it runs on the GPU.")
            : t("Not set up. It needs Qualcomm's NPU runtime, copied onto the handheld over SSH, and the compute DSP running: the NPU guide in Steamling's docs shows how.")}
        />
      </PanelSection>
      <PanelSection title={t("GAMES WITH DLSS")}>
        <SelectEdit
          label={t("Automatic")}
          value={automaticUpscaler(config.tweaks.global)}
          options={autoOptions}
          onChange={setAutomatic}
        />
        <div className="steamling-note">
          {t("Turns the upscaler on by itself in every game that ships DLSS, unless the game has an Upscaler pick of its own. Whether a game has DLSS is checked when it starts.")}
        </div>
      </PanelSection>
      {editing ? (
        <>
          <PanelSection title={t("UPSCALER")}>
            <UpscalerFields {...fields} />
          </PanelSection>
          <PanelSection title={t("GAME FIXES")}>
            <FixFields {...fields} />
          </PanelSection>
          <PanelSection title={t("TROUBLESHOOTING")}>
            <LogField {...fields} />
          </PanelSection>
        </>
      ) : null}
      <PanelSection title={t("LAUNCH OPTIONS")}>
        <div className="steamling-note">
          {appid
            ? t("Rather use Steam's launch options? Build these settings into a line to copy, or add it to the game for you, without typing.")
            : t("Rather use Steam's launch options? Build these settings into a line to copy. Pick a game first and Governor can add it to the game for you.")}
        </div>
        <PanelSectionRow>
          <ButtonItem layout="below" onClick={openLaunchOptions}>{t("Launch Options…")}</ButtonItem>
        </PanelSectionRow>
      </PanelSection>
    </>
  );
}
