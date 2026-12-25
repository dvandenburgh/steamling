import { ToggleField, PanelSectionRow } from "@decky/ui";
import { useEffect, useState } from "react";
import { suitsAutomatic, upscalerStatus } from "../backend";
import { useQamVisible } from "../hooks/useQamVisible";
import { t } from "../i18n";
import {
  AUTOMATIC,
  RDR2_APPID,
  autoOptions,
  automaticUpscaler,
  colorOptions,
  isNpuBackend,
  npuNote,
  pick,
  powerOptions,
  sharpnessOptions,
  upscalerOptions,
  vramOptionsFor,
} from "../lib/neuralscale";
import type { Config, UpscalerStatus } from "../types";
import { hw } from "./GameFields";
import { Info, ModalHeading, Note, SelectEdit } from "./widgets";

type Props = {
  config: Config;
  appid: string;
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
  /** Offer Automatic; Steam launch options can't say it, so their builder leaves it out. */
  automatic?: boolean;
};

/** The automatic upscaler, when it applies to these settings: one is set for every game, and the
 * game has no Upscaler pick of its own. */
function automaticFor({ config, values, automatic = true }: Props): string {
  return automatic && values.upscaler === undefined ? automaticUpscaler(config.tweaks.global) : "";
}

/** Is an upscaler on for these settings, picked or automatic? */
export function upscalerOn(props: Props): boolean {
  return Boolean(props.values.upscaler || automaticFor(props));
}

/** What Automatic does for this game: it goes by whether the game ships DLSS, FSR or XeSS, as its
 * last launch found. */
function useAutomaticNote(appid: string, on: boolean): string {
  const [suits, setSuits] = useState<boolean | "gave-up" | null>(null);
  const visible = useQamVisible();
  useEffect(() => {
    setSuits(null);
    if (!appid || !visible || !on) return;
    let live = true;
    suitsAutomatic(appid)
      .then((found) => {
        if (live) setSuits(found);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [appid, visible, on]);
  if (suits === "gave-up") return t("The game didn't get going with it twice, so it runs without. Pick an upscaler yourself to try again.");
  if (suits === true) return t("This game has an upscaler NeuralScale can take over, so it gets this one.");
  if (suits === false) return t("NeuralScale found nothing to take over in this game, so it runs without the upscaler.");
  return t("The game is checked for DLSS, FSR and XeSS the next time it starts.");
}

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
  const [value, text] = !status
    ? [t("Not working yet"), t("It starts once the game uses DLSS, FSR or XeSS, or at the next launch if the game was started with the Upscaler off.")]
    : !status.enabled
      ? [t("Off"), t("The game gets a plain stretch.")]
      : !status.active
        ? [t("Waiting"), t("The game isn't upscaling yet.")]
        : [
          status.backend,
          t("{render} to {output}, {ms} ms a frame", { render: status.render, output: status.output, ms: status.gpuMs }),
        ];
  const notes = [
    text,
    status?.active ? npuNote(status.reason) : "",
    status?.launchOptions
      ? t("This game's Steam launch options picked the upscaler, so changes here wait until they're removed.")
      : "",
  ].filter(Boolean);
  return <Info label={t("Right Now")} value={value} description={notes.map((note) => <div key={note}>{note}</div>)} />;
}

/** Changes reach a running game straight away when it was started with the upscaler on; the
 * NPU's power setting is read when the game starts. */
export function UpscalerFields(props: Props) {
  const { config, appid, values, patch, automatic = true } = props;
  const picks = upscalerOptions(Boolean(hw(config).npuUpscaler));
  const auto = automatic ? automaticUpscaler(config.tweaks.global) : "";
  const autoName = autoOptions.find((option) => option.data === auto)?.label ?? "";
  const options = auto ? [{ data: AUTOMATIC, label: t("Automatic ({upscaler})", { upscaler: autoName }) }, ...picks] : picks;
  const value = automaticFor(props) ? AUTOMATIC : pick(picks, values.upscaler);
  // Automatic leaves the setting out of the game's settings, which is what lets it decide.
  const change = (id: string) => patch({ upscaler: id === AUTOMATIC ? undefined : id });
  const automaticNote = useAutomaticNote(appid, value === AUTOMATIC);
  return (
    <>
      <SelectEdit
        label={t("Upscaler")}
        description={value === AUTOMATIC ? automaticNote : undefined}
        value={value}
        options={options}
        onChange={change}
      />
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
export function FixFields(props: Props) {
  const { config, appid, values, patch } = props;
  const vram = vramOptionsFor(hw(config).memoryMb, values.upscalerVramMb);
  return (
    <>
      <Note>{t("Fixes for a game that needs one. They apply the next time it starts.")}</Note>
      <SelectEdit
        label={t("Color Fix")}
        description={t("Colors are washed out, too dark or too bright. HDR is for a game running in HDR.")}
        value={pick(colorOptions, values.upscalerColor)}
        options={colorOptions}
        onChange={(id) => patch({ upscalerColor: id })}
      />
      <Toggle
        label={t("Force Auto Exposure")}
        description={t("The picture flickers, or jumps between too bright and too dark.")}
        checked={values.upscalerAutoExposure === true}
        onChange={(on) => patch({ upscalerAutoExposure: on })}
      />
      <Toggle
        label={t("Low-Res Motion Data")}
        description={t("Moving things smear or leave trails.")}
        checked={values.upscalerNoDisplayMv === true}
        onChange={(on) => patch({ upscalerNoDisplayMv: on })}
      />
      <SelectEdit
        label={t("Reported Video Memory")}
        description={t("The game won't start, or keeps its textures low, because it thinks the graphics card is too small.")}
        value={pick(vram, values.upscalerVramMb)}
        options={vram}
        onChange={(id) => patch({ upscalerVramMb: id })}
      />
      {appid === RDR2_APPID ? (
        <Toggle
          label={t("Unlock DLSS")}
          description={t("Patches Red Dead Redemption 2 in memory so its menu offers DLSS. Not for versions with Arxan anti-tamper.")}
          checked={values.upscalerRdr2 === true}
          onChange={(on) => patch({ upscalerRdr2: on })}
        />
      ) : null}
      <Toggle
        label={t("Detailed Log")}
        description={t("For a bug report. Saved in ~/.cache/steamling-neuralscale/logs.")}
        checked={values.upscalerLog === true}
        onChange={(on) => patch({ upscalerLog: on })}
      />
    </>
  );
}

/** Everything at once, for the library modal. */
export function NeuralScaleFields(props: Props) {
  return (
    <>
      <UpscalerFields {...props} />
      {upscalerOn(props) ? (
        <>
          <ModalHeading>{t("If Something Looks Wrong")}</ModalHeading>
          <FixFields {...props} />
        </>
      ) : null}
    </>
  );
}
