import { ButtonItem, DialogButton, ModalRoot, PanelSection, PanelSectionRow, ProgressBar, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { calibrationCancel, calibrationReset, calibrationSave, calibrationStart, calibrationStatus } from "../backend";
import type { CalibrationLive, CalibrationStatus } from "../types";
import { t } from "../i18n";
import { ModalButtons, ModalTitle, Note, Problem } from "./widgets";
import { errorText } from "../lib/util";

function instruction(s: CalibrationStatus) {
  if (s.kind === "trigger") {
    return s.stage === "release"
      ? t("Let go of the {control} and keep your hands off", { control: s.control?.toLowerCase() ?? "" })
      : t("Press the {control} all the way in and hold it", { control: s.control?.toLowerCase() ?? "" });
  }
  return s.stage === "release"
    ? t("Let go of the {control} and keep your hands off", { control: s.control?.toLowerCase() ?? "" })
    : t("Push the {control} fully {direction} and hold it there", { control: s.control?.toLowerCase() ?? "", direction: s.direction ?? "" });
}

const reading = (value: number) => Math.round(value * 100);

const PAD = 104;

/** Where a stick is, as a dot in its circle: middle at rest, on the rim at a full push. */
function Stick({ label, x, y }: { label: string; x: number; y: number }) {
  const middle = PAD / 2;
  const reach = middle - 7;
  return (
    <div style={{ textAlign: "center" }}>
      <svg width={PAD} height={PAD} viewBox={`0 0 ${PAD} ${PAD}`} style={{ display: "block", margin: "0 auto 6px" }}>
        <circle cx={middle} cy={middle} r={reach} fill="#ffffff0d" stroke="#ffffff40" />
        <path d={`M${middle} 7v${reach * 2}M7 ${middle}h${reach * 2}`} stroke="#ffffff1f" />
        <circle cx={middle + x * reach} cy={middle + y * reach} r="6" fill="#1a9fff" />
      </svg>
      <div style={{ fontSize: "14px" }}>{label}</div>
      <Note>{`${reading(x)}, ${reading(y)}`}</Note>
    </div>
  );
}

function Trigger({ label, value }: { label: string; value: number }) {
  return (
    <div style={{ marginBottom: "12px" }}>
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: "14px", marginBottom: "6px" }}>
        <span>{label}</span>
        <span>{`${reading(value)}%`}</span>
      </div>
      <ProgressBar nProgress={reading(value)} nTransitionSec={0} />
    </div>
  );
}

function LiveReadings({ live }: { live?: CalibrationLive }) {
  if (!live) return null;
  return (
    <div style={{ display: "flex", alignItems: "center", gap: "28px", margin: "16px 0 4px" }}>
      <Stick label={t("Left Stick")} x={live.lx} y={live.ly} />
      <Stick label={t("Right Stick")} x={live.rx} y={live.ry} />
      <div style={{ flex: 1 }}>
        <Trigger label={t("Left Trigger")} value={live.lt} />
        <Trigger label={t("Right Trigger")} value={live.rt} />
      </div>
    </div>
  );
}

function CalibrationModal({ closeModal }: { closeModal?: () => void }) {
  const [status, setStatus] = useState<CalibrationStatus | null>(null);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const phaseRef = useRef("idle");
  phaseRef.current = status?.phase || "idle";

  // also the backend's watchdog heartbeat (calibration.py WATCHDOG_S)
  useEffect(() => {
    let cancelled = false;
    let inFlight = false;
    const tick = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const next = await calibrationStatus();
        if (!cancelled) setStatus(next);
      } catch (error) {
        if (!cancelled) setMessage(errorText(error));
      } finally {
        inFlight = false;
      }
    };
    tick();
    const timer = window.setInterval(tick, 100);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      if (phaseRef.current !== "idle") calibrationCancel().catch(() => {});
    };
  }, []);

  const run = async (action: () => Promise<CalibrationStatus>) => {
    if (busy) return;
    setBusy(true);
    setMessage("");
    try {
      setStatus(await action());
    } catch (error) {
      setMessage(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const phase = status?.phase || "idle";
  const error = message || status?.error || "";
  return (
    <ModalRoot closeModal={phase === "capture" ? undefined : closeModal} bDisableBackgroundDismiss={phase !== "idle"}>
      <ModalTitle>{t("Controller Calibration")}</ModalTitle>
      {!status ? (
        <div>{t("Loading…")}</div>
      ) : !status.available ? (
        <div>{t("This device's gamepad driver does not support calibration.")}</div>
      ) : phase === "capture" ? (
        <>
          <Note>
            {t("Step {n} of {total}. The controller is paused for Steam until this finishes.", { n: status.step + 1, total: status.steps })}
          </Note>
          <div style={{ fontSize: "20px", margin: "16px 0" }}>{instruction(status)}</div>
          <ProgressBar nProgress={Math.round(status.progress * 100)} nTransitionSec={0} />
          <LiveReadings live={status.live} />
          <ModalButtons>
            <DialogButton onClick={() => run(calibrationCancel)}>{t("Cancel")}</DialogButton>
          </ModalButtons>
        </>
      ) : phase === "review" ? (
        <>
          <div>
            {t("The new calibration is on. Check that each stick reaches the rim and comes back to the middle, and that the triggers go from 0 to 100%. Save keeps it across restarts.")}
          </div>
          <LiveReadings live={status.live} />
          <ModalButtons>
            <DialogButton disabled={busy} onClick={() => run(calibrationSave)}>{t("Save")}</DialogButton>
            <DialogButton disabled={busy} onClick={() => run(calibrationCancel)}>{t("Discard")}</DialogButton>
          </ModalButtons>
        </>
      ) : (
        <>
          <div>
            {status.saved ? t("A saved calibration is in use.") : t("Using the driver defaults.")}{" "}
            {t("Start walks each stick and trigger to its edge and back. Steam ignores the controller meanwhile, so use the touchscreen to cancel.")}
          </div>
          <LiveReadings live={status.live} />
          <ModalButtons>
            <DialogButton disabled={busy} onClick={() => run(calibrationStart)}>{t("Start")}</DialogButton>
            <DialogButton disabled={busy || !status.saved} onClick={() => run(calibrationReset)}>{t("Reset to Defaults")}</DialogButton>
            <DialogButton disabled={busy} onClick={() => closeModal?.()}>{t("Close")}</DialogButton>
          </ModalButtons>
        </>
      )}
      <Problem>{error}</Problem>
    </ModalRoot>
  );
}

export function Calibration() {
  // Hidden where the gamepad driver has no calibration parameters (an AYANEO or KONKR pad).
  const [available, setAvailable] = useState<boolean | null>(null);
  useEffect(() => {
    calibrationStatus()
      .then((status) => setAvailable(status.available))
      .catch(() => setAvailable(false));
  }, []);
  if (!available) return null;
  return (
    <PanelSection title={t("CALIBRATION")}>
      <PanelSectionRow>
        <ButtonItem
          layout="below"
          description={t("The sticks' center and range, and the triggers' travel.")}
          onClick={() => showModal(<CalibrationModal />)}
        >
          {t("Calibrate Controller")}
        </ButtonItem>
      </PanelSectionRow>
    </PanelSection>
  );
}
