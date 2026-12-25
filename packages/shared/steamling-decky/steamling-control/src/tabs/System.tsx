import { ButtonItem, ConfirmModal, PanelSection, PanelSectionRow, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { About } from "../components/About";
import { GameMode } from "../components/GameMode";
import { PanelCalibration } from "../components/PanelCalibration";
import { checkUpdates, rebootSystem, snapshotStatus, startRollback, startUpdate, updateStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { SnapshotStatus, UpdateInfo, UpdateStatus } from "../types";
import { t } from "../i18n";
import { currentGame } from "../lib/games";
import { errorText, formatDate } from "../lib/util";
import { Info, Problem } from "../components/widgets";

const SHOWN_UPDATES = 8;

// Decimal gigabytes, the unit the SD card's size and every storage label use.
const gb = (bytes: number) => (bytes / 1e9).toFixed(1);

// Package names as a list to read: "mesa, steamlingd and 3 more". What a snapshot has is
// "mesa steamlingd (+3 more)".
const namesOf = (targets: string) => {
  const [, names, more] = targets.match(/^(.*?)(?: \(\+(\d+) more\))?$/) ?? [];
  return listed((names ?? "").split(/\s+/), Number(more ?? 0));
};
const listed = (names: string[], more: number) =>
  names.join(", ") + (more > 0 ? " " + t("and {n} more", { n: more }) : "");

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
          t("Restores the system to how it was before the update of {date}{targets}. Games and saves are kept. What you changed in Governor since then is undone too.", {
            date: formatDate(lastSnapshot.created),
            targets: lastSnapshot.targets ? ` (${namesOf(lastSnapshot.targets)})` : "",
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
  const confirmReboot = () => {
    const game = currentGame();
    if (!game) return reboot();
    showModal(
      <ConfirmModal
        strTitle={t("Restart Now")}
        strDescription={t("{name} is running. Unsaved progress in it is lost.", { name: game.name })}
        strOKButtonText={t("Restart")}
        onOK={reboot}
      />
    );
  };

  const finished = !running && status?.exitCode !== null && status?.exitCode !== undefined;
  const updated = finished && status!.exitCode === 0;
  const rolledBack = rollbackDone || !!snap?.rollbackPending;
  const waiting = running ? [] : updates ?? [];
  const lead = updates === null
    ? undefined
    : updates.length === 0
      ? t("Steamling is up to date.")
      : t("{n} waiting: {names}", {
          n: updates.length,
          names: listed(updates.slice(0, SHOWN_UPDATES).map((update) => update.name), updates.length - SHOWN_UPDATES),
        });
  const restartNow = (description: string) => (
    <PanelSectionRow>
      <ButtonItem layout="below" description={description} onClick={confirmReboot}>{t("Restart Now")}</ButtonItem>
    </PanelSectionRow>
  );

  return (
    <>
      <PanelSection title={t("UPDATES")}>
        {(updated || snap?.rebootRequired) && !running && !rolledBack ? restartNow(t("An update is installed. Restart to finish it.")) : null}
        {rolledBack ? null : waiting.length > 0 ? (
          <PanelSectionRow>
            <ButtonItem layout="below" description={lead} disabled={busyRef.current} onClick={confirmStart}>{t("Install Updates")}</ButtonItem>
          </PanelSectionRow>
        ) : null}
        {rolledBack ? (
          <Info label={t("Waiting for a restart")} description={t("The rollback below has to finish before anything can be updated.")} />
        ) : running ? (
          <Info label={t("Updating…")} description={t("Safe to close this menu. Don't turn the handheld off.")} />
        ) : (
          <PanelSectionRow>
            <ButtonItem layout="below" description={waiting.length > 0 ? undefined : lead} disabled={busyRef.current} onClick={check}>
              {checking ? t("Checking…") : t("Check for Updates")}
            </ButtonItem>
          </PanelSectionRow>
        )}
        {finished && !updated ? <Problem>{t("The update failed (code {code}). The log says why.", { code: status!.exitCode ?? "" })}</Problem> : null}
        {(running || (finished && !updated)) && status?.log ? (
          <Info label={t("Log")} description={<div className="steamling-log">{status.log}</div>} />
        ) : null}
        <Problem>{error}</Problem>
      </PanelSection>
      {snap?.supported ? (
        <PanelSection title={t("ROLLBACK")}>
          {rolledBack ? (
            restartNow(t("The system is rolled back. Restart to finish it."))
          ) : onLastSnapshot ? (
            <Info
              label={t("Rolled Back")}
              description={t("The update of {date} is undone. The next one takes a new snapshot to go back to.", { date: formatDate(lastSnapshot!.created) })}
            />
          ) : lastSnapshot ? (
            <PanelSectionRow>
              <ButtonItem
                layout="below"
                description={lastSnapshot.targets
                  ? t("Undoes the update of {date}: {names}.", { date: formatDate(lastSnapshot.created), names: namesOf(lastSnapshot.targets) })
                  : t("Undoes the update of {date}.", { date: formatDate(lastSnapshot.created) })}
                disabled={busyRef.current}
                onClick={confirmRollback}
              >
                {rollingBack ? t("Rolling back…") : t("Roll Back Last Update")}
              </ButtonItem>
            </PanelSectionRow>
          ) : (
            <Info label={t("No snapshots yet")} description={t("Every update takes one first.")} />
          )}
          {snap.lowSpace ? (
            <Problem>{t("Only {n} GB free, so the next update may not take a snapshot.", { n: gb(snap.freeBytes) })}</Problem>
          ) : null}
          <Problem>{rollbackError}</Problem>
        </PanelSection>
      ) : null}
      <PanelCalibration />
      <GameMode />
      <About />
    </>
  );
}
