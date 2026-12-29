// Steam's per-game Game Resolution (Properties → General), read live and written straight back, so
// the two never disagree. The game draws at that size and gamescope fills the screen with it.

export const DEFAULT = "Default";

/** Sizes worth offering for this screen: 720 lines and half the screen, in its own shape. */
function sizes(screen: number[] | undefined): string[] {
  const [width, height] = screen?.length === 2 ? screen : [1920, 1080];
  const even = (n: number) => Math.round(n / 2) * 2;
  return [720, height / 2]
    .filter((lines) => lines < height)
    .map((lines) => `${even((width * lines) / height)}x${even(lines)}`);
}

export function resolutionOptions(screen: number[] | undefined, current: string, defaultLabel: string) {
  const options = [DEFAULT, ...sizes(screen)];
  // one picked in Steam that isn't in our short list
  if (current && !options.includes(current)) options.push(current);
  return options.map((data) => ({ data, label: data === DEFAULT ? defaultLabel : data }));
}

/** Live view of the game's resolution; fires again when it changes anywhere (Steam's UI too).
 * Never fires on a Steam that doesn't have the setting. */
export function registerForResolution(appid: string, onChange: (resolution: string) => void): () => void {
  const apps = window.SteamClient?.Apps;
  if (!apps?.RegisterForAppDetails || !apps?.SetAppResolutionOverride) return () => {};
  const registration = apps.RegisterForAppDetails(Number(appid), (details: any) => {
    if (typeof details?.strResolutionOverride === "string") onChange(details.strResolutionOverride || DEFAULT);
  });
  return () => registration?.unregister?.();
}

export function setResolution(appid: string, resolution: string): void {
  window.SteamClient?.Apps?.SetAppResolutionOverride?.(Number(appid), resolution);
}

/** What the resolution becomes when Lower Graphics changes to `level`, or null to leave it. It goes
 * down along with the graphics, and back up, unless a size was picked by hand or an upscaler
 * already draws the game small and needs the full size to fill. */
export function resolutionFor(level: string, screen: number[] | undefined, current: string, upscaled: boolean): string | null {
  const [small] = sizes(screen);
  if (!small || !current) return null;
  if (level && current === DEFAULT && !upscaled) return small;
  if (!level && current === small) return DEFAULT;
  return null;
}
