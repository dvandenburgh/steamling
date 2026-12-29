import { PanelSectionRow, SliderField, ToggleField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { rumbleStatus, setRumble } from "../backend";
import { t } from "../i18n";
import type { RumbleStatus } from "../types";
import { errorText } from "../lib/util";
import { Problem } from "./widgets";

const STRENGTHS = [25, 50, 75, 100];

/** The rumble rows, or null on a handheld without any. */
export function useRumble(): ReactNode {
  const [rumble, setRumbleState] = useState<RumbleStatus | null>(null);
  const [error, setError] = useState("");
  const timer = useRef<number | undefined>(undefined);
  // The setting still waiting for the slider to settle, so closing the menu mid-drag saves it.
  const pending = useRef<{ enabled: boolean; strength: number } | null>(null);

  useEffect(() => {
    rumbleStatus().then(setRumbleState).catch((err) => setError(errorText(err)));
    return () => {
      window.clearTimeout(timer.current);
      if (pending.current) setRumble(pending.current.enabled, pending.current.strength).catch(() => {});
    };
  }, []);

  if (!rumble || (!rumble.canSwitch && !rumble.canScale)) return null;

  // Shown at once, written once the slider settles: dragging it fires onChange per notch.
  const save = (enabled: boolean, strength: number) => {
    setError("");
    setRumbleState({ ...rumble, enabled, strength });
    pending.current = { enabled, strength };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      pending.current = null;
      setRumble(enabled, strength)
        // unless the slider has moved on since
        .then((next) => {
          if (!pending.current) setRumbleState(next);
        })
        .catch((err) => setError(errorText(err)));
    }, 300);
  };

  const index = Math.max(0, STRENGTHS.indexOf(rumble.strength));
  return (
    <>
      {rumble.canSwitch ? (
        <PanelSectionRow>
          <ToggleField
            label={t("Rumble")}
            checked={rumble.enabled}
            onChange={(on: boolean) => save(on, rumble.strength)}
          />
        </PanelSectionRow>
      ) : null}
      {rumble.canScale ? (
        <PanelSectionRow>
          <SliderField
            label={t("Rumble Strength")}
            value={index}
            min={0}
            max={STRENGTHS.length - 1}
            step={1}
            notchCount={STRENGTHS.length}
            notchLabels={STRENGTHS.map((pct, i) => ({ notchIndex: i, label: `${pct}%` }))}
            notchTicksVisible={true}
            disabled={rumble.canSwitch && !rumble.enabled}
            onChange={(i: number) => save(rumble.enabled, STRENGTHS[i] ?? 100)}
          />
        </PanelSectionRow>
      ) : null}
      <Problem>{error}</Problem>
    </>
  );
}
