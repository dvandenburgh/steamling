import { Dropdown, DropdownItem, Field, PanelSectionRow } from "@decky/ui";
import type { ReactNode } from "react";
import type { DropdownChoice } from "../types";

type Option = string | DropdownChoice;

/** The heading of a hand-built modal, matching the size Steam's own ConfirmModal titles use. */
export function ModalTitle({ children }: { children: ReactNode }) {
  return <div style={{ fontSize: "20px", fontWeight: 600, marginBottom: "8px" }}>{children}</div>;
}

/** A read-only line (a status, a reading, an error). Focusable, so the D-pad can reach it: a line
 * below a section's last control is otherwise never scrolled into view. */
export function Info({ label, description }: { label: ReactNode; description?: ReactNode }) {
  return <Field label={label} description={description} focusable />;
}

export function SelectEdit({ label, value, options, onChange }: {
  label?: ReactNode;
  value: any;
  options: Option[];
  onChange: (data: any) => void;
}) {
  const rgOptions = options.map((option) => (typeof option === "string" ? { data: option, label: option } : option));
  return (
    <PanelSectionRow>
      {label === undefined ? (
        <Dropdown selectedOption={value} rgOptions={rgOptions} onChange={(option) => onChange(option.data)} />
      ) : (
        <DropdownItem label={label} selectedOption={value} rgOptions={rgOptions} onChange={(option) => onChange(option.data)} />
      )}
    </PanelSectionRow>
  );
}
