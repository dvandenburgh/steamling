import { PanelSection } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { overlayStatus, setOverlay } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import { t } from "../i18n";
import type { OverlayStatus } from "../types";
import { Problem, SelectEdit } from "./widgets";
import { errorText } from "../lib/util";

/** What each level puts on the screen, said under the list so the list itself stays short. */
const shows: Record<string, string> = {
  off: t("Nothing over the game. What you pick stays from game to game."),
  fps: t("The frame rate."),
  compact: t("One line with FPS, CPU, GPU, memory and battery."),
  detailed: t("The same readings, with clocks, temperatures and power."),
  full: t("Every reading there is."),
  custom: t("Steam's own Performance Overlay setting, until the next game starts."),
};

export function PerformanceOverlay() {
  const [overlay, setOverlayState] = useState<OverlayStatus | null>(null);
  const [error, setError] = useState("");
  const busy = useRef(false);
  const visible = useQamVisible();

  // Re-read on every open: Steam's own Performance Overlay setting writes the same file.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    overlayStatus()
      .then((next) => {
        if (!cancelled && !busy.current) setOverlayState(next);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [visible]);

  if (!overlay?.available) return null;

  const options = [
    { data: "off", label: t("Off") },
    { data: "fps", label: t("FPS only") },
    { data: "compact", label: t("Compact") },
    { data: "detailed", label: t("Detailed") },
    { data: "full", label: t("Everything") },
  ];
  if (overlay.level === "custom") options.push({ data: "custom", label: t("Set in Steam") });

  const change = async (level: string) => {
    if (busy.current || level === "custom") return;
    busy.current = true;
    setError("");
    setOverlayState({ ...overlay, level });
    try {
      setOverlayState(await setOverlay(level));
    } catch (err) {
      setOverlayState(overlay);
      setError(errorText(err));
    } finally {
      busy.current = false;
    }
  };

  return (
    <PanelSection title={t("PERFORMANCE OVERLAY")}>
      <SelectEdit label={t("Show on Screen")} description={shows[overlay.level]} value={overlay.level} options={options} onChange={change} />
      <Problem>{error}</Problem>
    </PanelSection>
  );
}
