import { toaster, useQuickAccessVisible } from "@decky/api";
import { ButtonItem, Field, PanelSection, PanelSectionRow, Tabs } from "@decky/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { getConfig, saveTweaks } from "./backend";
import { MenuWidthStyle } from "./components/MenuWidth";
import { useDebouncedSave } from "./hooks/useDebouncedSave";
import { QamVisible } from "./hooks/useQamVisible";
import { tabIcons } from "./icons";
import { hw } from "./components/GameFields";
import { currentGame, isListed } from "./lib/games";
import { onGameLifetime } from "./lib/touch";
import { styles } from "./styles";
import { Controller } from "./tabs/Controller";
import { Files } from "./tabs/Files";
import { NeuralScale } from "./tabs/NeuralScale";
import { Performance } from "./tabs/Performance";
import { System } from "./tabs/System";
import { ThisGame } from "./tabs/ThisGame";
import type { Config } from "./types";
import { errorText } from "./lib/util";
import { t } from "./i18n";

// A loader whose API lacks the hook gets the old behaviour (always treated as open) instead of
// a crash; the choice is fixed per load, so hook order stays stable.
const useVisible: () => boolean = typeof useQuickAccessVisible === "function" ? useQuickAccessVisible : () => true;

export function Content() {
  const [tab, setTab] = useState("ThisGame");
  const [config, setConfig] = useState<Config | null>(null);
  const [loadError, setLoadError] = useState("");
  const savedTweaksSnapshot = useRef("");
  const lastRunning = useRef("");
  const visible = useVisible();
  const configRef = useRef(config);
  configRef.current = config;
  const load = useCallback(async () => {
    try {
      const next = await getConfig();
      next.game = currentGame();
      // A game that has just started is picked for you. Otherwise the pick stays, so what you
      // change after closing a game or this menu still goes to that game and not to Default.
      const running = next.game?.appid || "";
      const started = running !== "" && running !== lastRunning.current;
      lastRunning.current = running;
      const picked = configRef.current?.selectedGame;
      next.selectedGame = started ? next.game : picked?.appid && !isListed(next, picked.appid) ? null : picked;
      savedTweaksSnapshot.current = JSON.stringify(next.tweaks);
      setConfig(next);
      setLoadError("");
    } catch (error) {
      setLoadError(errorText(error));
    }
  }, []);
  // The settings go back to what is really saved, and it's said why. A toast, since the change can
  // have been made anywhere down the page.
  const notSaved = useCallback((error: unknown) => {
    toaster.toast({ title: t("Not saved"), body: errorText(error) });
    load();
  }, [load]);
  useEffect(() => {
    load();
  }, [load]);
  // Mounted once for the whole session, so re-read on every open: games installed since, and
  // edits saved from a library context-menu modal, which this copy would otherwise overwrite
  // on its next save. Skipped while an edit of our own is still waiting to be saved.
  const wasVisible = useRef(visible);
  useEffect(() => {
    const opened = visible && !wasVisible.current;
    wasVisible.current = visible;
    if (!opened) return;
    const current = configRef.current;
    if (current && JSON.stringify(current.tweaks) !== savedTweaksSnapshot.current) return;
    load();
  }, [visible, load]);
  // Track the running game so opening the QAM mid-game edits that game's profile: read on every
  // open, then on Steam's own start/stop notifications rather than by polling. The router may
  // update a moment after the notification, hence the short delay.
  useEffect(() => {
    if (!config || !visible) return;
    let cancelled = false;
    const refreshRuntime = () => {
      try {
        const runtimeGame = currentGame();
        if (cancelled) return;
        setConfig((current) => {
          if (!current) return current;
          if ((current.game?.appid || "") === (runtimeGame?.appid || "") && (current.game?.name || "") === (runtimeGame?.name || "")) return current;
          return { ...current, game: runtimeGame };
        });
      } catch (error) {
      }
    };
    let timer: number | undefined;
    const unsubscribe = onGameLifetime(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(refreshRuntime, 500);
    });
    refreshRuntime();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      unsubscribe();
    };
  }, [!!config, visible]);
  useDebouncedSave({ config, field: "tweaks", snapshot: savedTweaksSnapshot, save: saveTweaks, setConfig, onError: notSaved });

  if (!config) {
    return (
      <PanelSection>
        {loadError ? (
          <PanelSectionRow>
            <ButtonItem layout="below" label={t("Governor couldn't read its settings.")} description={loadError} onClick={load}>
              {t("Try Again")}
            </ButtonItem>
          </PanelSectionRow>
        ) : (
          <Field label={t("Loading…")} />
        )}
      </PanelSection>
    );
  }

  const tabContent = (content: ReactNode) => (
    <div className="steamling-control-tab-content">{content}</div>
  );
  // The open tab says its name beside its icon; the others are icons only, so all six fit.
  const title = (id: keyof typeof tabIcons, name: string) => (
    <div className="steamling-control-tab">
      {tabIcons[id]}
      {tab === id ? <span>{name}</span> : null}
    </div>
  );
  const tabs = [
    { id: "ThisGame", title: title("ThisGame", t("This Game")), content: tabContent(<ThisGame config={config} setConfig={setConfig} reload={load} />) },
    // Only on a handheld with the neuralscale package.
    ...(hw(config).upscaler
      ? [{ id: "NeuralScale", title: title("NeuralScale", t("NeuralScale")), content: tabContent(<NeuralScale config={config} setConfig={setConfig} />) }]
      : []),
    { id: "Performance", title: title("Performance", t("Performance")), content: tabContent(<Performance config={config} setConfig={setConfig} reload={load} />) },
    { id: "Controller", title: title("Controller", t("Controller")), content: tabContent(<Controller config={config} setConfig={setConfig} reload={load} />) },
    { id: "Files", title: title("Files", t("Files")), content: tabContent(<Files />) },
    { id: "System", title: title("System", t("System")), content: tabContent(<System />) },
  ];
  return (
    <QamVisible.Provider value={visible}>
      <div className="steamling-control-tabs">
        <style>{styles}</style>
        <MenuWidthStyle />
        <Tabs activeTab={tab} onShowTab={setTab} tabs={tabs} />
      </div>
    </QamVisible.Provider>
  );
}
