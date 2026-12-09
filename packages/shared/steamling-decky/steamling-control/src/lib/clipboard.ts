/** Puts text on the clipboard. The quick access menu has no clipboard API of its own, so this
 * selects the text in a hidden box and copies it the old way, as Decky's own settings do. */
export async function copyText(text: string, doc: Document = document): Promise<boolean> {
  const area = doc.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  Object.assign(area.style, { position: "fixed", top: "0", left: "0", opacity: "0" });
  const previous = doc.activeElement as HTMLElement | null;
  doc.body.appendChild(area);
  area.focus();
  area.select();
  let copied = false;
  try {
    copied = doc.execCommand("copy");
  } catch (error) {
  }
  doc.body.removeChild(area);
  previous?.focus?.();
  if (copied) return true;
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch (error) {
    return false;
  }
}
