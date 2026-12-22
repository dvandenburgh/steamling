import { PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { setUsbTransfer, usbTransferStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { UsbTransferStatus } from "../types";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { Problem } from "./widgets";

/** The cable half of the FILE TRANSFER section. */
export function UsbTransfer() {
  const [usb, setUsb] = useState<UsbTransferStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [readError, setReadError] = useState("");
  const busyRef = useRef(false);
  busyRef.current = busy;
  const visible = useQamVisible();

  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    usbTransferStatus()
      .then((next) => {
        if (cancelled || busyRef.current) return;
        setUsb(next);
        setReadError("");
      })
      .catch((error) => {
        if (!cancelled) setReadError(errorText(error));
      });
    return () => {
      cancelled = true;
    };
  }, [visible]);

  const run = async (on: boolean) => {
    if (busyRef.current) return;
    setBusy(true);
    setStatus("");
    try {
      setUsb(await setUsbTransfer(on));
    } catch (error) {
      setStatus(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  if (usb && !usb.available) return null;

  return (
    <>
      <PanelSectionRow>
        <ToggleField
          label={t("USB File Transfer")}
          description={!usb
            ? readError || t("Checking…")
            : usb.on
              ? t("Plug into a computer and open \"Steamling\". Controllers and hubs on the port don't work until you turn this off or restart.")
              : t("Copy files over a cable, the way a phone does.")}
          checked={!!usb?.on}
          disabled={busy || !usb}
          onChange={(on: boolean) => run(on)}
        />
      </PanelSectionRow>
      <Problem>{status}</Problem>
    </>
  );
}
