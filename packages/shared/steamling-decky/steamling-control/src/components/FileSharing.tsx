import { ButtonItem, ConfirmModal, Field, PanelSection, PanelSectionRow, ToggleField, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { installSamba, setShare, shareStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { ShareStatus } from "../types";
import { t } from "../i18n";
import { errorText } from "../lib/util";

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

  const summary = () => {
    if (status) return status;
    if (!share) return readError || t("Checking…");
    if (!share.installed) return t("Samba isn't installed (a 7.4 MB download)");
    if (share.on) return t("On: open smb://steamling.local and connect as Guest");
    return t("Off: your home folder isn't shared");
  };

  return (
    <PanelSection title={t("FILE SHARING")}>
      <Field label={t("Network Share")} description={summary()} />
      {share && !share.installed ? (
        <PanelSectionRow>
          <ButtonItem layout="below" disabled={busy} onClick={() => run(installSamba)}>
            {busy ? t("Installing…") : t("Install Samba")}
          </ButtonItem>
        </PanelSectionRow>
      ) : (
        <PanelSectionRow>
          <ToggleField
            label={t("Share My Home Folder")}
            description={t("Drag files straight onto the device from another computer")}
            checked={!!share?.on}
            disabled={busy || !share?.installed}
            onChange={(on: boolean) => {
              if (busyRef.current) return;
              if (on) showModal(<ShareConfirmModal onConfirm={() => run(() => setShare(true))} />);
              else run(() => setShare(false));
            }}
          />
        </PanelSectionRow>
      )}
    </PanelSection>
  );
}
