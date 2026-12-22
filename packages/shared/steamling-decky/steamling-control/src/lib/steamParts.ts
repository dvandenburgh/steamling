import { findModuleExport } from "@decky/ui";

type Filter = (part: any) => boolean;

// Steam's Vite UI keeps most of its parts private to the file they are written in, where a search
// of what files export can't see them. Decky 4 reads the inside of each file too, as findVar; Decky
// 3, on the webpack UI, has no such thing and doesn't need it.
const findVar: ((filter: Filter) => any) | undefined = (window as any).DFL?.findVar;

/** Can this Decky look inside Steam's files, not only at what they export? */
export const seesPrivateParts = typeof findVar === "function";

/** A part of Steam's own code, exported or not; undefined when it isn't there. */
export function findSteamPart(filter: Filter): any {
  return findModuleExport(filter) ?? findVar?.(filter);
}
