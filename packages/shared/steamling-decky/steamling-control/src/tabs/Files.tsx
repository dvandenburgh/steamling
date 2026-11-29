import { AddGameSection } from "../components/AddGame";
import { FileSharing } from "../components/FileSharing";
import { RemoteAccess } from "../components/RemoteAccess";
import { SaveSync } from "../components/SaveSync";
import { SdCard } from "../components/SdCard";
import { UsbTransfer } from "../components/UsbTransfer";

// Getting games and files onto the handheld, and reaching it from another computer: the network
// ways first (both share the same at-home warning), then the cable, then the SD card, last
// because formatting is the only destructive action here.
export function Files() {
  return (
    <>
      <AddGameSection />
      <FileSharing />
      <RemoteAccess />
      <SaveSync />
      <UsbTransfer />
      <SdCard />
    </>
  );
}
