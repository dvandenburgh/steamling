import { ButtonItem, DialogButton, Field, Focusable, ModalRoot, PanelSection, PanelSectionRow, ProgressBar, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { calibrationCancel, calibrationReset, calibrationSave, calibrationStart, calibrationStatus } from "../backend";
import type { CalibrationLive, CalibrationStatus } from "../types";
import { t } from "../i18n";
import { ModalTitle } from "./widgets";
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

function Bar({ label, value, signed }: { label: string; value: number; signed?: boolean }) {
  const pct = Math.round((signed ? (value + 1) / 2 : value) * 100);
  return (
    <div style={{ display: "flex", alignItems: "center", gap: "8px", marginBottom: "4px" }}>
      <div style={{ width: "120px", fontSize: "12px" }}>{label}</div>
      <div style={{ flex: 1 }}>
        <ProgressBar nProgress={pct} nTransitionSec={0} />
      </div>
      <div style={{ width: "48px", textAlign: "right", fontSize: "12px" }}>
        {signed ? `${Math.round(value * 100)}` : `${pct}%`}
      </div>
    </div>
  );
}

function LiveBars({ live }: { live?: CalibrationLive }) {
  if (!live) return null;
  return (
    <div style={{ margin: "8px 0" }}>
      <Bar label={t("Left Stick X")} value={live.lx} signed />
      <Bar label={t("Left Stick Y")} value={live.ly} signed />
      <Bar label={t("Right Stick X")} value={live.rx} signed />
      <Bar label={t("Right Stick Y")} value={live.ry} signed />
      <Bar label={t("Left Trigger")} value={live.lt} />
      <Bar label={t("Right Trigger")} value={live.rt} />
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
          <div style={{ fontSize: "12px", opacity: 0.7 }}>
            {t("Step {n} of {total}. The controller is paused for Steam until this finishes.", { n: status.step + 1, total: status.steps })}
          </div>
          <div style={{ fontSize: "20px", margin: "16px 0" }}>{instruction(status)}</div>
          <ProgressBar nProgress={Math.round(status.progress * 100)} nTransitionSec={0} />
          <LiveBars live={status.live} />
          <Focusable style={{ display: "flex", gap: "8px", marginTop: "12px" }}>
            <DialogButton onClick={() => run(calibrationCancel)}>{t("Cancel (touch)")}</DialogButton>
          </Focusable>
        </>
      ) : phase === "review" ? (
        <>
          <div>
            {t("Calibration applied. Check the sticks and triggers below: a full push should read 100 at the edge and 0 at rest. Save keeps it across reboots.")}
          </div>
          <LiveBars live={status.live} />
          <Focusable style={{ display: "flex", gap: "8px", marginTop: "12px" }}>
            <DialogButton disabled={busy} onClick={() => run(calibrationSave)}>{t("Save")}</DialogButton>
            <DialogButton disabled={busy} onClick={() => run(calibrationCancel)}>{t("Discard")}</DialogButton>
          </Focusable>
        </>
      ) : (
        <>
          <div>
            {status.saved ? t("A saved calibration is in use.") : t("Using the driver defaults.")}{" "}
            {t("Start walks each stick and trigger to its edge and back. The controller is paused for Steam while it runs; Cancel works by touch.")}
          </div>
          <LiveBars live={status.live} />
          <Focusable style={{ display: "flex", gap: "8px", marginTop: "12px" }}>
            <DialogButton disabled={busy} onClick={() => run(calibrationStart)}>{t("Start")}</DialogButton>
            <DialogButton disabled={busy} onClick={() => run(calibrationReset)}>{t("Reset to Defaults")}</DialogButton>
            <DialogButton disabled={busy} onClick={() => closeModal?.()}>{t("Close")}</DialogButton>
          </Focusable>
        </>
      )}
      {error ? <div style={{ marginTop: "8px", color: "#ff8080" }}>{error}</div> : null}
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
      <Field label={t("Sticks and Triggers")} description={t("Stick center and range, trigger travel")} />
      <PanelSectionRow>
        <ButtonItem layout="below" onClick={() => showModal(<CalibrationModal />)}>
          {t("Calibrate Controller")}
        </ButtonItem>
      </PanelSectionRow>
    </PanelSection>
  );
}
