import { t } from "../i18n";

// NeuralScale's choices, shared by the NeuralScale tab, the library modal and suggestions.
// steamling-game-launch turns each setting into the layer's own WINLATOR_FSR4_* variable.

/** The game is told it has an RTX card, and its DLSS setting runs one of these on the GPU
 * instead. The NPU entry only shows once a QNN runtime has been supplied. The layer's "auto" is
 * left out: without an NPU it always picks FSR 3. */
export const upscalerOptions = (npu: boolean) => [
  { data: "", label: t("Off") },
  { data: "fsr4_1_lite_gpu", label: t("FSR 4 Lite") },
  { data: "fsr4_1_full_gpu", label: t("FSR 4") },
  { data: "fsr3", label: t("FSR 3") },
  { data: "sgsr2", label: t("Snapdragon GSR 2") },
  ...(npu ? [{ data: "fsr4_1_lite_npu", label: t("FSR 4 Lite on the NPU (experimental)") }] : []),
];

export const sharpnessOptions = [
  { data: "", label: t("Default") },
  { data: "0", label: t("Off") },
  { data: "25", label: "25%" },
  { data: "50", label: "50%" },
  { data: "75", label: "75%" },
  { data: "100", label: "100%" },
];

/** How hard the NPU may clock; "balanced" is the layer's own default. */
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

/** Red Dead Redemption 2 on Steam; the layer only patches a process it knows is RDR2. */
export const RDR2_APPID = "1174180";

export const isNpuBackend = (backend: string) => backend.endsWith("_npu");

/** One of `options`' values, or "" when the stored one isn't (any more). */
export function pick(options: { data: string }[], stored: any): string {
  const value = String(stored ?? "");
  return options.some((option) => option.data === value) ? value : "";
}
