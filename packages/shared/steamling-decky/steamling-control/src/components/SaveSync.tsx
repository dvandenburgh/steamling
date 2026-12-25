import { ButtonItem, PanelSection, PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { acceptDevice, setSync, syncStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { SyncStatus } from "../types";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { Info, Problem } from "./widgets";

// Syncthing pairing from a handheld: typing a 63-character device id with a gamepad is no fun,
// so the id is shown here for the PC side, and the PC's request shows up here to accept.
export function SaveSync() {
  const [sync, setSyncState] = useState<SyncStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [readError, setReadError] = useState("");
  const busyRef = useRef(false);
  busyRef.current = busy;
  const visible = useQamVisible();

  // Polled only while the menu is open; each poll asks Syncthing, so not too often.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    const refresh = async () => {
      if (busyRef.current) return;
      try {
        const next = await syncStatus();
        if (cancelled || busyRef.current) return;
        setSyncState(next);
        setReadError("");
      } catch (error) {
        if (!cancelled) setReadError(errorText(error));
      }
    };
    refresh();
    const timer = window.setInterval(refresh, 10000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [visible]);

  const run = async (action: () => Promise<SyncStatus>) => {
    if (busyRef.current) return;
    setBusy(true);
    setStatus("");
    try {
      setSyncState(await action());
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  if (sync && !sync.installed) return null;

  const connected = sync?.devices.filter((d) => d.connected).length ?? 0;
  const description = () => {
    if (!sync) return readError || t("Checking…");
    if (!sync.on) return t("Keeps ~/Emulation/Saves and States the same here and on your PC, with Syncthing.");
    if (!sync.running) return t("Starting…");
    if (!sync.devices.length) return t("On your PC, open Syncthing, choose Add Remote Device and pick this handheld. Then accept the PC here.");
    if (sync.devices.length === 1) return connected ? t("Connected to your paired device.") : t("Your paired device can't be reached right now.");
    return t("{n} of {total} paired devices connected.", { n: connected, total: sync.devices.length });
  };

  return (
    <PanelSection title={t("SAVE SYNC")}>
      <PanelSectionRow>
        <ToggleField
          label={t("Sync Emulator Saves")}
          description={description()}
          checked={!!sync?.on}
          disabled={busy || !sync}
          onChange={(on: boolean) => run(() => setSync(on))}
        />
      </PanelSectionRow>
      {sync?.pending.map((p) => (
        <PanelSectionRow key={p.id}>
          <ButtonItem
            layout="below"
            disabled={busy}
            description={t("Wants to share saves with this handheld. Its ID starts with {id}, and it's at {address}.", {
              id: p.id.slice(0, 7),
              address: p.address.replace(/:\d+$/, ""),
            })}
            onClick={() => run(() => acceptDevice(p.id))}
          >
            {t("Accept {name}", { name: p.name })}
          </ButtonItem>
        </PanelSectionRow>
      ))}
      {sync?.on && sync.deviceId ? <Info label={t("This Handheld's Device ID")} description={sync.deviceId} /> : null}
      <Problem>{status}</Problem>
    </PanelSection>
  );
}
