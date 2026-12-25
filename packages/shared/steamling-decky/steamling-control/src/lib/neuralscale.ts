import { t } from "../i18n";

// NeuralScale's choices, shared by the NeuralScale tab, the library modal and suggestions.
// steamling-game-launch hands each one to the layer as a NEURALSCALE_* variable.

const gpuUpscalers = [
  { data: "steamling", label: t("Steamling Upscaler") },
  { data: "fsr4_1_lite_gpu", label: t("FSR 4 Lite") },
  { data: "fsr3", label: t("FSR 3") },
  { data: "sgsr2", label: t("Snapdragon GSR 2") },
];

/** What runs on the GPU when the game asks for DLSS, FSR or XeSS. For DLSS it's told it has an RTX
 * card. The NPU entry only shows once a QNN runtime has been supplied. The layer's "auto" is
 * left out: it always picks ours. */
export const upscalerOptions = (npu: boolean) => [
  { data: "", label: t("Off") },
  ...gpuUpscalers,
  ...(npu ? [{ data: "fsr4_1_lite_npu", label: t("FSR 4 Lite (NPU)") }] : []),
];

/** Automatic, for every game: the upscaler a game gets by itself when it ships DLSS, FSR or XeSS
 * and has no Upscaler pick of its own. The GPU ones only, as steamling-game-launch's NS_AUTO_BACKENDS. */
export const autoOptions = [{ data: "", label: t("Off") }, ...gpuUpscalers];

/** What the automatic upscaler is called. */
export const autoName = (upscaler: string) => autoOptions.find((option) => option.data === upscaler)?.label ?? "";

/** The Upscaler list's entry for "no pick of its own": the setting is left out of the game's
 * settings, so Automatic decides. */
export const AUTOMATIC = "automatic";

/** The automatic upscaler set for every game, or "" when there is none. */
export const automaticUpscaler = (globalSettings: Record<string, any>) => pick(autoOptions, globalSettings.upscalerAuto);

export const sharpnessOptions = [
  { data: "", label: t("Default") },
  { data: "0", label: t("Off") },
  { data: "25", label: "25%" },
  { data: "50", label: "50%" },
  { data: "75", label: "75%" },
  { data: "100", label: "100%" },
];

/** How hard the NPU may clock. Without one of these the layer finds the slowest that keeps up. */
export const powerOptions = [
  { data: "", label: t("Balanced") },
  { data: "turbo", label: t("Turbo") },
  { data: "burst", label: t("Maximum") },
];

/** For a game whose colors come out wrong: its frames aren't the linear HDR FSR expects. */
export const colorOptions = [
  { data: "", label: t("Off") },
  { data: "srgb", label: t("Standard (sRGB)") },
  { data: "pq", label: t("HDR (PQ)") },
];

/** The GPU memory the game is told it has; the handheld's GPU shares the system RAM. */
export const vramOptions = [
  { data: "", label: t("Default") },
  { data: "4096", label: "4 GB" },
  { data: "6144", label: "6 GB" },
  { data: "8192", label: "8 GB" },
];

/** The sizes this handheld can back: the GPU shares its RAM, so only those below it, plus one
 * already saved, so the list shows what the game gets. All of them when the RAM isn't known. */
export function vramOptionsFor(memoryMb: number | undefined, stored: any) {
  return vramOptions.filter((option) =>
    !option.data || !memoryMb || Number(option.data) < memoryMb || option.data === String(stored ?? ""));
}

/** Red Dead Redemption 2 on Steam; the layer only patches a process it knows is RDR2. */
export const RDR2_APPID = "1174180";

export const isNpuBackend = (backend: string) => backend.endsWith("_npu");

/** What the layer calls each upscaler in its status file, and what it's called here. */
const STATUS_NAMES: Record<string, string> = {
  "Steamling-Upscaler": t("Steamling Upscaler"),
  "FSR4.1-Lite-GPU": t("FSR 4 Lite"),
  "FSR4.1-Lite-NPU": t("FSR 4 Lite (NPU)"),
  "FSR3.1-GPU": t("FSR 3"),
  "SGSR2-Adreno": t("Snapdragon GSR 2"),
  Blit: t("Plain stretch"),
};

export function upscalerName(tag: string): string {
  const name = tag.split(" (")[0];
  return STATUS_NAMES[name] ?? name;
}

/** Why it isn't the upscaler that was picked, or "" if it is. */
export function standInNote(tag: string, reason: string): string {
  if (!tag.includes("fallback") || reason === "setting_up") return "";
  return reason.endsWith("res_unsupported")
    ? t("The one you picked doesn't work at this game's size, so this one stands in.")
    : t("The one you picked doesn't work in this game, so this one stands in ({reason}).", { reason });
}

/** Why the GPU does the NPU's part, from the layer's status file. "" when it doesn't have to. */
export function npuNote(reason: string): string {
  if (reason === "npu_starting") return t("The NPU is getting ready, which takes longer the first time. Until then the GPU does its part.");
  if (reason.startsWith("npu_")) return t("The NPU doesn't work in this game, so the GPU does its part ({reason}).", { reason });
  return "";
}

/** One of `options`' values, or "" when the stored one isn't (any more). */
export function pick(options: { data: string }[], stored: any): string {
  const value = String(stored ?? "");
  return options.some((option) => option.data === value) ? value : "";
}

/** The settings as Steam launch options, read by steamling-game-launch. Off still says so, to
 * turn off an upscaler Governor has on for the game. */
export function launchTokens(values: Record<string, any>): string[] {
  const backend = String(values.upscaler ?? "");
  if (!backend) return ["NEURALSCALE=off"];
  const tokens = [`NEURALSCALE=${backend}`];
  const add = (name: string, value: string) => {
    if (value) tokens.push(`${name}=${value}`);
  };
  add("NEURALSCALE_SHARPNESS", pick(sharpnessOptions, values.upscalerSharpness));
  if (isNpuBackend(backend)) add("NEURALSCALE_POWER", pick(powerOptions, values.upscalerPower));
  add("NEURALSCALE_COLOR", pick(colorOptions, values.upscalerColor));
  if (values.upscalerAutoExposure === true) tokens.push("NEURALSCALE_AUTO_EXPOSURE=1");
  if (values.upscalerNoDisplayMv === true) tokens.push("NEURALSCALE_NO_DISPLAY_MV=1");
  add("NEURALSCALE_VRAM_MB", pick(vramOptions, values.upscalerVramMb));
  if (values.upscalerRdr2 === true) tokens.push("NEURALSCALE_RDR2=1");
  if (values.upscalerLog === true) tokens.push("NEURALSCALE_LOG=2");
  return tokens;
}

const BUILT = ["", "_SHARPNESS", "_POWER", "_COLOR", "_AUTO_EXPOSURE", "_NO_DISPLAY_MV", "_VRAM_MB", "_RDR2", "_LOG"];

/** The ones typed in by hand that have no setting here, such as NEURALSCALE_RENDER. */
export const otherTokens = (tokens: string[]) =>
  tokens.filter((token) => !BUILT.includes(token.split("=")[0].slice("NEURALSCALE".length)));

/** The settings those launch options stand for, so a line that's already there can be edited. A
 * value the lists don't have is left out. */
export function fromLaunchTokens(tokens: string[]): Record<string, any> {
  const env = Object.fromEntries(tokens.map((token) => {
    const at = token.indexOf("=");
    return [token.slice(0, at), token.slice(at + 1).replace(/^"(.*)"$/, "$1")];
  }));
  return {
    upscaler: pick(upscalerOptions(true), env.NEURALSCALE),
    upscalerSharpness: pick(sharpnessOptions, env.NEURALSCALE_SHARPNESS),
    upscalerPower: pick(powerOptions, env.NEURALSCALE_POWER),
    upscalerColor: pick(colorOptions, env.NEURALSCALE_COLOR),
    upscalerAutoExposure: env.NEURALSCALE_AUTO_EXPOSURE === "1",
    upscalerNoDisplayMv: env.NEURALSCALE_NO_DISPLAY_MV === "1",
    upscalerVramMb: pick(vramOptions, env.NEURALSCALE_VRAM_MB),
    upscalerRdr2: env.NEURALSCALE_RDR2 === "1",
    upscalerLog: env.NEURALSCALE_LOG === "2",
  };
}
