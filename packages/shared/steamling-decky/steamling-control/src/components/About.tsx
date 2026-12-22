import { PanelSection } from "@decky/ui";
import { useEffect, useState } from "react";
import { deviceInfo } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import type { DeviceInfo } from "../types";
import { t } from "../i18n";
import { Info, Problem } from "./widgets";
import { errorText } from "../lib/util";

export function About() {
  const [info, setInfo] = useState<DeviceInfo | null>(null);
  const [error, setError] = useState("");
  const visible = useQamVisible();

  // Once per open: the bootloader check reads both ABL slots, so it is not polled.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    deviceInfo()
      .then((next) => {
        if (!cancelled) setInfo(next);
      })
      .catch((err) => {
        if (!cancelled) setError(errorText(err));
      });
    return () => {
      cancelled = true;
    };
  }, [visible]);

  return (
    <PanelSection title={t("ABOUT")}>
      <Info label={t("Steamling OS")} value={info?.osVersion ?? "…"} />
      <Info label={t("Kernel")} value={info?.kernel ?? "…"} />
      {info?.bootloader ? <Info label={t("Bootloader")} value={info.bootloader} /> : null}
      <Problem>{error}</Problem>
    </PanelSection>
  );
}
