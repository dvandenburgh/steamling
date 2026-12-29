import { ButtonItem, ConfirmModal, PanelSection, PanelSectionRow, TextField, ToggleField, showModal } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { detectSdcard, formatSdcard, setCardFolders } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { CardFolders, SdcardInfo } from "../types";
import { t } from "../i18n";
import { Info, Problem } from "./widgets";
import { currentGame } from "../lib/games";
import { errorText } from "../lib/util";

const cardSize = (card: SdcardInfo) => (card.sizeBytes ? `${(card.sizeBytes / 1e9).toFixed(0)} GB` : "");

// Tenths only matter once it's nearly full.
const freeSize = (bytes: number) => `${(bytes / 1e9).toFixed(bytes < 1e10 ? 1 : 0)} GB`;

const cardSpace = (card: SdcardInfo) =>
  card.freeBytes == null ? cardSize(card) : t("{free} free of {size}", { free: freeSize(card.freeBytes), size: cardSize(card) });

function cardState(card: SdcardInfo) {
  if (card.fstype === "ext4") return card.mountpoint ? t("Ready for Steam games.") : t("Formatted for Steam, but not in use.");
  return card.fstype ? t("Formatted as {fstype}, which Steam can't use.", { fstype: card.fstype }) : t("Not formatted yet.");
}

function foldersState({ on, here, card, busy, note }: CardFolders) {
  const left = on ? card : here;
  if (busy) return on ? t("Moving {name}. {left} to go.", { name: busy, left }) : t("Moving {name} back to the card. {left} to go.", { name: busy, left });
  if (note === "saves") return t("Some saves couldn't be copied to the card. Is it full?");
  if (left && note === "room") return t("The handheld is too full for {left} more.", { left });
  if (left && note === "failed") return t("{left} couldn't be moved. They work where they are.", { left });
  if (left) return t("{left} to go, while no game is running.", { left });
  return on ? t("Games on the card start faster. Saves are copied to it when you close a game.") : t("They're on the card, with the games.");
}

const cardSummary = (card: SdcardInfo) =>
  [card.label || t("no name"), cardSize(card), card.fstype].filter(Boolean).join(", ");

// closeModal must not be forwarded to ConfirmModal: its OK handler would close the dialog
// at once, and it has to stay open until the format finishes.
function FormatConfirmModal({ summary, folders, onConfirm, closeModal }: { summary: string; folders: boolean; onConfirm: (label: string) => Promise<void>; closeModal?: () => void }) {
  const [label, setLabel] = useState("SDCARD");
  const [text, setText] = useState("");
  const [running, setRunning] = useState(false);
  const armedRef = useRef(false);
  const runningRef = useRef(false);
  armedRef.current = text.trim().toLowerCase() === "format";
  runningRef.current = running;
  const start = async () => {
    if (!armedRef.current || runningRef.current) return;
    setRunning(true);
    await onConfirm(label);
    closeModal?.();
  };
  return (
    <ConfirmModal
      strTitle={t("Format SD Card")}
      strDescription={
        running
          ? t("Formatting. This can take a minute; don't remove the card.")
          : folders
            ? t("This erases everything on the card ({summary}), and its games' Windows folders on the handheld. Saves that aren't in Steam Cloud are lost.", { summary })
            : t("This erases everything on the card ({summary}) and formats it for Steam.", { summary })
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
        <>
          <TextField
            label={t("Name")}
            value={label}
            onChange={(event) => setLabel(event.target.value.replace(/[^A-Za-z0-9_-]/g, "").slice(0, 16))}
          />
          <TextField
            label={t("Type \"format\" to confirm")}
            value={text}
            focusOnMount={true}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") start();
            }}
          />
        </>
      ) : null}
    </ConfirmModal>
  );
}

export function SdCard() {
  const [card, setCard] = useState<SdcardInfo | null>(null);
  const [busy, setBusy] = useState<"" | "format" | "folders">("");
  const [status, setStatus] = useState("");
  const [readError, setReadError] = useState("");
  const busyRef = useRef(false);
  busyRef.current = busy !== "";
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

  const runFormat = async (label: string) => {
    if (busyRef.current) return;
    setBusy("format");
    setStatus("");
    try {
      const next = await formatSdcard(label);
      setCard(next);
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy("");
    }
  };
  const keepFolders = async (on: boolean) => {
    if (busyRef.current) return;
    setBusy("folders");
    setStatus("");
    setCard((shown) => (shown?.folders ? { ...shown, folders: { ...shown.folders, on } } : shown));
    try {
      setCard(await setCardFolders(on));
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy("");
    }
  };
  const confirmFormat = () => {
    if (!card) return;
    // A game that has files open on the card stops the format halfway, with the card already erased.
    const game = currentGame();
    setStatus(game ? t("Close {name} first.", { name: game.name }) : "");
    if (!game) showModal(<FormatConfirmModal summary={cardSummary(card)} folders={!!card.folders?.here} onConfirm={runFormat} />);
  };

  // Nothing to name or format without a card, or on the one Steamling is running from.
  const formattable = !!card?.present && !card.bootDisk;
  return (
    <PanelSection title={t("SD CARD")}>
      {formattable ? (
        <>
          <Info label={card.label || t("No name")} value={cardSpace(card)} description={cardState(card)} />
          {card.mountpoint && card.folders ? (
            <PanelSectionRow>
              <ToggleField
                label={t("Windows Folders on the Handheld")}
                description={foldersState(card.folders)}
                checked={card.folders.on}
                disabled={busy !== ""}
                onChange={keepFolders}
              />
            </PanelSectionRow>
          ) : null}
          <PanelSectionRow>
            <ButtonItem layout="below" description={t("Erases everything on it.")} disabled={busy !== ""} onClick={confirmFormat}>
              {busy === "format" ? t("Formatting…") : t("Format SD Card")}
            </ButtonItem>
          </PanelSectionRow>
        </>
      ) : (
        <Info
          label={!card
            ? readError || t("Checking…")
            : card.present
              ? t("Steamling runs from this card, so it can't be formatted here.")
              : t("No SD card in the slot")}
        />
      )}
      <Problem>{status}</Problem>
    </PanelSection>
  );
}
