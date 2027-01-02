import { ButtonItem, ConfirmModal, PanelSectionRow, TextField, ToggleField, showModal } from "@decky/ui";
import { useEffect, useState } from "react";
import { availableCompatTools, registerForCompatTool, setCompatTool } from "../lib/compat";
import type { CompatTool } from "../lib/compat";
import { useSuitsAutomatic } from "../hooks/useSuitsAutomatic";
import { automaticUpscaler } from "../lib/neuralscale";
import { DEFAULT, registerForResolution, resolutionFor, resolutionOptions, setResolution } from "../lib/resolution";
import { t } from "../i18n";
import { SelectEdit } from "./widgets";
import type { Config } from "../types";

// Audio buffer (PULSE_LATENCY_MSEC): absorbs FEX-mixer overruns (SFX-burst crackle) at the
// cost of audio latency — keep rhythm games on Default.
export const audioLatencyOptions = [
  { data: "", label: t("Default") },
  { data: "60", label: t("60 ms") },
  { data: "90", label: t("90 ms") },
  { data: "120", label: t("120 ms") },
];

/** steamling-game-launch turns the game's graphics down below what its menu offers. */
export const graphicsOptions = [
  { data: "auto", label: t("Automatic") },
  { data: "", label: t("Off") },
  { data: "low", label: t("Low") },
  { data: "lowest", label: t("Lowest") },
];

export const fanOptions = [
  { data: "quiet", label: t("Quiet") },
  { data: "moderate", label: t("Moderate") },
  { data: "performance", label: t("Performance") },
];
export const lavdOptions = [
  { data: "autopilot", label: t("Autopilot") },
  { data: "performance", label: t("Performance") },
];
const globalChoice = { data: "", label: t("Don't change") };

function EnvVarsModal({ initial, onSave, closeModal }: { initial: string; onSave: (value: string) => void; closeModal?: () => void }) {
  const [value, setValue] = useState(initial);
  return (
    <ConfirmModal
      strTitle={t("Environment Variables")}
      strDescription={t('Space-separated KEY=VALUE pairs; quote values with spaces, e.g. DXVK_CONFIG="dxgi.customDeviceDesc = GTX 480". Steam launch options win over these.')}
      strOKButtonText={t("Save")}
      onCancel={() => closeModal?.()}
      onOK={() => {
        onSave(value.trim());
        closeModal?.();
      }}
    >
      <TextField label={t("Variables")} value={value} onChange={(event) => setValue(event.target.value)} />
    </ConfirmModal>
  );
}

function EnvVarsButton({ value, onSave }: { value: string; onSave: (next: string) => void }) {
  return (
    <PanelSectionRow>
      <ButtonItem
        layout="below"
        description={value ? value : t("None set")}
        onClick={() => showModal(<EnvVarsModal initial={value} onSave={onSave} />)}
      >
        {t("Environment Variables")}
      </ButtonItem>
    </PanelSectionRow>
  );
}

function XaliaToggle({ values, patch }: {
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
}) {
  return (
    <PanelSectionRow>
      <ToggleField
        label={t("Xalia")}
        description={t("Proton's controller navigation for launchers. It costs CPU, so leave it off unless a game needs it.")}
        checked={values.disableXalia === false}
        onChange={(on) => patch({ disableXalia: !on })}
      />
    </PanelSectionRow>
  );
}

/** Applies live: the backend re-syncs the running game's touchscreen on every save. */
function TouchField({ values, patch }: { values: Record<string, any>; patch: (patch: Record<string, any>) => void }) {
  return (
    <PanelSectionRow>
      <ToggleField
        label={t("Touchscreen")}
        description={t("Turn it off to stop stray touches while the game runs. Applies at once.")}
        checked={values.touchDisabled !== true}
        onChange={(on) => patch({ touchDisabled: !on })}
      />
    </PanelSectionRow>
  );
}

/** What the handheld has; an older backend that doesn't say counts as having everything. */
export function hw(config: Config) {
  return {
    fan: true,
    scheduler: true,
    touchscreen: true,
    padSwitch: true,
    upscaler: false,
    npuUpscaler: false,
    ...(config.hardware || {}),
  };
}

/** Per-game fan/scheduler overrides ("" = follow the global mode); only the ones this handheld has. */
export function PerfFields({ config, values, patch }: {
  config: Config;
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
}) {
  const has = hw(config);
  const perGameFan = [globalChoice, ...fanOptions];
  const perGameLavd = [globalChoice, ...lavdOptions];
  const fanValue = perGameFan.some((option) => option.data === String(values.fanMode ?? "")) ? String(values.fanMode ?? "") : "";
  const lavdValue = perGameLavd.some((option) => option.data === String(values.lavdMode ?? "")) ? String(values.lavdMode ?? "") : "";
  return (
    <>
      {has.scheduler ? <SelectEdit label={t("CPU Scheduler")} value={lavdValue} options={perGameLavd} onChange={(id) => patch({ lavdMode: id })} /> : null}
      {has.fan ? <SelectEdit label={t("Fan Curve")} value={fanValue} options={perGameFan} onChange={(id) => patch({ fanMode: id })} /> : null}
    </>
  );
}

/** Applies live, like the touchscreen: the backend switches the pad when the game starts or stops. */
export const gamepadTypeOptions = () => [
  { data: "", label: t("Steam Deck") },
  { data: "xb360", label: t("Xbox 360") },
  { data: "xbox-series", label: t("Xbox Series") },
  { data: "ds5", label: t("DualSense") },
];

function GamepadTypeField({ values, patch }: { values: Record<string, any>; patch: (patch: Record<string, any>) => void }) {
  const options = gamepadTypeOptions();
  const stored = String(values.gamepadType ?? "");
  const value = options.some((option) => option.data === stored) ? stored : "";
  return (
    <SelectEdit
      label={t("Controller Type")}
      description={t("What the game sees when Steam Input is off for it. Applies at once.")}
      value={value}
      options={options}
      onChange={(id) => patch({ gamepadType: id })}
    />
  );
}

/** Lower Graphics and Steam's Game Resolution, which goes down and up along with it. Both are one
 * game's choice. */
function GraphicsFields({ config, appid, values, patch }: {
  config: Config;
  appid: string;
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
}) {
  const [resolution, showResolution] = useState("");
  useEffect(() => {
    showResolution("");
    let live = true;
    const unregister = registerForResolution(appid, (current) => {
      if (live) showResolution(current);
    });
    return () => {
      live = false;
      unregister();
    };
  }, [appid]);
  const screen = hw(config).screen;
  const pickResolution = (size: string) => {
    showResolution(size);
    setResolution(appid, size);
  };
  const stored = String(values.lowerGraphics ?? "auto");
  const level = graphicsOptions.some((option) => option.data === stored) ? stored : "";
  // Automatic only counts for a game it's known to upscale
  const automatic = values.upscaler === undefined && Boolean(automaticUpscaler(config.tweaks.global));
  const suits = useSuitsAutomatic(appid, automatic);
  const upscaled = automatic ? suits === true : Boolean(values.upscaler);
  return (
    <>
      <SelectEdit
        label={t("Lower Graphics")}
        description={level === "auto"
          ? t("Automatic applies only the Engine.ini settings from Low in selected heavy Unreal games.")
          : t("For games that are too heavy. Goes below the game's own Low, most of all in Unreal Engine games.")}
        value={level}
        options={graphicsOptions}
        onChange={(next) => {
          patch({ lowerGraphics: next });
          if ((next === "auto" || !next) && (level === "auto" || !level)) return;
          const size = resolutionFor(next === "auto" ? "" : String(next), screen, resolution, upscaled);
          if (size) pickResolution(size);
        }}
      />
      {resolution ? (
        <SelectEdit
          label={t("Game Resolution")}
          description={upscaled && resolution !== DEFAULT
            ? t("NeuralScale already fills the screen from a small picture. Set this to Default for a sharper one.")
            : t("Steam's own setting. A smaller size runs faster. Leave it on Default with NeuralScale.")}
          value={resolution}
          options={resolutionOptions(screen, resolution, t("Default"))}
          onChange={(size) => pickResolution(String(size))}
        />
      ) : null}
    </>
  );
}

/** The tweak controls, shared by the This Game tab and the library context-menu modal. appid ""
 * is the Default every game starts from: the Proton pick, graphics, Mesa pin and controller type are
 * a single game's choices, so only the rest show there. */
export function TweakFields({ config, appid, values, patch }: {
  config: Config;
  appid: string;
  values: Record<string, any>;
  patch: (patch: Record<string, any>) => void;
}) {
  // Proton pick is Steam's own per-game compat setting (see lib/compat.ts) — read live and
  // written straight back to Steam, so it mirrors the game-properties dropdown both ways.
  const [compatTools, setCompatTools] = useState<CompatTool[]>([]);
  const [currentTool, setCurrentTool] = useState("");
  useEffect(() => {
    setCompatTools([]);
    setCurrentTool("");
    if (!appid) return;
    let live = true;
    availableCompatTools(appid).then((tools) => {
      if (live) setCompatTools(tools);
    });
    const unregister = registerForCompatTool(appid, (tool) => {
      if (live) setCurrentTool(tool);
    });
    return () => {
      live = false;
      unregister();
    };
  }, [appid]);
  const compatOptions = [
    { data: "", label: t("Default") },
    ...compatTools.map((tool) => ({ data: tool.name, label: tool.label })),
  ];
  const compatValue = compatOptions.some((option) => option.data === currentTool) ? currentTool : "";

  const presets = config.fexProfiles || {};
  const storedProfile = values.fexProfile as string | undefined;
  const fexValue = storedProfile && presets[storedProfile] ? storedProfile : "default";
  const fexOptions = Object.entries(presets).map(([id, profile]) => ({ data: id, label: profile.label }));
  const storedLatency = String(values.audioLatency ?? "");
  const audioValue = audioLatencyOptions.some((option) => option.data === storedLatency) ? storedLatency : "";
  const mesaOptions = [{ data: "", label: t("Default") }, ...(config.mesaVersions || [])];
  const storedMesa = String(values.mesaVersion ?? "");
  const mesaValue = mesaOptions.some((option) => option.data === storedMesa) ? storedMesa : "";

  return (
    <>
      {appid ? (
        <SelectEdit
          label={t("Proton Version")}
          description={t("What runs Windows games here. Try another one if the game won't start.")}
          value={compatValue}
          options={compatOptions}
          onChange={(name) => {
            setCurrentTool(String(name));
            setCompatTool(appid, String(name));
          }}
        />
      ) : null}
      {appid ? <GraphicsFields config={config} appid={appid} values={values} patch={patch} /> : null}
      <SelectEdit
        label={t("FEX Preset")}
        description={t("How PC code is translated. Fast for more speed, Compatible if a game crashes or acts up.")}
        value={fexValue}
        options={fexOptions}
        onChange={(id) => patch({ fexProfile: id })}
      />
      {appid && (config.mesaVersions || []).length > 0 ? (
        <SelectEdit
          label={t("Mesa Version")}
          description={t("The graphics driver. Try another one if things are drawn wrong.")}
          value={mesaValue}
          options={mesaOptions}
          onChange={(id) => patch({ mesaVersion: id })}
        />
      ) : null}
      <SelectEdit
        label={t("Audio Buffer")}
        description={t("Raise it if the sound crackles. The sound then comes a little later.")}
        value={audioValue}
        options={audioLatencyOptions}
        onChange={(id) => patch({ audioLatency: id })}
      />
      {appid && hw(config).padSwitch ? <GamepadTypeField values={values} patch={patch} /> : null}
      {hw(config).touchscreen ? <TouchField values={values} patch={patch} /> : null}
      <XaliaToggle values={values} patch={patch} />
      <EnvVarsButton value={String(values.envVars ?? "")} onSave={(next) => patch({ envVars: next })} />
    </>
  );
}
