import { PanelSectionRow, SliderField } from "@decky/ui";
import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";

// SliderField has only onChange, so commits are debounced. The pending value lives in
// a ref so the unmount flush always sees the latest edit, not a stale first-render one.
const COMMIT_DELAY = 350;

// Hardware brightness is 0-255; the slider shows percent so it reads like the other two.
const briToPercent = (bri: number) => Math.round((bri / 255) * 100);
const percentToBri = (percent: number) => Math.round((percent / 100) * 255);

interface ColorControlsProps {
  hsv: [number, number, number];
  brightness: number;
  onCommit: (hsv: [number, number, number], brightness: number) => void;
}

// What each slider runs through, drawn as a strip of our own under it. Steam's slider markup has
// no stable class names any more (its CSS modules are hashed per client build), so colouring its
// track from here stopped working; a strip we draw ourselves doesn't depend on it.
function Strip({ background }: { background: string }) {
  return <div style={{ height: "8px", borderRadius: "4px", margin: "2px 0 10px", background }} />;
}

const SPECTRUM = "linear-gradient(to right, hsl(0,100%,50%), hsl(60,100%,50%), hsl(120,100%,50%), " +
  "hsl(180,100%,50%), hsl(240,100%,50%), hsl(300,100%,50%), hsl(360,100%,50%))";

export function ColorControls({ hsv, brightness, onCommit }: ColorControlsProps) {
  const [hue, saturation] = hsv;
  const [localH, setLocalH] = useState(hsv[0]);
  const [localS, setLocalS] = useState(hsv[1]);
  const [localBri, setLocalBri] = useState(brightness);
  const pending = useRef<{ hsv: [number, number, number]; bri: number } | null>(null);
  const onCommitRef = useRef(onCommit);
  onCommitRef.current = onCommit;

  // A commit response landing mid-drag would otherwise snap the slider backwards.
  useEffect(() => { if (!pending.current) setLocalH(hsv[0]); }, [hue]);
  useEffect(() => { if (!pending.current) setLocalS(hsv[1]); }, [saturation]);
  useEffect(() => { if (!pending.current) setLocalBri(brightness); }, [brightness]);

  const schedule = (h: number, s: number, bri: number) => {
    setLocalH(h);
    setLocalS(s);
    setLocalBri(bri);
    pending.current = { hsv: [h, s, 100], bri };
  };

  useEffect(() => {
    if (pending.current === null) return;
    const snapshot = pending.current;
    const timer = window.setTimeout(() => {
      pending.current = null;
      onCommitRef.current(snapshot.hsv, snapshot.bri);
    }, COMMIT_DELAY);
    return () => window.clearTimeout(timer);
  }, [localH, localS, localBri]);

  // QAM unmounts on close; flush any edit still in the debounce window.
  useEffect(
    () => () => {
      if (pending.current !== null) {
        const snapshot = pending.current;
        pending.current = null;
        onCommitRef.current(snapshot.hsv, snapshot.bri);
      }
    },
    [],
  );

  const setHue = (h: number) => schedule(h, localS, localBri);
  const setSaturation = (s: number) => schedule(localH, s, localBri);
  const setBrightness = (b: number) => schedule(localH, localS, b);

  return (
    <>
      <PanelSectionRow>
        <SliderField
          label={t("Color")}
          value={localH}
          min={0}
          max={359}
          step={1}
          validValues="range"
          bottomSeparator="none"
          onChange={setHue}
        />
        <Strip background={SPECTRUM} />
      </PanelSectionRow>
      <PanelSectionRow>
        <SliderField
          label={t("Saturation")}
          value={localS}
          min={0}
          max={100}
          step={1}
          showValue
          validValues="range"
          valueSuffix="%"
          bottomSeparator="none"
          onChange={setSaturation}
        />
        <Strip background={`linear-gradient(to right, hsl(0,0%,100%), hsl(${localH},100%,50%))`} />
      </PanelSectionRow>
      <PanelSectionRow>
        <SliderField
          label={t("Brightness")}
          value={briToPercent(localBri)}
          min={0}
          max={100}
          step={1}
          showValue
          validValues="range"
          valueSuffix="%"
          bottomSeparator="none"
          onChange={(percent: number) => setBrightness(percentToBri(percent))}
        />
        <Strip background={`linear-gradient(to right, hsl(0,0%,0%), hsl(${localH},${localS}%,50%))`} />
      </PanelSectionRow>
    </>
  );
}
