import { PanelSectionRow, ToggleField } from "@decky/ui";
import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { gyroStatus, setGyro } from "../backend";
import { t } from "../i18n";
import type { GyroStatus } from "../types";
import { errorText } from "../lib/util";
import { Problem } from "./widgets";

/** The gyro row, or null on a handheld without a switch for it. Off or on means restarting
 * InputPlumber, so the controller drops out for a second. */
export function useGyro(): ReactNode {
  const [status, setStatus] = useState<GyroStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    gyroStatus().then(setStatus).catch(() => {});
  }, []);

  if (!status?.available) return null;

  const toggle = (enabled: boolean) => {
    setError("");
    setBusy(true);
    setStatus({ ...status, enabled });
    setGyro(enabled)
      .then(setStatus)
      .catch((err) => {
        setError(errorText(err));
        gyroStatus().then(setStatus).catch(() => {});
      })
      .finally(() => setBusy(false));
  };

  return (
    <>
      <PanelSectionRow>
        <ToggleField
          label={t("Gyro")}
          description={t("Tilt aiming, set up per game in Steam's controller settings. Switching it restarts the controller for a moment.")}
          checked={status.enabled}
          disabled={busy}
          onChange={toggle}
        />
      </PanelSectionRow>
      <Problem>{error}</Problem>
    </>
  );
}
