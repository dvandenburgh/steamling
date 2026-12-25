import { PanelSection, PanelSectionRow, ToggleField } from "@decky/ui";
import { useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { setLed, setLedBattery, setLedEnabled, setLedLinked } from "../backend";
import { BackPaddles } from "../components/BackPaddles";
import { Calibration } from "../components/Calibration";
import { ColorControls } from "../components/ColorControls";
import { useGyro } from "../components/Gyro";
import { useRumble } from "../components/Rumble";
import { StickResponse } from "../components/StickResponse";
import { Problem } from "../components/widgets";
import { hsvToRgb, rgbToHsv } from "../lib/rgb";
import { errorText } from "../lib/util";
import type { Config, LedConfig, LedSide, LedSideKey } from "../types";
import { t } from "../i18n";

// Stored RGB holds the full-value color; the kernel multicolor class scales each
// channel by brightness/max_brightness, so dimming is linear and the color survives.
function sendColor(side: LedSideKey, hsv: [number, number, number], brightness: number): Promise<LedConfig> {
  const [r, g, b] = hsvToRgb(hsv[0], hsv[1], 100);
  return setLed(side, r, g, b, brightness);
}

function sideHsv(side: LedSide): [number, number, number] {
  return rgbToHsv(side.r, side.g, side.b);
}

type TabProps = {
  config: Config;
  setConfig: Dispatch<SetStateAction<Config | null>>;
  reload: () => void;
};

export function Controller(props: TabProps) {
  return (
    <>
      <Calibration />
      <StickResponse />
      <BackPaddles />
      <RumbleAndGyro />
      {props.config.led.available && <StickLights {...props} />}
    </>
  );
}

function RumbleAndGyro() {
  const rumble = useRumble();
  const gyro = useGyro();
  if (!rumble && !gyro) return null;
  return (
    <PanelSection title={rumble && gyro ? t("RUMBLE AND GYRO") : rumble ? t("RUMBLE") : t("GYRO")}>
      {rumble}
      {gyro}
    </PanelSection>
  );
}

function StickLights({ config, setConfig, reload }: TabProps) {
  const led = config.led;
  const leftHsv = sideHsv(led.left);
  const rightHsv = sideHsv(led.right);

  const [error, setError] = useState("");
  // The lights go back to what they are if a change fails, and it's said why.
  const apply = (change: Promise<LedConfig>) => {
    setError("");
    change
      .then((next) => setConfig((cur) => (cur ? { ...cur, led: next } : cur)))
      .catch((err) => {
        setError(errorText(err));
        reload();
      });
  };
  const commit = (side: LedSideKey) => (hsv: [number, number, number], brightness: number) => apply(sendColor(side, hsv, brightness));
  const toggle = (setter: (on: boolean) => Promise<LedConfig>) => (on: boolean) => apply(setter(on));

  // Battery mode keeps these colours while the charge is healthy, so they stay on screen with it.
  return (
    <>
      <PanelSection title={t("STICK LIGHTS")}>
        <PanelSectionRow>
          <ToggleField label={t("Lights")} checked={led.enabled} onChange={toggle(setLedEnabled)} />
        </PanelSectionRow>
        <Problem>{error}</Problem>
        {led.enabled ? (
          <>
            <PanelSectionRow>
              <ToggleField
                label={t("Show Battery Level")}
                description={t("Yellow, orange and red as it runs low, amber while it charges, and your colors the rest of the time.")}
                checked={led.battery}
                onChange={toggle(setLedBattery)}
              />
            </PanelSectionRow>
            <PanelSectionRow>
              <ToggleField
                label={t("Link Left & Right")}
                description={t("One color for both sticks.")}
                checked={led.linked}
                onChange={toggle(setLedLinked)}
              />
            </PanelSectionRow>
            {led.linked ? <ColorControls hsv={leftHsv} brightness={led.left.brightness} onCommit={commit("both")} /> : null}
          </>
        ) : null}
      </PanelSection>
      {led.enabled && !led.linked ? (
        <>
          <PanelSection title={t("LEFT STICK")}>
            <ColorControls hsv={leftHsv} brightness={led.left.brightness} onCommit={commit("left")} />
          </PanelSection>
          <PanelSection title={t("RIGHT STICK")}>
            <ColorControls hsv={rightHsv} brightness={led.right.brightness} onCommit={commit("right")} />
          </PanelSection>
        </>
      ) : null}
    </>
  );
}
