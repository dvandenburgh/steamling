import { ButtonItem, ConfirmModal, Field, PanelSection, PanelSectionRow, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { About } from "../components/About";
import { MenuWidthSetting } from "../components/MenuWidth";
import { PanelCalibration } from "../components/PanelCalibration";
import { checkUpdates, rebootSystem, snapshotStatus, startRollback, startUpdate, updateStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { SnapshotStatus, UpdateInfo, UpdateStatus } from "../types";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { Info } from "../components/widgets";

const SHOWN_UPDATES = 8;

// Decimal gigabytes, the unit the SD card's size and every storage label use.
const gb = (bytes: number) => (bytes / 1e9).toFixed(1);

// Snapshot metadata stores ISO-8601 UTC; shown in local time, with the month as a word so the
// day and month can't be read the wrong way round.
const fmtDate = (iso: string) => {
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
};

// Occasional upkeep: updates and rollback, the set-once screen and menu settings, and what is
// installed.
export function System() {
  const [updates, setUpdates] = useState<UpdateInfo[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [snap, setSnap] = useState<SnapshotStatus | null>(null);
  const [rollingBack, setRollingBack] = useState(false);
  const [rollbackDone, setRollbackDone] = useState(false);
  const [error, setError] = useState("");
  const [rollbackError, setRollbackError] = useState("");
  const busyRef = useRef(false);
  const running = !!status?.running;
  busyRef.current = checking || running || rollingBack;
  const visible = useQamVisible();

  const refreshSnap = () => snapshotStatus().then(setSnap).catch(() => {});

  // Re-attach to an update that survived a QAM close (or a Steam restart), on every open.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    updateStatus()
      .then((next) => {
        if (!cancelled && (next.running || next.exitCode !== null)) setStatus(next);
      })
      .catch(() => {});
    refreshSnap();
    return () => {
      cancelled = true;
    };
  }, [visible]);

  // The update itself runs on regardless; only the progress display stops while hidden.
  useEffect(() => {
    if (!running || !visible) return;
    const timer = window.setInterval(async () => {
      try {
        const next = await updateStatus();
        setStatus(next);
        if (!next.running) {
          if (next.exitCode === 0) setUpdates([]);
          refreshSnap(); // a finished transaction changes snapshots + reboot-required
        }
      } catch (err) {
        setError(errorText(err));
      }
    }, 2000);
    return () => window.clearInterval(timer);
  }, [running, visible]);

  const check = async () => {
    if (busyRef.current) return;
    setChecking(true);
    setError("");
    try {
      setUpdates(await checkUpdates());
    } catch (err) {
      setError(errorText(err));
    } finally {
      setChecking(false);
    }
  };

  const start = async () => {
    if (busyRef.current) return;
    setError("");
    try {
      setStatus(await startUpdate());
    } catch (err) {
      setError(errorText(err));
    }
  };
  const confirmStart = () =>
    showModal(
      <ConfirmModal
        strTitle={t("Install Updates")}
        strDescription={t("Downloads and installs all available system updates. Keep the device powered; a running game may stutter. Restart after it finishes.")}
        strOKButtonText={t("Install")}
        onOK={start}
      />
    );

  const lastSnapshot = snap?.supported && snap.snapshots.length > 0 ? snap.snapshots[snap.snapshots.length - 1] : null;
  // Already rolled back onto the latest snapshot: another rollback would be a no-op,
  // so hide the button until the next update (which clears the marker + snapshots anew).
  const onLastSnapshot = !!(snap?.rolledBack && lastSnapshot && snap.rolledBack.fromSnapshot === lastSnapshot.id);

  const rollBack = async () => {
    if (busyRef.current || !lastSnapshot) return;
    setRollbackError("");
    setRollingBack(true);
    try {
      setSnap(await startRollback(lastSnapshot.id));
      setRollbackDone(true);
    } catch (err) {
      setRollbackError(errorText(err));
    } finally {
      setRollingBack(false);
    }
  };
  const confirmRollback = () => {
    if (!lastSnapshot) return;
    showModal(
      <ConfirmModal
        strTitle={t("Roll Back Last Update")}
        strDescription={
          t("Restores the system to how it was before the update of {date}{targets}. Games, saves and settings are kept.", {
            date: fmtDate(lastSnapshot.created),
            targets: lastSnapshot.targets ? ` (${lastSnapshot.targets})` : "",
          }) +
          (lastSnapshot.kernel ? " " + t("The previous kernel is restored too.") : "") +
          " " + t("Restart after it completes.")
        }
        strOKButtonText={t("Roll Back")}
        onOK={rollBack}
      />
    );
  };
  const reboot = () => rebootSystem().catch((err) => setError(errorText(err)));

  const finished = !running && status?.exitCode !== null && status?.exitCode !== undefined;
  const summary = updates === null
    ? t("Not checked yet")
    : updates.length === 0
      ? t("System is up to date")
      : updates.length === 1
        ? t("1 update available")
        : t("{n} updates available", { n: updates.length });

  return (
    <>
      <PanelSection title={t("SYSTEM UPDATES")}>
        {!running ? <Field label={t("Status")} description={summary} /> : null}
        {!running && updates && updates.length > 0 ? (
          <div className="steamling-note">
            {updates.slice(0, SHOWN_UPDATES).map((update) => (
              <div key={update.name}>{`${update.name} ${update.current} → ${update.latest}`}</div>
            ))}
            {updates.length > SHOWN_UPDATES ? <div>{t("…and {n} more", { n: updates.length - SHOWN_UPDATES })}</div> : null}
          </div>
        ) : null}
        <PanelSectionRow>
          <ButtonItem layout="below" disabled={busyRef.current} onClick={check}>
            {checking ? t("Checking…") : t("Check for Updates")}
          </ButtonItem>
        </PanelSectionRow>
        {!running && updates && updates.length > 0 ? (
          <PanelSectionRow>
            <ButtonItem layout="below" disabled={busyRef.current} onClick={confirmStart}>{t("Install Updates")}</ButtonItem>
          </PanelSectionRow>
        ) : null}
        {running ? <Field label={t("Updating…")} description={t("Safe to close this menu. Do not power off.")} /> : null}
        {finished ? (
          <Field
            label={status!.exitCode === 0 ? t("Update Complete") : t("Update Failed (code {code})", { code: status!.exitCode ?? "" })}
            description={status!.exitCode === 0 ? t("Restart to finish applying updates") : t("See the log below")}
          />
        ) : null}
        {finished && status!.exitCode === 0 ? (
          <PanelSectionRow>
            <ButtonItem layout="below" onClick={reboot}>{t("Restart Now")}</ButtonItem>
          </PanelSectionRow>
        ) : null}
        {(running || (finished && status!.exitCode !== 0)) && status?.log ? (
          <Info label={t("Log")} description={<div className="steamling-log">{status.log}</div>} />
        ) : null}
        {error ? <Info label={t("Error")} description={error} /> : null}
      </PanelSection>
      {snap?.supported ? (
        <PanelSection title={t("ROLLBACK")}>
          {snap.rolledBack && !rollbackDone ? (
            <Field
              label={t("System Was Rolled Back")}
              description={t("Restored from snapshot {id} ({date}).", { id: snap.rolledBack.fromSnapshot, date: fmtDate(snap.rolledBack.ts) }) +
                (onLastSnapshot ? " " + t("Rollback will be available again after the next update.") : "")}
            />
          ) : null}
          {rollbackDone ? (
            <>
              <Field label={t("Rolled Back")} description={t("Restart to finish switching to the restored system")} />
              <PanelSectionRow>
                <ButtonItem layout="below" onClick={reboot}>{t("Restart Now")}</ButtonItem>
              </PanelSectionRow>
            </>
          ) : onLastSnapshot ? null : lastSnapshot ? (
            <>
              <Field label={t("Last Snapshot")} description={`${fmtDate(lastSnapshot.created)}${lastSnapshot.targets ? ` (${lastSnapshot.targets})` : ""}`} />
              <PanelSectionRow>
                <ButtonItem layout="below" disabled={busyRef.current} onClick={confirmRollback}>
                  {rollingBack ? t("Rolling back…") : t("Roll Back Last Update")}
                </ButtonItem>
              </PanelSectionRow>
            </>
          ) : (
            <Field label={t("No Snapshots Yet")} description={t("One is taken automatically before every update")} />
          )}
          {rollbackError ? <Info label={t("Rollback Error")} description={rollbackError} /> : null}
          <Info
            label={t("Storage")}
            description={t("{n} GB free", { n: gb(snap.freeBytes) }) + (snap.lowSpace ? ". " + t("Running low, so snapshots may be skipped") : "")}
          />
        </PanelSection>
      ) : null}
      <PanelSection title={t("DISPLAY")}>
        <PanelCalibration />
        <MenuWidthSetting />
      </PanelSection>
      <About />
    </>
  );
}
