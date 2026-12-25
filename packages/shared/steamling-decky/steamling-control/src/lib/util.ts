export function clone<T>(obj: T): T {
  return JSON.parse(JSON.stringify(obj));
}

// Decimal units, the way Steam and file managers show sizes.
export function formatBytes(bytes: number): string {
  if (bytes < 1e6) return `${Math.max(0, Math.round(bytes / 1e3))} KB`;
  if (bytes < 1e9) return `${Math.round(bytes / 1e6)} MB`;
  return `${(bytes / 1e9).toFixed(1)} GB`;
}

// A date and time from the backend (ISO 8601, UTC) in local time, with the month as a word so the
// day and month can't be read the wrong way round.
export function formatDate(iso: string): string {
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

// What a failed backend call says, without the "Error: " and "[Errno 28] " the runtime puts in
// front of it.
export function errorText(error: unknown): string {
  return String((error as any)?.message ?? error).replace(/^(\w*Error|Exception): /, "").replace(/^\[Errno \d+\] /, "");
}
