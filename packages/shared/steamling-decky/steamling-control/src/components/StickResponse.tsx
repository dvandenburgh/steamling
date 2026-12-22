import { PanelSection } from "@decky/ui";
import { useEffect, useState } from "react";
import { setTuning, tuningStatus } from "../backend";
import { t } from "../i18n";
import type { StickTuning, TuningStatus } from "../types";
import { Note, Problem, SelectEdit } from "./widgets";
import { errorText } from "../lib/util";

const deadzones = [50, 75, 100, 150, 200, 300];
const outers = [100, 95, 90, 85, 80];

function Stick({ label, stick, value, save }: {
  label: string;
  stick: "left" | "right";
  value: StickTuning;
  save: (stick: "left" | "right", next: StickTuning) => void;
}) {
  const dzOptions = deadzones.map((pct) => ({
    data: pct,
    label: pct === 100 ? t("Calibrated") : `${pct}%`,
  }));
  const outerOptions = outers.map((pct) => ({
    data: pct,
    label: `${pct}%`,
  }));
  return (
    <>
      <SelectEdit label={t("{stick} Dead Zone", { stick: label })} value={value.deadzone} options={dzOptions as any}
        onChange={(pct) => save(stick, { ...value, deadzone: Number(pct) })} />
      <SelectEdit label={t("{stick} Full Tilt", { stick: label })} value={value.outer} options={outerOptions as any}
        onChange={(pct) => save(stick, { ...value, outer: Number(pct) })} />
    </>
  );
}

export function StickResponse() {
  const [status, setStatus] = useState<TuningStatus | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    tuningStatus().then(setStatus).catch((err) => setError(errorText(err)));
  }, []);

  if (!status?.available) return null;

  const save = (stick: "left" | "right", next: StickTuning) => {
    setError("");
    setStatus({ ...status, [stick]: next });
    setTuning(stick, next.deadzone, next.outer)
      .then(setStatus)
      .catch((err) => setError(errorText(err)));
  };

  return (
    <PanelSection title={t("STICK RESPONSE")}>
      <Note>
        {t("Dead zone is how far a stick moves before it counts. Full tilt is how far you push it to reach 100%. Both apply everywhere.")}
      </Note>
      <Stick label={t("Left")} stick="left" value={status.left} save={save} />
      <Stick label={t("Right")} stick="right" value={status.right} save={save} />
      <Problem>{error}</Problem>
    </PanelSection>
  );
}
