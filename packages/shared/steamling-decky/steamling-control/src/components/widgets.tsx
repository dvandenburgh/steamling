import { DialogButton, Dropdown, DropdownItem, Field, Focusable, PanelSectionRow } from "@decky/ui";
import type { CSSProperties, ReactNode } from "react";
import type { DropdownChoice } from "../types";

type Option = string | DropdownChoice;

// The look Steam gives the small text under a setting, so ours reads as part of the same row.
// Set here and not in a stylesheet: modals open in Steam's main window, where the panel's isn't.
const small: CSSProperties = { fontSize: "12px", lineHeight: "16px", color: "#b8bcbf", overflowWrap: "anywhere" };

/** The heading of a hand-built modal, matching the size Steam's own ConfirmModal titles use. */
export function ModalTitle({ children }: { children: ReactNode }) {
  return <div style={{ fontSize: "20px", fontWeight: 600, marginBottom: "8px" }}>{children}</div>;
}

/** A heading between groups of settings in a modal, where Steam has no PanelSection. */
export function ModalHeading({ children }: { children: ReactNode }) {
  return <div style={{ fontSize: "16px", fontWeight: 600, margin: "20px 0 8px" }}>{children}</div>;
}

/** A modal's buttons: one row, equal widths, wrapping when there are too many. */
export function ModalButtons({ children }: { children: ReactNode }) {
  return (
    <Focusable
      style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))", gap: "8px", marginTop: "16px" }}
      flow-children="horizontal"
    >
      {children}
    </Focusable>
  );
}

/** What a whole section is about, at its top. Text about one setting goes in that setting's
 * description instead; text at a tab's end is never scrolled to by the D-pad. */
export function Note({ children }: { children: ReactNode }) {
  return <div style={{ ...small, paddingBottom: "8px" }}>{children}</div>;
}

/** What went wrong, in the same words and color everywhere. Focusable, so the D-pad reaches it. */
export function Problem({ children }: { children: ReactNode }) {
  if (!children) return null;
  return <Field label={<span style={{ ...small, color: "#ff8080" }}>{children}</span>} focusable bottomSeparator="none" />;
}

/** A read-only line: a short value on the right, longer text below. Focusable, so the D-pad can
 * reach it: a line below a section's last control is otherwise never scrolled into view. */
export function Info({ label, value, description }: { label: ReactNode; value?: ReactNode; description?: ReactNode }) {
  return (
    <Field label={label} description={description} padding="compact" focusable>
      {value === undefined ? undefined : <div style={{ ...small, fontSize: "14px", lineHeight: "20px", textAlign: "right" }}>{value}</div>}
    </Field>
  );
}

export function SelectEdit({ label, description, value, options, onChange, placeholder }: {
  label?: ReactNode;
  description?: ReactNode;
  value: any;
  options: Option[];
  onChange: (data: any) => void;
  /** Shown in the box while nothing is picked, instead of leaving it blank. */
  placeholder?: string;
}) {
  const rgOptions = options.map((option) => (typeof option === "string" ? { data: option, label: option } : option));
  return (
    <PanelSectionRow>
      {label === undefined ? (
        <Dropdown selectedOption={value} rgOptions={rgOptions} strDefaultLabel={placeholder} onChange={(option) => onChange(option.data)} />
      ) : (
        <DropdownItem label={label} description={description} selectedOption={value} rgOptions={rgOptions} strDefaultLabel={placeholder} onChange={(option) => onChange(option.data)} />
      )}
    </PanelSectionRow>
  );
}

/** Two actions of equal weight, side by side. */
export function ButtonPair({ buttons }: { buttons: { label: string; onClick: () => void; disabled?: boolean }[] }) {
  return (
    <PanelSectionRow>
      <Focusable style={{ display: "flex", gap: "8px", padding: "8px 0" }} flow-children="horizontal">
        {buttons.map((button) => (
          <DialogButton key={button.label} style={{ flex: 1, minWidth: 0 }} disabled={button.disabled} onClick={button.onClick}>
            {button.label}
          </DialogButton>
        ))}
      </Focusable>
    </PanelSectionRow>
  );
}
