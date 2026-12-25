import { toaster } from "@decky/api";
import { DialogButton, ModalRoot } from "@decky/ui";
import { useEffect, useState } from "react";
import { t } from "../i18n";
import { copyText } from "../lib/clipboard";
import { getLaunchOptions, neuralScaleLine, neuralScaleTokens, setNeuralScaleOptions } from "../lib/launchOptions";
import { launchTokens, otherTokens } from "../lib/neuralscale";
import type { Config, GameRef } from "../types";
import { NeuralScaleFields } from "./NeuralScaleFields";
import { ModalButtons, ModalTitle, Note } from "./widgets";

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
  const onGame = current ? neuralScaleTokens(current) : [];
  const tokens = [...launchTokens(values), ...otherTokens(onGame)];
  const line = neuralScaleLine(tokens);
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
      <Note>
        {appid
          ? t("Pick the settings, then copy the line or add it to {name}. Launch options win over Governor's settings.", { name })
          : t("Pick the settings, copy the line and paste it into the game's Properties, under Launch Options. Launch options win over Governor's settings.")}
      </Note>
      <NeuralScaleFields
        config={{ ...config, game: null }}
        appid={appid}
        values={values}
        patch={(patch) => setValues((old) => ({ ...old, ...patch }))}
        automatic={false}
      />
      <div style={codeStyle}>{line}</div>
      {onGame.length ? (
        <Note>{t("{name}'s launch options already set: {tokens}", { name, tokens: onGame.join(" ") })}</Note>
      ) : null}
      <ModalButtons>
        <DialogButton onClick={copy}>{t("Copy")}</DialogButton>
        {appid ? (
          <DialogButton disabled={current === null} onClick={() => put(tokens)}>
            {t("Add to Game")}
          </DialogButton>
        ) : null}
        {onGame.length ? (
          <DialogButton onClick={() => put([])}>{t("Remove from Game")}</DialogButton>
        ) : null}
        <DialogButton onClick={() => closeModal?.()}>{t("Close")}</DialogButton>
      </ModalButtons>
    </ModalRoot>
  );
}
