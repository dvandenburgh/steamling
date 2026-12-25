import { ButtonItem, PanelSection, PanelSectionRow, ToggleField, showModal } from "@decky/ui";
import { useEffect, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { hw } from "../components/GameFields";
import { LaunchOptionsModal } from "../components/LaunchOptionsModal";
import { FixFields, UpscalerFields, UpscalerNow, automaticFor, automaticNote, upscalerOn } from "../components/NeuralScaleFields";
import { Info, Note, SelectEdit } from "../components/widgets";
import { useGameEditor } from "../hooks/useGameEditor";
import { useQamVisible } from "../hooks/useQamVisible";
import { useSuitsAutomatic } from "../hooks/useSuitsAutomatic";
import { getLaunchOptions, neuralScaleTokens } from "../lib/launchOptions";
import { autoName, autoOptions, automaticUpscaler, fromLaunchTokens } from "../lib/neuralscale";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { t } from "../i18n";

// NeuralScale, which runs an upscaler of its own when a game asks for DLSS, FSR or XeSS. Its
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
  // It starts from what the game has now: its launch options if there are any, else what the
  // settings here give it.
  const openLaunchOptions = () =>
    showModal(
      <LaunchOptionsModal
        config={config}
        game={appid ? game : null}
        initial={onGame.length
          ? fromLaunchTokens(onGame)
          : { ...(editing ? values : {}), upscaler: values.upscaler ?? automaticUpscaler(config.tweaks.global) }}
        onChange={() => setChecked((n) => n + 1)}
      />
    );
  // Said under the game's name, most pressing first.
  const gameNote = !appid
    ? t("Pick a game to give it its own upscaler.")
    : onGame.length
      ? t("This game's Steam launch options set NeuralScale ({tokens}), and they win over the settings here. Build Launch Options can change or remove them.", { tokens: onGame.join(" ") })
      : undefined;
  const automatic = appid ? automaticFor(fields) : "";
  const suits = useSuitsAutomatic(appid, Boolean(automatic));
  const withoutOwn = onGame.length
    ? t("Its launch options decide until you remove them.")
    : automatic
    ? `${automaticNote(suits, autoName(automatic))} ${t("Turn this on to pick one yourself.")}`
    : t("Automatic is off, so this game runs without. Turn this on to pick an upscaler for it.");
  // From what NeuralScale does, to what every game gets, to one game's own settings.
  return (
    <>
      <PanelSection>
        <Note>
          {t("Takes over a game's DLSS, FSR or XeSS with an upscaler made for this handheld. Turn one of them on in the game's graphics settings to use it.")}
        </Note>
        <SelectEdit
          label={t("Automatic")}
          description={t("For every game with DLSS, and most with FSR or XeSS, unless you pick an upscaler for it below.")}
          value={automaticUpscaler(config.tweaks.global)}
          options={autoOptions}
          onChange={setAutomatic}
        />
      </PanelSection>
      <PanelSection title={t("ONE GAME")}>
        <SelectEdit
          label={t("Game")}
          description={gameNote}
          value={appid}
          options={gameOptions}
          onChange={setSelectedGame}
          placeholder={t("Pick a game")}
        />
        {appid && config.game?.appid === appid ? (
          <UpscalerNow appid={appid} expected={upscalerOn(fields) && (!automatic || suits === true)} />
        ) : null}
        {appid ? (
          <PanelSectionRow>
            <ToggleField
              label={t("Use Per-Game Settings")}
              description={perGameEnabled ? t("This game keeps its own settings.") : withoutOwn}
              checked={perGameEnabled}
              onChange={setPerGameEnabled}
            />
          </PanelSectionRow>
        ) : null}
        {editing ? <UpscalerFields {...fields} /> : null}
      </PanelSection>
      {editing && upscalerOn(fields) ? (
        <PanelSection title={t("IF SOMETHING LOOKS WRONG")}>
          <FixFields {...fields} />
        </PanelSection>
      ) : null}
      <PanelSection title={t("LAUNCH OPTIONS")}>
        <PanelSectionRow>
          <ButtonItem
            layout="below"
            description={appid
              ? t("The same settings as a line in the game's Steam launch options.")
              : t("The same settings as a line for a game's Steam launch options.")}
            onClick={openLaunchOptions}
          >
            {t("Build Launch Options")}
          </ButtonItem>
        </PanelSectionRow>
      </PanelSection>
      <PanelSection title={t("NPU")}>
        <Info
          label={t("FSR 4 Lite on the NPU")}
          value={hw(config).npuUpscaler ? t("Ready") : t("Not set up")}
          description={hw(config).npuUpscaler
            ? t("For games that run on an ARM Proton. In other games it runs on the GPU.")
            : t("Needs Qualcomm's NPU runtime. The NPU guide in Steamling's docs shows how.")}
        />
      </PanelSection>
    </>
  );
}
