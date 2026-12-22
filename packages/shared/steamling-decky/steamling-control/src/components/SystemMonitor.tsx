import { PanelSection, PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useState } from "react";
import { systemStats } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import { t } from "../i18n";
import { Info } from "./widgets";
import type { SystemStats } from "../types";

const REFRESH_MS = 2000;
const SHOW_KEY = "steamling-control.monitor";

function remembered(): boolean {
  try {
    return window.localStorage.getItem(SHOW_KEY) === "1";
  } catch (error) {
    return false;
  }
}

function remember(on: boolean) {
  try {
    window.localStorage.setItem(SHOW_KEY, on ? "1" : "0");
  } catch (error) {
  }
}

const dash = "–";

function cpuText(stats: SystemStats): string {
  const clocks = stats.cpu.clusters.map((c) => `${(c.mhz / 1000).toFixed(1)}`).join(" / ");
  const load = stats.cpu.load === null ? dash : `${stats.cpu.load}%`;
  return t("{load} · {clocks} GHz", { load, clocks: clocks || dash });
}

function tempText(stats: SystemStats): string {
  const parts: string[] = [];
  if (stats.temps.cpu !== undefined) parts.push(t("CPU {n}°C", { n: stats.temps.cpu }));
  if (stats.temps.gpu !== undefined) parts.push(t("GPU {n}°C", { n: stats.temps.gpu }));
  return parts.join(" · ") || dash;
}

function batteryText(stats: SystemStats): string {
  const b = stats.battery;
  if (!b) return dash;
  const pct = b.percent === null ? dash : `${b.percent}%`;
  // Not charging (bypass charging, a charge limit) and Full both mean the charger runs the
  // handheld: the battery isn't the one being drawn from.
  if (b.status === "Not charging" || b.status === "Full") return `${pct} · ${t("on external power")}`;
  if (b.watts === null) return pct;
  const flow = b.status === "Charging" ? t("charging at {w} W", { w: b.watts }) : t("using {w} W", { w: b.watts });
  return `${pct} · ${flow}`;
}

// What the battery holds now against when new, its charge cycles and its temperature; any of them
// can be missing.
function healthText(stats: SystemStats): string | undefined {
  const b = stats.battery;
  if (!b) return undefined;
  const parts: string[] = [];
  if (b.healthPct !== null) parts.push(t("{n}% health", { n: b.healthPct }));
  if (b.cycles !== null) parts.push(t("{n} charge cycles", { n: b.cycles }));
  if (b.tempC !== null) parts.push(t("{n}°C", { n: b.tempC }));
  return parts.join(", ") || undefined;
}

export function SystemMonitor() {
  const [show, setShow] = useState(remembered);
  const [stats, setStats] = useState<SystemStats | null>(null);
  const visible = useQamVisible();

  // Only while it is switched on and the menu is open: nothing reads these numbers otherwise.
  useEffect(() => {
    if (!show || !visible) return;
    let cancelled = false;
    const tick = () =>
      systemStats()
        .then((next) => {
          if (!cancelled) setStats(next);
        })
        .catch(() => {});
    tick();
    const timer = window.setInterval(tick, REFRESH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [show, visible]);

  return (
    <PanelSection title={t("SYSTEM MONITOR")}>
      <PanelSectionRow>
        <ToggleField
          label={t("Show Live Readings")}
          description={t("Every 2 seconds while this menu is open.")}
          checked={show}
          onChange={(on: boolean) => {
            setShow(on);
            remember(on);
          }}
        />
      </PanelSectionRow>
      {show && stats ? (
        <>
          <Info label={t("CPU")} value={cpuText(stats)} />
          <Info label={t("GPU")} value={stats.gpu ? t("{mhz} of {max} MHz", { mhz: stats.gpu.mhz, max: stats.gpu.maxMhz }) : dash} />
          <Info label={t("Temperature")} value={tempText(stats)} />
          <Info
            label={t("Memory")}
            value={
              stats.memory
                ? t("{used} of {total} GB", {
                    used: (stats.memory.usedMb / 1024).toFixed(1),
                    total: (stats.memory.totalMb / 1024).toFixed(1),
                  })
                : dash
            }
          />
          {stats.fan ? (
            <Info
              label={t("Fan")}
              value={stats.fan.rpm !== null ? t("{rpm} RPM", { rpm: stats.fan.rpm }) : t("{n}% speed", { n: stats.fan.percent ?? 0 })}
            />
          ) : null}
          <Info label={t("Battery")} value={batteryText(stats)} description={healthText(stats)} />
        </>
      ) : null}
    </PanelSection>
  );
}
