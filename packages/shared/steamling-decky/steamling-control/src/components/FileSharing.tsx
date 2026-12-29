import { ButtonItem, ConfirmModal, PanelSectionRow, ToggleField, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { installSamba, setShare, shareStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { ShareStatus } from "../types";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { Problem } from "./widgets";

// The share is guest-writable and covers the whole home folder, so the trade is spelled out
// rather than buried: same warning the Steamling Tools menu shows before it flips the switch.
function ShareConfirmModal({ onConfirm, closeModal }: { onConfirm: () => Promise<void>; closeModal?: () => void }) {
  const [running, setRunning] = useState(false);
  const runningRef = useRef(false);
  runningRef.current = running;
  const start = async () => {
    if (runningRef.current) return;
    setRunning(true);
    await onConfirm();
    closeModal?.();
  };
  return (
    <ConfirmModal
      strTitle={t("Share Files over the Network")}
      strDescription={
        running
          ? t("Starting…")
          : t("Anyone on the same network can read and write every file in your home folder: games, saves and emulator settings, but also your Steam login and SSH keys. There is no password. Only turn this on at home.")
      }
      strOKButtonText={running ? t("Starting…") : t("Turn On Sharing")}
      bDestructiveWarning={true}
      bOKDisabled={running}
      bCancelDisabled={running}
      bDisableBackgroundDismiss={true}
      onCancel={() => {
        if (!runningRef.current) closeModal?.();
      }}
      onOK={start}
    />
  );
}

/** The network half of the FILE TRANSFER section. */
export function FileSharing() {
  const [share, setShareState] = useState<ShareStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [readError, setReadError] = useState("");
  const busyRef = useRef(false);
  busyRef.current = busy;
  const visible = useQamVisible();

  // Polled only while the menu is open; reopening refreshes at once.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    const refresh = async () => {
      if (busyRef.current) return;
      try {
        const next = await shareStatus();
        if (cancelled || busyRef.current) return;
        setShareState(next);
        setReadError("");
      } catch (error) {
        if (!cancelled) setReadError(errorText(error));
      }
    };
    refresh();
    const timer = window.setInterval(refresh, 5000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [visible]);

  const run = async (action: () => Promise<ShareStatus>) => {
    if (busyRef.current) return;
    setBusy(true);
    setStatus("");
    try {
      setShareState(await action());
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const checking = readError || t("Checking…");
  return (
    <>
      {share && !share.installed ? (
        <PanelSectionRow>
          <ButtonItem
            layout="below"
            description={t("Adds Samba, a 7.4 MB download, and installs any updates that are waiting. Nothing is shared until you turn it on.")}
            disabled={busy}
            onClick={() => run(installSamba)}
          >
            {busy ? t("Installing…") : t("Install File Sharing")}
          </ButtonItem>
        </PanelSectionRow>
      ) : (
        <PanelSectionRow>
          <ToggleField
            label={t("Share My Home Folder")}
            description={!share
              ? checking
              : share.on
                ? t("Open smb://steamling.local on another computer and connect as Guest.")
                : t("Copy files from another computer on your network.")}
            checked={!!share?.on}
            disabled={busy || !share}
            onChange={(on: boolean) => {
              if (busyRef.current) return;
              if (on) showModal(<ShareConfirmModal onConfirm={() => run(() => setShare(true))} />);
              else run(() => setShare(false));
            }}
          />
        </PanelSectionRow>
      )}
      <Problem>{status}</Problem>
    </>
  );
}
