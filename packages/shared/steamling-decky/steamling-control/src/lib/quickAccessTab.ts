import { findInReactTree, getReactRoot } from "@decky/ui";
import { findSteamPart } from "./steamParts";

// Decky 4 adds its tab by swapping the function that draws the quick access menu. A menu that is on
// screen by then keeps the old one in its React node, so Decky looks that node up and swaps it there
// too. It starts from the handle on React's container, which is set once, while React keeps two
// copies of the tree and trades them with every render: the handle can lead to the older copy, from
// before the menu was there. Decky then finds nothing, and its tab stays away, with every plugin in
// it, until Steam's UI starts again. Whether that happens is down to timing, so it comes and goes
// between boots. This looks once more, from the copy that is on screen.

// The two ways Steam draws the menu, by the names in their code.
const MENUS = ["QuickAccessMenuBrowserView", "QuickAccessMenuEmbedded"];

// Steam can still be putting its pages up when Governor loads.
const LOOKS_MS = [0, 3000, 10000];

/** Puts Decky's function in the menu's node if it's missing there. True when it was. */
function repair(): boolean {
  const container = document.getElementById("root");
  const onScreen = container && (getReactRoot(container as any) as any)?.stateNode?.current;
  if (!onScreen) return false;
  let repaired = false;
  for (const name of MENUS) {
    const menu = findSteamPart((part) => typeof part?.type === "function" && String(part.type).includes(name));
    // Only where Decky did swap it: Decky 3 adds its tab another way.
    if (!menu?.type?.__deckyPatch) continue;
    const node: any = findInReactTree(onScreen, (candidate: any) => candidate?.elementType === menu);
    if (!node || node.type === menu.type) continue;
    node.type = menu.type;
    if (node.alternate) node.alternate.type = menu.type;
    repaired = true;
  }
  return repaired;
}

/** Steam draws the tab the next time the menu opens. Returns a function that stops looking. */
export function keepDeckyTab(): () => void {
  const timers = LOOKS_MS.map((delay) =>
    setTimeout(() => {
      try {
        if (!repair()) return;
        console.log("[Governor] Decky's tab was missing from the quick access menu, and is back");
        (window as any).__governorPutTabBack = true;
      } catch (error) {
      }
    }, delay));
  return () => timers.forEach(clearTimeout);
}
