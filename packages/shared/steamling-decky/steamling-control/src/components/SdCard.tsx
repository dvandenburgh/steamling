import { ButtonItem, ConfirmModal, Field, PanelSection, PanelSectionRow, TextField, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { detectSdcard, formatSdcard } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { SdcardInfo } from "../types";
import { t } from "../i18n";
import { Info } from "./widgets";
import { errorText } from "../lib/util";

function cardSummary(card: SdcardInfo | null) {
  if (!card) return t("Checking…");
  if (!card.present) return t("No SD card detected");
  if (card.bootDisk) return t("Running from this card, so it can't be formatted");
  const size = card.sizeBytes ? `${(card.sizeBytes / 1e9).toFixed(1)} GB` : "";
  const state = card.fstype === "ext4" ? (card.mountpoint ? t("mounted") : "") : t("not formatted for Steam");
  return [card.label || t("unlabeled"), size, card.fstype || t("no filesystem"), state].filter(Boolean).join(" · ");
}

// closeModal must not be forwarded to ConfirmModal: its OK handler would close the dialog
// at once, and it has to stay open until the format finishes.
function FormatConfirmModal({ summary, onConfirm, closeModal }: { summary: string; onConfirm: () => Promise<void>; closeModal?: () => void }) {
  const [text, setText] = useState("");
  const [running, setRunning] = useState(false);
  const armedRef = useRef(false);
  const runningRef = useRef(false);
  armedRef.current = text.trim().toLowerCase() === "format";
  runningRef.current = running;
  const start = async () => {
    if (!armedRef.current || runningRef.current) return;
    setRunning(true);
    await onConfirm();
    closeModal?.();
  };
  return (
    <ConfirmModal
      strTitle={t("Format SD Card")}
      strDescription={
        running
          ? t("Formatting. This can take a minute; don't remove the card.")
          : t("This erases ALL data on the card ({summary}) and formats it for Steam. Type \"format\" and press Enter to confirm.", { summary })
      }
      strOKButtonText={running ? t("Formatting…") : t("Erase and Format")}
      bDestructiveWarning={true}
      bOKDisabled={!armedRef.current || running}
      bCancelDisabled={running}
      bDisableBackgroundDismiss={true}
      bHideCloseIcon={true}
      onCancel={() => {
        if (!runningRef.current) closeModal?.();
      }}
      onOK={start}
    >
      {!running ? (
        <TextField
          value={text}
          focusOnMount={true}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") start();
          }}
        />
      ) : null}
    </ConfirmModal>
  );
}

export function SdCard() {
  const [card, setCard] = useState<SdcardInfo | null>(null);
  const [label, setLabel] = useState("SDCARD");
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
        const next = await detectSdcard();
        if (cancelled || busyRef.current) return;
        setCard(next);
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

  const runFormat = async () => {
    if (busyRef.current) return;
    setBusy(true);
    setStatus("");
    try {
      const next = await formatSdcard(label);
      setCard(next);
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy(false);
    }
  };
  const confirmFormat = () => showModal(<FormatConfirmModal summary={cardSummary(card)} onConfirm={runFormat} />);

  return (
    <PanelSection title={t("SD CARD")}>
      <Field label={t("Card")} description={card ? cardSummary(card) : readError || cardSummary(card)} />
      <PanelSectionRow>
        <TextField
          label={t("Label")}
          value={label}
          disabled={busy || !card?.present || !!card?.bootDisk}
          onChange={(event) => setLabel(event.target.value.replace(/[^A-Za-z0-9_-]/g, "").slice(0, 16))}
        />
      </PanelSectionRow>
      <PanelSectionRow>
        <ButtonItem layout="below" disabled={!card?.present || busy || !!card?.bootDisk} onClick={confirmFormat}>
          {busy ? t("Formatting…") : t("Format SD Card")}
        </ButtonItem>
      </PanelSectionRow>
      {status ? <Info label={t("Error")} description={status} /> : null}
    </PanelSection>
  );
}
