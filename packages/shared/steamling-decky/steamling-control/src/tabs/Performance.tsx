import { PanelSection } from "@decky/ui";
import { useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { setFanMode, setLavdMode } from "../backend";
import type { Modes } from "../backend";
import { fanOptions, hw, lavdOptions } from "../components/GameFields";
import { PerformanceOverlay } from "../components/PerformanceOverlay";
import { SystemMonitor } from "../components/SystemMonitor";
import { Note, Problem, SelectEdit } from "../components/widgets";
import { errorText } from "../lib/util";
import type { Config } from "../types";
import { t } from "../i18n";

// How hard the handheld runs, and the numbers that show whether a change helped: the overlay
// first, since it's what people reach for mid-game.
export function Performance({ config, setConfig }: {
  config: Config;
  setConfig: Dispatch<SetStateAction<Config | null>>;
}) {
  const has = hw(config);
  const [error, setError] = useState("");
  // The live, handheld-wide modes, applied at once through the backend.
  const applyMode = async (field: keyof Modes, setter: (mode: string) => Promise<Modes>, mode: string) => {
    const before = config[field];
    const show = (modes: Partial<Modes>) => setConfig((current) => (current ? { ...current, ...modes } : current));
    setError("");
    show({ [field]: mode });
    try {
      const { fanMode, lavdMode } = await setter(mode);
      show({ fanMode, lavdMode });
    } catch (err) {
      show({ [field]: before });
      setError(errorText(err));
    }
  };
  // A running game with a pick of its own is why a change here seems to do nothing.
  const own = config.game ? config.tweaks.games[config.game.appid] : undefined;
  const inUse = (field: keyof Modes, options: typeof fanOptions) => {
    const mode = own?.enabled ? options.find((option) => option.data === own[field]) : undefined;
    return mode ? t("{name} uses {mode} while it runs.", { name: config.game!.name, mode: mode.label }) : undefined;
  };
  return (
    <>
      <PerformanceOverlay />
      {has.scheduler || has.fan ? (
        <PanelSection title={t("CPU AND FAN")}>
          <Note>{t("For every game. A game with its own settings uses those while it runs.")}</Note>
          {has.scheduler ? (
            <SelectEdit
              label={t("CPU Scheduler")}
              description={inUse("lavdMode", lavdOptions) ?? t("Performance keeps the CPU working hard, which costs battery.")}
              value={config.lavdMode}
              options={lavdOptions}
              onChange={(mode) => applyMode("lavdMode", setLavdMode, mode)}
            />
          ) : null}
          {has.fan ? (
            <SelectEdit
              label={t("Fan Curve")}
              description={inUse("fanMode", fanOptions)}
              value={config.fanMode}
              options={fanOptions}
              onChange={(mode) => applyMode("fanMode", setFanMode, mode)}
            />
          ) : null}
          <Problem>{error}</Problem>
        </PanelSection>
      ) : null}
      <SystemMonitor />
    </>
  );
}
