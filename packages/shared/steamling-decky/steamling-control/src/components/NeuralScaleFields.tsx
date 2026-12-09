import { ToggleField, PanelSectionRow } from "@decky/ui";
import { useEffect, useState } from "react";
import { upscalerStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import { t } from "../i18n";
import {
  RDR2_APPID,
  colorOptions,
  isNpuBackend,
  pick,
  powerOptions,
  sharpnessOptions,
  upscalerOptions,
  vramOptions,
} from "../lib/neuralscale";
import type { Config, UpscalerStatus } from "../types";
import { hw } from "./GameFields";
import { SelectEdit } from "./widgets";

type Props = {
  config: Config;
  appid: string;
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
};

const STATUS_MS = 2000;

/** While the game runs: what the upscaler is doing, read from the layer's status file. */
function UpscalerNow({ appid }: { appid: string }) {
  const [status, setStatus] = useState<UpscalerStatus | null>(null);
  const visible = useQamVisible();
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    const tick = () =>
      upscalerStatus(appid)
        .then((next) => {
          if (!cancelled) setStatus(next);
        })
        .catch(() => {});
    tick();
    const timer = window.setInterval(tick, STATUS_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [appid, visible]);
  const text = !status
    ? t("Not working in this game yet. It starts once the game uses DLSS, or at the next launch if the game was started with the Upscaler off.")
    : !status.enabled
      ? t("Off for now: the game gets a plain stretch.")
      : !status.active
        ? t("Waiting for the game to use DLSS.")
        : t("{backend}: {render} to {output}, {ms} ms a frame", {
          backend: status.backend,
          render: status.render,
          output: status.output,
          ms: status.gpuMs,
        });
  return (
    <>
      <div className="steamling-note">{text}</div>
      {status?.launchOptions ? (
        <div className="steamling-note">
          {t("This game's Steam launch options picked the upscaler, so changes here wait until they're removed.")}
        </div>
      ) : null}
    </>
  );
}

/** Changes reach a running game straight away when it was started with the upscaler on; the
 * NPU's power setting is read when the game starts. */
export function UpscalerFields({ config, appid, values, patch }: Props) {
  const options = upscalerOptions(Boolean(hw(config).npuUpscaler));
  const value = pick(options, values.upscaler);
  return (
    <>
      <SelectEdit label={t("Upscaler")} value={value} options={options} onChange={(id) => patch({ upscaler: id })} />
      {value ? (
        <>
          <SelectEdit
            label={t("Sharpness")}
            value={pick(sharpnessOptions, values.upscalerSharpness)}
            options={sharpnessOptions}
            onChange={(id) => patch({ upscalerSharpness: id })}
          />
          {isNpuBackend(value) ? (
            <SelectEdit
              label={t("NPU Power")}
              value={pick(powerOptions, values.upscalerPower)}
              options={powerOptions}
              onChange={(id) => patch({ upscalerPower: id })}
            />
          ) : null}
          <div className="steamling-note">
            {t("Pick DLSS in the game's graphics settings. The game sees an RTX card, and its DLSS runs this upscaler instead.")}
          </div>
        </>
      ) : null}
      {config.game?.appid === appid ? <UpscalerNow appid={appid} /> : null}
    </>
  );
}

function Toggle({ label, description, checked, onChange }: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <PanelSectionRow>
      <ToggleField label={label} description={description} checked={checked} onChange={onChange} />
    </PanelSectionRow>
  );
}

/** For a game that looks or behaves wrong upscaled. The layer reads these when the game starts. */
export function FixFields({ appid, values, patch }: Props) {
  if (!values.upscaler) {
    return <div className="steamling-note">{t("These show once the Upscaler is on.")}</div>;
  }
  return (
    <>
      <div className="steamling-note">{t("Only for a game that looks wrong upscaled. These apply the next time the game starts.")}</div>
      <SelectEdit
        label={t("Color Fix")}
        value={pick(colorOptions, values.upscalerColor)}
        options={colorOptions}
        onChange={(id) => patch({ upscalerColor: id })}
      />
      <div className="steamling-note">
        {t("When colors come out washed out, too dark or too bright: Standard for most games, HDR for a game running in HDR.")}
      </div>
      <Toggle
        label={t("Force Auto Exposure")}
        description={t("When the picture flickers or jumps between too bright and too dark")}
        checked={values.upscalerAutoExposure === true}
        onChange={(on) => patch({ upscalerAutoExposure: on })}
      />
      <Toggle
        label={t("Low-Res Motion Data")}
        description={t("When moving things smear or leave trails")}
        checked={values.upscalerNoDisplayMv === true}
        onChange={(on) => patch({ upscalerNoDisplayMv: on })}
      />
      <SelectEdit
        label={t("Reported Video Memory")}
        value={pick(vramOptions, values.upscalerVramMb)}
        options={vramOptions}
        onChange={(id) => patch({ upscalerVramMb: id })}
      />
      <div className="steamling-note">
        {t("For a game that won't start, or keeps its textures low, because it thinks the graphics card is too small. The GPU shares the handheld's memory, so stay under what yours has.")}
      </div>
      {appid === RDR2_APPID ? (
        <Toggle
          label={t("Unlock DLSS in Red Dead Redemption 2")}
          description={t("Patches the game in memory so its menu offers DLSS. Only works on versions without Arxan anti-tamper.")}
          checked={values.upscalerRdr2 === true}
          onChange={(on) => patch({ upscalerRdr2: on })}
        />
      ) : null}
    </>
  );
}

export function LogField({ values, patch }: Props) {
  return (
    <Toggle
      label={t("Detailed Log")}
      description={t("Saves NeuralScale's step-by-step messages, with Proton's log, to ~/.cache/steamling-neuralscale/logs for a bug report. From the next launch.")}
      checked={values.upscalerLog === true}
      onChange={(on) => patch({ upscalerLog: on })}
    />
  );
}

/** Everything at once, for the library modal. */
export function NeuralScaleFields(props: Props) {
  return (
    <>
      <UpscalerFields {...props} />
      {props.values.upscaler ? <FixFields {...props} /> : null}
      <LogField {...props} />
    </>
  );
}
