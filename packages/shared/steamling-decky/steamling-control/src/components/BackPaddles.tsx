import { PanelSection, PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useState } from "react";
import { paddleStatus, setFaceUnified, setPaddles } from "../backend";
import { t } from "../i18n";
import type { PaddleStatus } from "../types";
import { SelectEdit } from "./widgets";
import { errorText } from "../lib/util";

function options(side: "left" | "right", fallback: string) {
  const choices = [
    { data: "", label: side === "left" ? t("Back button L4") : t("Back button R4") },
    { data: "Confirm", label: t("Confirm") },
    { data: "Back", label: t("Back") },
    { data: "South", label: t("A") },
    { data: "East", label: t("B") },
    { data: "West", label: t("X") },
    { data: "North", label: t("Y") },
    { data: "LeftBumper", label: t("L1 / LB") },
    { data: "RightBumper", label: t("R1 / RB") },
    { data: "LeftStick", label: t("L3 (left stick click)") },
    { data: "RightStick", label: t("R3 (right stick click)") },
    { data: "Select", label: t("Select / View") },
    { data: "Start", label: t("Start / Menu") },
  ];
  // The board's own pick for this paddle, what it does until someone changes it.
  return choices.map((c) => (c.data === fallback ? { ...c, label: t("{label} (default)", { label: c.label }) } : c));
}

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

  return (
    <>
      {showFace && (
        <PanelSection title={t("FACE BUTTONS")}>
          <PanelSectionRow>
            <ToggleField
              label={t("Menus Follow the Letters")}
              description={t("In Steam's menus the printed A confirms and B goes back. Games and emulators keep the layout they expect")}
              checked={status.unified}
              onChange={unify}
            />
          </PanelSectionRow>
          {/* Without paddles the note below isn't shown, so a failed switch shows here. */}
          {error && !status.available ? <div className="steamling-note">{error}</div> : null}
        </PanelSection>
      )}
      {status.available && (
        <PanelSection title={t("BACK PADDLES")}>
          <SelectEdit label={t("Left Paddle")} value={status.left} options={options("left", status.defaults?.left ?? "")} onChange={(v) => save(String(v), status.right)} />
          <SelectEdit label={t("Right Paddle")} value={status.right} options={options("right", status.defaults?.right ?? "")} onChange={(v) => save(status.left, String(v))} />
          <div className="steamling-note">
            {error ||
              t("Remaps the paddles for everything, desktop mode and emulators included. Confirm and Back are Steam's A and B everywhere, emulators included, so the paddles never swap sides. Leave them as back buttons to map them per game in Steam Input instead.")}
          </div>
        </PanelSection>
      )}
    </>
  );
}
