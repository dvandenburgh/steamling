import { useEffect, useState } from "react";
import { suitsAutomatic } from "../backend";
import { useQamVisible } from "./useQamVisible";

export type Suits = boolean | "anti-cheat" | "gave-up" | null;

/** Whether Automatic upscales this game, as its last launch found: "anti-cheat" if that keeps it
 * away, "gave-up" if the game wouldn't run with it, and null if that isn't known, or `on` is
 * false. */
export function useSuitsAutomatic(appid: string, on: boolean): Suits {
  const [suits, setSuits] = useState<Suits>(null);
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
  return suits;
}
