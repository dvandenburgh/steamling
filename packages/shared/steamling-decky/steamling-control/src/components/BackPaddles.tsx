import { PanelSection, PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useState } from "react";
import { paddleStatus, setFaceUnified, setPaddles } from "../backend";
import { t } from "../i18n";
import type { PaddleStatus } from "../types";
import { Problem, SelectEdit } from "./widgets";
import { errorText } from "../lib/util";

function options(side: "left" | "right") {
  return [
    { data: "", label: side === "left" ? t("L4 (Steam)") : t("R4 (Steam)") },
    { data: "Confirm", label: t("Confirm") },
    { data: "Back", label: t("Back") },
    { data: "South", label: t("A") },
    { data: "East", label: t("B") },
    { data: "West", label: t("X") },
    { data: "North", label: t("Y") },
    { data: "LeftBumper", label: t("L1 / LB") },
    { data: "RightBumper", label: t("R1 / RB") },
    { data: "LeftStick", label: t("L3") },
    { data: "RightStick", label: t("R3") },
    { data: "Select", label: t("Select / View") },
    { data: "Start", label: t("Start / Menu") },
  ];
}

// Left as a back button, a paddle does nothing until a game's Steam Input layout uses it.
const paddleNote = (pick: string) => (pick ? undefined : t("Set it per game in Steam Input."));

export function BackPaddles() {
  const [status, setStatus] = useState<PaddleStatus | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    paddleStatus().then(setStatus).catch(() => {});
  }, []);

  if (!status?.pad) return null;

  const save = (left: string, right: string) => {
    setError("");
    setStatus({ ...status, left, right });
    setPaddles(left, right)
      .then(setStatus)
      .catch((err) => setError(errorText(err)));
  };

  const unify = (unified: boolean) => {
    setError("");
    setStatus({ ...status, unified });
    setFaceUnified(unified)
      .then(setStatus)
      .catch((err) => setError(errorText(err)));
  };

  // Only worth offering where the print and Steam disagree, or to turn it back off.
  const showFace = status.letters === "nintendo" || status.unified;
  if (!showFace && !status.available) return null;

  return (
    <PanelSection title={t("BUTTONS")}>
      {showFace ? (
        <PanelSectionRow>
          <ToggleField
            label={t("Menus Follow the Letters")}
            description={t("In Steam's menus the printed A confirms and B goes back. Games keep the layout they expect.")}
            checked={status.unified}
            onChange={unify}
          />
        </PanelSectionRow>
      ) : null}
      {status.available ? (
        <>
          <SelectEdit
            label={t("Left Paddle")}
            description={paddleNote(status.left)}
            value={status.left}
            options={options("left")}
            onChange={(v) => save(String(v), status.right)}
          />
          <SelectEdit
            label={t("Right Paddle")}
            description={paddleNote(status.right)}
            value={status.right}
            options={options("right")}
            onChange={(v) => save(status.left, String(v))}
          />
        </>
      ) : null}
      <Problem>{error}</Problem>
    </PanelSection>
  );
}
