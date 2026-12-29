import { openFilePicker, toaster } from "@decky/api";
import { ConfirmModal, TextField, showModal } from "@decky/ui";
import { useState } from "react";
import { applyConfig, configDir, exportConfig, readConfig } from "../backend";
import { availableCompatTools, resolveCompatTool, setCompatTool } from "../lib/compat";
import { ButtonPair, Note, Problem, SelectEdit } from "./widgets";
import type { ConfigPreview } from "../types";
import { t } from "../i18n";
import { errorText, formatDate } from "../lib/util";

function ExportNameModal({ game, base, onDone, closeModal }: {
  game: { appid: string; name: string };
  base: string;
  onDone: (path: string) => void;
  closeModal?: () => void;
}) {
  const [value, setValue] = useState(base);
  const [busy, setBusy] = useState(false);
  const overwriting = value.trim() === base;
  const submit = async () => {
    if (busy || !value.trim()) return;
    setBusy(true);
    try {
      const result = await exportConfig(game.appid, game.name, value.trim(), true);
      onDone(result.path);
    } catch (error) {
      toaster.toast({ title: t("Export failed"), body: errorText(error) });
    }
    closeModal?.();
  };
  return (
    <ConfirmModal
      strTitle={t("Export Settings")}
      strDescription={t("{base}.steamling.json is there from an earlier export. Leave the name to replace it, or change it to keep both.", { base })}
      strOKButtonText={busy ? t("Exporting…") : overwriting ? t("Replace") : t("Export")}
      bOKDisabled={busy || !value.trim()}
      onCancel={() => closeModal?.()}
      onOK={submit}
    >
      <TextField label={t("Name")} value={value} disabled={busy} onChange={(event) => setValue(event.target.value)} />
    </ConfirmModal>
  );
}

function ImportModal({ path, preview, game, onDone, closeModal }: {
  path: string;
  preview: ConfigPreview;
  game: { appid: string; name: string };
  onDone: () => void;
  closeModal?: () => void;
}) {
  const profiles = preview.games;
  const [source, setSource] = useState(profiles[0]?.appid || "");
  const [busy, setBusy] = useState(false);
  const from = [preview.device, preview.exported && formatDate(preview.exported)].filter(Boolean).join(", ");
  const profileOptions = profiles.map((profile) => ({ data: profile.appid, label: profile.name || profile.appid }));
  const envVars = profiles.find((profile) => profile.appid === source)?.envVars;
  const submit = async () => {
    if (busy || !source) return;
    setBusy(true);
    try {
      const result = await applyConfig(path, source, game.appid, game.name);
      if (result.protonTool) {
        const tools = await availableCompatTools(game.appid);
        const resolved = resolveCompatTool(result.protonTool, tools);
        if (resolved.tool) {
          setCompatTool(game.appid, resolved.tool);
          if (resolved.fallback) {
            toaster.toast({ title: t("Proton fallback"), body: t("{tool} isn't available, using {other}", { tool: result.protonTool, other: resolved.tool }) });
          }
        } else {
          toaster.toast({ title: t("Proton pick skipped"), body: t("{tool} isn't available here", { tool: result.protonTool }) });
        }
      }
      toaster.toast({ title: t("Settings imported"), body: game.name || game.appid });
    } catch (error) {
      toaster.toast({ title: t("Import failed"), body: errorText(error) });
    }
    closeModal?.();
    onDone();
  };
  return (
    <ConfirmModal
      strTitle={t("Import Settings")}
      strDescription={(from ? t("Exported from {from}.", { from }) + " " : "") + t("They replace the settings {name} has now.", { name: game.name || game.appid })}
      strOKButtonText={busy ? t("Importing…") : t("Import")}
      bOKDisabled={busy || !source}
      onCancel={() => closeModal?.()}
      onOK={submit}
    >
      {profiles.length > 1 ? (
        <SelectEdit label={t("Settings From")} value={source} options={profileOptions} onChange={(id) => setSource(String(id))} />
      ) : (
        <Note>{t("Settings from: {name}", { name: profiles[0]?.name || profiles[0]?.appid || "" })}</Note>
      )}
      {envVars ? (
        <Problem>{t("They set environment variables, which can make a game run commands. Import them only if you trust who made the file: {vars}", { vars: envVars })}</Problem>
      ) : null}
    </ConfirmModal>
  );
}

/** A game's settings as a file. There's nothing to export until the game has its own (`own`);
 * importing turns them on. */
export function ShareSettings({ game, own, reload }: {
  game: { appid: string; name: string };
  own: boolean;
  reload: () => void;
}) {
  const doExport = async () => {
    try {
      const result = await exportConfig(game.appid, game.name || "", "", false);
      if (result.exists) {
        showModal(
          <ExportNameModal
            game={{ appid: game.appid, name: game.name || "" }}
            base={result.base}
            onDone={(path) => toaster.toast({ title: t("Settings exported"), body: path })}
          />,
        );
        return;
      }
      toaster.toast({ title: t("Settings exported"), body: result.path });
    } catch (error) {
      toaster.toast({ title: t("Export failed"), body: errorText(error) });
    }
  };
  const doImport = async () => {
    let path = "";
    try {
      const dir = await configDir().catch(() => "/home/deck");
      // 0 = FileSelectionType.FILE (same const-enum note as AddGame).
      const picked = await openFilePicker(0, dir, true, true);
      path = picked?.path || "";
    } catch (error) {
      return; // picker closed without a selection
    }
    if (!path) return;
    try {
      const preview = await readConfig(path);
      showModal(<ImportModal path={path} preview={preview} game={game} onDone={reload} />);
    } catch (error) {
      toaster.toast({ title: t("Import failed"), body: errorText(error) });
    }
  };
  return (
    <>
      <Note>{t("This game's settings and Proton pick as a file in ~/SteamlingGameConfigs, for another handheld or a friend.")}</Note>
      <ButtonPair buttons={[{ label: t("Export"), onClick: doExport, disabled: !own }, { label: t("Import"), onClick: doImport }]} />
    </>
  );
}
