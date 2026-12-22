import { ButtonItem, ConfirmModal, PanelSection, PanelSectionRow, showModal } from "@decky/ui";
import { useState } from "react";
import { restartGameMode } from "../backend";
import { t } from "../i18n";
import { errorText } from "../lib/util";
import { MenuWidthSetting } from "./MenuWidth";
import { Problem } from "./widgets";

/** Game mode itself: how wide this menu is, and starting it again when it gets stuck. */
export function GameMode() {
  const [error, setError] = useState("");
  const confirmRestart = () =>
    showModal(
      <ConfirmModal
        strTitle={t("Restart Game Mode")}
        strDescription={t("Closes Steam and any running game, then brings game mode back up. Unsaved progress in a running game is lost.")}
        strOKButtonText={t("Restart")}
        onOK={() => restartGameMode().catch((err) => setError(errorText(err)))}
      />
    );
  return (
    <PanelSection title={t("GAME MODE")}>
      <MenuWidthSetting />
      <PanelSectionRow>
        <ButtonItem layout="below" description={t("For when Steam or the screen gets stuck.")} onClick={confirmRestart}>
          {t("Restart Game Mode")}
        </ButtonItem>
      </PanelSectionRow>
      <Problem>{error}</Problem>
    </PanelSection>
  );
}
