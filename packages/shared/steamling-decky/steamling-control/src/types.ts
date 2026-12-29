interface GameTweak {
  enabled?: boolean;
  name?: string;
  fexProfile?: string;
  /** Audio buffer in ms (PULSE_LATENCY_MSEC exported by steamling-game-launch); "" = game default. */
  audioLatency?: string;
  /** Turnip series pin ("25.2"); steamling-game-launch picks arch + point release. "" = default. */
  mesaVersion?: string;
  /** Space-separated KEY=VALUE pairs applied at launch; launch options win over these. */
  envVars?: string;
  /** Per-game fan curve override, applied for the game session only; "" = use global. */
  fanMode?: string;
  /** Per-game scx_lavd mode override, applied for the game session only; "" = use global. */
  lavdMode?: string;
  /** steamling-game-launch exports PROTON_USE_XALIA=0 unless false; absent = disabled. */
  disableXalia?: boolean;
  /** true = the touchscreen is inhibited while this game runs (steamling_control/touch.py). */
  touchDisabled?: boolean;
  /** Virtual pad while this game runs (steamling_control/gamepad.py); "" = game mode's Steam Deck pad. */
  gamepadType?: string;
  /** Graphics turned down below the game's own menu at launch: "low", "lowest"; "" = off. */
  lowerGraphics?: string;
  /** NeuralScale backend that takes over the game's DLSS, FSR or XeSS; "" = off, absent =
   * Automatic decides. */
  upscaler?: string;
  /** Global only: the upscaler a game with no pick of its own gets when it ships one; "" = none. */
  upscalerAuto?: string;
  /** Upscaler sharpening in percent; "" = the layer's default. */
  upscalerSharpness?: string;
  /** NPU power profile for an "_npu" upscaler ("turbo", "burst"); "" = balanced. */
  upscalerPower?: string;
  /** Color fix for a game whose frames aren't linear HDR ("srgb", "pq"); "" = none. */
  upscalerColor?: string;
  /** The game's DLSS gets auto exposure turned on. */
  upscalerAutoExposure?: boolean;
  /** The game's motion vectors count as render-size, not display-size. */
  upscalerNoDisplayMv?: boolean;
  /** GPU memory in MB the game is told it has; "" = what the driver says. */
  upscalerVramMb?: string;
  /** Red Dead Redemption 2's DLSS unlock patch. */
  upscalerRdr2?: boolean;
  /** NeuralScale's detailed messages and Proton's log, saved under ~/.cache/steamling-neuralscale/logs. */
  upscalerLog?: boolean;
  [key: string]: any;
}

export interface Tweaks {
  global: Record<string, any>;
  games: Record<string, GameTweak>;
}

interface InstalledGame {
  appid: string;
  name: string;
}

interface FexProfile {
  label: string;
  config?: Record<string, string>;
  /** STEAM_COMPAT_FEX_CONFIG string steamling-game-launch exports for Valve's x86 FEX; "" = none. */
  steam?: string;
}

export interface GameRef {
  appid: string;
  name: string;
  nonSteam?: boolean;
}

export interface Config {
  fanMode: string;
  lavdMode: string;
  tweaks: Tweaks;
  fexProfiles: Record<string, FexProfile>;
  /** Turnip payload choices, one per series (data "25.2"); the label marks single-arch series. */
  mesaVersions?: DropdownChoice[];
  installedGames: InstalledGame[];
  /** Known-good per-game settings, by appid (steamling_control/suggestions.py). */
  suggestions?: Record<string, GameSuggestion>;
  led: LedConfig;
  /** What this handheld has; controls for anything missing are hidden. */
  hardware?: {
    fan: boolean;
    scheduler: boolean;
    touchscreen: boolean;
    padSwitch: boolean;
    upscaler?: boolean;
    npuUpscaler?: boolean;
    /** The RAM the system sees, in MB; 0 when unknown. */
    memoryMb?: number;
    /** The built-in screen as it's held, [width, height]; empty when unknown. */
    screen?: number[];
  };
  game?: GameRef | null;
  selectedGame?: GameRef | null;
}

export interface GameSuggestion {
  name: string;
  settings: Record<string, any>;
  /** Steam compat tool name to pick, or "" to leave it. */
  proton: string;
  note: string;
  tested: string;
}

export interface DropdownChoice {
  data: string;
  label: string;
}

/** What NeuralScale is doing in the running game (steamling_control/upscaler.py). */
export interface UpscalerStatus {
  enabled: boolean;
  active: boolean;
  backend: string;
  render: string;
  output: string;
  gpuMs: number;
  reason: string;
  /** The game's Steam launch options picked the upscaler; Governor's picks wait. */
  launchOptions?: boolean;
}

export interface UpdateInfo {
  name: string;
  current: string;
  latest: string;
}

export interface UpdateStatus {
  running: boolean;
  log: string;
  exitCode: number | null;
}

interface SnapshotInfo {
  id: string;
  created: string;
  ok: boolean;
  /** true when that transaction included a kernel (rollback restores /flash boot files too) */
  kernel: boolean;
  targets: string;
}

export interface SnapshotStatus {
  supported: boolean;
  freeBytes: number;
  totalBytes: number;
  lowSpace: boolean;
  /** a kernel update is installed but not running yet, however it was installed */
  rebootRequired: boolean;
  /** a rollback finishes with the next restart; until then nothing can be installed */
  rollbackPending?: boolean;
  rolledBack: { fromSnapshot: string; ts: string } | null;
  /** oldest -> newest; "roll back last update" targets the last entry */
  snapshots: SnapshotInfo[];
}

export interface ConfigExportResult {
  /** true = target file already exists and nothing was written (rename/overwrite flow). */
  exists: boolean;
  base: string;
  path: string;
}

export interface ConfigPreview {
  device: string;
  exported: string;
  games: { appid: string; name: string; protonTool: string; envVars?: string }[];
}

export interface ConfigImportResult {
  protonTool: string;
  fexProfile?: string;
  enabled?: boolean;
}

/** The Windows folders of the games on the card: on the handheld, or on their way. */
export interface CardFolders {
  on: boolean;
  /** How many are on the handheld, and on the card. */
  here: number;
  card: number;
  /** The game whose folder is being moved. */
  busy: string;
  /** Why some stayed: "room", "failed" or "saves". */
  note: string;
}

export interface SdcardInfo {
  present: boolean;
  bootDisk?: boolean;
  device?: string;
  sizeBytes?: number;
  fstype?: string;
  label?: string;
  mountpoint?: string;
  /** null while the card isn't in use, or when it can't be told. */
  freeBytes?: number | null;
  folders?: CardFolders;
}

export interface LedSide {
  r: number;
  g: number;
  b: number;
  brightness: number;
}

export type LedSideKey = "left" | "right" | "both";

export interface LedConfig {
  available: boolean;
  enabled: boolean;
  /** Both rings show the battery level instead of the chosen colours. */
  battery: boolean;
  linked: boolean;
  left: LedSide;
  right: LedSide;
}

export type ShareStatus = {
  installed: boolean;
  on: boolean;
  active: boolean;
};

export type SyncDevice = { id: string; name: string; connected: boolean };
export type SyncPending = { id: string; name: string; address: string };
export type SyncFolder = { id: string; label: string; path: string; shared: boolean };
export type SyncStatus = {
  installed: boolean;
  on: boolean;
  running: boolean;
  deviceId: string;
  devices: SyncDevice[];
  pending: SyncPending[];
  folders: SyncFolder[];
};

export type SshStatus = {
  available: boolean;
  on: boolean;
  addresses: string[];
};

export type UsbTransferStatus = {
  available: boolean;
  on: boolean;
};

export type DeviceInfo = {
  osVersion: string;
  kernel: string;
  /** "" when there is nothing useful to say (no kit installed). */
  bootloader: string;
};

export type PanelStatus = {
  available: boolean;
  saved: boolean;
  running: boolean;
  // set by a calibration run: the mode trimmed, the frame length moved, the rate before and after
  result?: { rate: number; from: number; to: number; before: number; after: number };
};

export interface CalibrationLive {
  lx: number;
  ly: number;
  rx: number;
  ry: number;
  lt: number;
  rt: number;
}

export interface CalibrationStatus {
  available: boolean;
  backend: string;
  saved: boolean;
  phase: "idle" | "capture" | "review";
  step: number;
  steps: number;
  progress: number;
  error: string;
  result: Record<string, number>;
  control?: string;
  kind?: "stick" | "trigger";
  direction?: string;
  stage?: "push" | "release";
  live?: CalibrationLive;
}

export type OverlayStatus = {
  available: boolean;
  /** off | fps | compact | detailed | full, or custom when Steam wrote something else */
  level: string;
};

export interface SystemStats {
  cpu: { load: number | null; clusters: { cpus: string; mhz: number; maxMhz: number }[] };
  gpu: { mhz: number; maxMhz: number } | null;
  temps: { cpu?: number; gpu?: number };
  battery: {
    percent: number | null;
    status: string;
    watts: number | null;
    tempC: number | null;
    healthPct: number | null;
    cycles: number | null;
  } | null;
  memory: { usedMb: number; totalMb: number } | null;
  fan: { rpm: number | null; percent: number | null } | null;
}

export type CacheInfo = {
  appid: string;
  bytes: number;
};

export type RumbleStatus = {
  /** a gamepad driver with a rumble on/off switch is loaded */
  canSwitch: boolean;
  /** a vibration motor whose strength can be set is present */
  canScale: boolean;
  enabled: boolean;
  /** percent: 25, 50, 75 or 100 */
  strength: number;
};

/** Percentages of the calibrated values: deadzone 50-300, outer (full tilt) 80-100. */
export type StickTuning = { deadzone: number; outer: number };

export type TuningStatus = {
  available: boolean;
  left: StickTuning;
  right: StickTuning;
};

/** steamling_control/gyro.py: whether the board has a gyro to switch, and whether it is on. */
export type GyroStatus = {
  available: boolean;
  enabled: boolean;
};

export type PaddleStatus = {
  /** the handheld's own pad is up in InputPlumber */
  pad: boolean;
  /** and it has back paddles */
  available: boolean;
  /** InputPlumber button name the paddle sends instead, "" = stays a back button; "Confirm" and
   * "Back" press whatever confirms or goes back in the app in front */
  left: string;
  right: string;
  /** Steam's menus follow the printed letters; games and emulators still get the pad as is */
  unified: boolean;
  /** the board's STEAMLING_PAD_LETTERS: "nintendo" when A is printed on the right */
  letters: string;
  /** the board's STEAMLING_PADDLE_LEFT/RIGHT, what the paddles do until someone picks */
  defaults?: { left: string; right: string };
};
