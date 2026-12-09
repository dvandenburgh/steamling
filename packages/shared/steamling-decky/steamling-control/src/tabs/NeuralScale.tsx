import { PanelSection, ToggleField } from "@decky/ui";
import type { Dispatch, SetStateAction } from "react";
import { hw } from "../components/GameFields";
import { FixFields, LogField, UpscalerFields } from "../components/NeuralScaleFields";
import { SelectEdit } from "../components/widgets";
import { useGameEditor } from "../hooks/useGameEditor";
import type { Config } from "../types";
import { t } from "../i18n";

// NeuralScale, the upscaler that turns a game's DLSS into FSR 4, FSR 3 or Snapdragon GSR 2. Its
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
  return (
    <>
      <PanelSection title={t("NEURALSCALE")}>
        <div className="steamling-note">
          {t("Turns a game's DLSS setting into FSR 4, FSR 3 or Snapdragon GSR 2. The game is told it has an RTX card, so pick DLSS in its graphics settings.")}
        </div>
        <SelectEdit label={t("Game")} value={appid} options={gameOptions} onChange={setSelectedGame} />
        {!appid ? (
          <div className="steamling-note">{t("Pick a game: each game keeps its own upscaler settings.")}</div>
        ) : !perGameEnabled ? (
          <ToggleField
            label={t("Use Per-Game Settings")}
            description={t("The upscaler is set for one game at a time, so this game needs its own settings.")}
            checked={false}
            onChange={setPerGameEnabled}
          />
        ) : null}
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
      <PanelSection title={t("NPU")}>
        <div className="steamling-note">
          {hw(config).npuUpscaler
            ? t("Ready: FSR 4 Lite on the NPU is in the Upscaler list. It needs an ARM Proton; other games get FSR 3.")
            : t("Not set up. The Supported devices page of Steamling's guides shows how to add Qualcomm's NPU runtime.")}
        </div>
      </PanelSection>
    </>
  );
}
