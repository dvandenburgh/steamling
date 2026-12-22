import { PanelSection } from "@decky/ui";
import { AddGameSection } from "../components/AddGame";
import { FileSharing } from "../components/FileSharing";
import { RemoteAccess } from "../components/RemoteAccess";
import { SaveSync } from "../components/SaveSync";
import { SdCard } from "../components/SdCard";
import { UsbTransfer } from "../components/UsbTransfer";
import { t } from "../i18n";

// Getting games and files onto the handheld, and reaching it from another computer. The SD card is
// last because formatting is the only destructive action here.
export function Files() {
  return (
    <>
      <AddGameSection />
      <PanelSection title={t("FILE TRANSFER")}>
        <FileSharing />
        <UsbTransfer />
      </PanelSection>
      <SaveSync />
      <RemoteAccess />
      <SdCard />
    </>
  );
}
