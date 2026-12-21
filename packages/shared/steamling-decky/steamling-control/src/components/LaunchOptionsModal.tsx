import { toaster } from "@decky/api";
import { DialogButton, Focusable, ModalRoot } from "@decky/ui";
import { useEffect, useState } from "react";
import { t } from "../i18n";
import { copyText } from "../lib/clipboard";
import { getLaunchOptions, neuralScaleLine, neuralScaleTokens, setNeuralScaleOptions } from "../lib/launchOptions";
import { launchTokens } from "../lib/neuralscale";
import type { Config, GameRef } from "../types";
import { NeuralScaleFields } from "./NeuralScaleFields";
import { ModalTitle } from "./widgets";

const codeStyle = {
  fontFamily: "monospace",
  fontSize: "13px",
  lineHeight: "18px",
  wordBreak: "break-all" as const,
  padding: "8px 10px",
  margin: "8px 0",
  borderRadius: "4px",
  background: "rgba(255, 255, 255, 0.08)",
};

/** Builds NeuralScale's settings into Steam launch options: copied to paste wherever they're
 * wanted, or put straight onto the game, keeping whatever else its launch options say. */
export function LaunchOptionsModal({ config, game, initial, onChange, closeModal }: {
  config: Config;
  game: GameRef | null;
  initial: Record<string, any>;
  onChange?: () => void;
  closeModal?: () => void;
}) {
  const [values, setValues] = useState<Record<string, any>>(() => ({ ...initial }));
  const [current, setCurrent] = useState<string | null>(null);
  const appid = game?.appid || "";
  const name = game?.name || "";
  const tokens = launchTokens(values);
  const line = neuralScaleLine(tokens);
  const onGame = current ? neuralScaleTokens(current) : [];
  const reread = () => {
    if (appid) getLaunchOptions(appid).then(setCurrent);
  };
  useEffect(reread, [appid]);

  const copy = async (event: { currentTarget?: EventTarget | null }) => {
    // The button's own window: the one that has focus, so the copy is allowed.
    const doc = (event.currentTarget as HTMLElement | null)?.ownerDocument || document;
    const copied = await copyText(line, doc);
    toaster.toast(
      copied
        ? { title: t("Launch options copied"), body: t("Paste them into the game's Properties, under Launch Options.") }
        : { title: t("Couldn't copy"), body: t("Use Add to Game instead, or type the line in.") }
    );
  };
  const put = async (next: string[]) => {
    const done = await setNeuralScaleOptions(appid, next);
    if (!done) {
      toaster.toast({ title: t("Couldn't change the launch options"), body: t("Steam didn't answer. Try again in a moment.") });
      return;
    }
    toaster.toast({
      title: next.length ? t("Added to {name}", { name }) : t("Removed from {name}", { name }),
      body: t("From the game's next launch."),
    });
    reread();
    onChange?.();
  };

  return (
    <ModalRoot closeModal={closeModal}>
      <ModalTitle>{t("NeuralScale Launch Options")}</ModalTitle>
      <div style={{ fontSize: "13px", opacity: 0.75 }}>
        {appid
          ? t("The same settings as the NeuralScale tab, as Steam launch options for {name}. Launch options win over Governor's settings, and they stay with the game. Pick the settings, then copy the line or add it to the game.", { name })
          : t("The same settings as the NeuralScale tab, as Steam launch options for one game. Launch options win over Governor's settings, and they stay with the game. Pick the settings, then copy the line and paste it into the game's Properties, under Launch Options.")}
      </div>
      <NeuralScaleFields
        config={{ ...config, game: null }}
        appid={appid}
        values={values}
        patch={(patch) => setValues((old) => ({ ...old, ...patch }))}
        automatic={false}
      />
      <div style={codeStyle}>{line}</div>
      {onGame.length ? (
        <div style={{ fontSize: "13px", opacity: 0.75 }}>
          {t("{name}'s launch options already set: {tokens}", { name, tokens: onGame.join(" ") })}
        </div>
      ) : null}
      <Focusable style={{ display: "flex", flexWrap: "wrap", gap: "8px", marginTop: "12px" }}>
        <DialogButton style={{ flex: "1 1 40%" }} onClick={copy}>{t("Copy")}</DialogButton>
        {appid ? (
          <DialogButton style={{ flex: "1 1 40%" }} disabled={current === null} onClick={() => put(tokens)}>
            {t("Add to Game")}
          </DialogButton>
        ) : null}
        {onGame.length ? (
          <DialogButton style={{ flex: "1 1 40%" }} onClick={() => put([])}>{t("Remove from Game")}</DialogButton>
        ) : null}
        <DialogButton style={{ flex: "1 1 40%" }} onClick={() => closeModal?.()}>{t("Close")}</DialogButton>
      </Focusable>
    </ModalRoot>
  );
}
