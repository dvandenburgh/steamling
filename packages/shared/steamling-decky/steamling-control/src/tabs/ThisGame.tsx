import { PanelSection, ToggleField } from "@decky/ui";
import type { Dispatch, SetStateAction } from "react";
import { ConfigSection } from "../components/ConfigSection";
import { ShaderCache } from "../components/ShaderCache";
import { Suggestion } from "../components/Suggestion";
import { PerfFields, hw, TweakFields } from "../components/GameFields";
import { SelectEdit } from "../components/widgets";
import { useGameEditor } from "../hooks/useGameEditor";
import { clone } from "../lib/util";
import type { Config } from "../types";
import { t } from "../i18n";

// One game's settings, or the Default every game without its own starts from. The handheld-wide
// scheduler and fan curve are on the Performance tab; a game here can override them.
export function ThisGame({ config, setConfig, reload }: {
  config: Config;
  setConfig: Dispatch<SetStateAction<Config | null>>;
  reload: () => void;
}) {
  const runtimeGame = config.game;
  const { targetOptions, game, editingDefault, perGameEnabled, values, patchSettings, setPerGameEnabled, setSelectedGame } =
    useGameEditor(config, setConfig);
  // A suggestion turns per-game settings on and fills them in, in one save.
  const applySuggestion = (settings: Record<string, any>) => {
    if (!game?.appid) return;
    setConfig((current) => {
      if (!current) return current;
      const next = { ...current, tweaks: clone(current.tweaks) };
      next.tweaks.games[game.appid] = {
        ...(next.tweaks.games[game.appid] || {}),
        ...settings,
        enabled: true,
        name: game.name || "",
      };
      return next;
    });
  };

  const showFields = editingDefault || perGameEnabled;
  const has = hw(config);
  const showPerf = !editingDefault && perGameEnabled && (has.fan || has.scheduler);
  // Most used first: which game, its settings, then the occasional jobs (shader cache, sharing).
  return (
    <>
      <PanelSection title={t("THIS GAME")}>
        <SelectEdit label={t("Game")} value={game?.appid || ""} options={targetOptions} onChange={setSelectedGame} />
        {editingDefault ? (
          <div className="steamling-note">{t("Every game without settings of its own uses these.")}</div>
        ) : (
          <ToggleField
            label={t("Use Per-Game Settings")}
            description={perGameEnabled ? t("This game keeps its own settings, below.") : t("Off: this game uses the Default settings.")}
            checked={perGameEnabled}
            onChange={setPerGameEnabled}
          />
        )}
      </PanelSection>
      {!editingDefault ? <Suggestion config={config} appid={game!.appid} apply={applySuggestion} /> : null}
      {showFields ? (
        <PanelSection title={t("GAME TWEAKS")}>
          <div className="steamling-note">{t("Most changes apply the next time the game starts.")}</div>
          <TweakFields config={config} appid={editingDefault ? "" : game!.appid} values={values} patch={patchSettings} />
        </PanelSection>
      ) : null}
      {showPerf ? (
        <PanelSection title={t("PERFORMANCE")}>
          <PerfFields config={config} values={values} patch={patchSettings} />
        </PanelSection>
      ) : null}
      {!editingDefault ? (
        <ShaderCache appid={game!.appid} name={game!.name || ""} running={runtimeGame?.appid === game!.appid} />
      ) : null}
      {!editingDefault && perGameEnabled ? (
        <ConfigSection game={{ appid: game!.appid, name: game!.name || "" }} reload={reload} />
      ) : null}
    </>
  );
}
