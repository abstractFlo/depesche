import { ClipboardPaste, Copy, ExternalLink, Link, MailPlus, Scissors, TextSelect, Type } from "lucide-react";
import { followLink, mailAddress } from "../core/links";
import type { MailClient } from "../core/mail-client";
import type { MenuEntry, MenuItemEntry } from "./context-menu";

export const copyEntry = (label: string, text: string): MenuItemEntry => ({ label, icon: Copy, run: () => void navigator.clipboard.writeText(text) });

/** Pastes as Ctrl+V does: whoever listens for the event may take it, otherwise the text goes in as if typed. */
async function paste(field: HTMLElement, plain: boolean) {
  const content = new DataTransfer();
  for (const item of await navigator.clipboard.read()) {
    for (const type of ["text/plain", "text/html"]) {
      if (item.types.includes(type) && !(plain && type === "text/html")) content.setData(type, await (await item.getType(type)).text());
    }
  }
  field.focus();
  const isUnhandled = field.dispatchEvent(new ClipboardEvent("paste", { clipboardData: content, bubbles: true, cancelable: true }));
  if (isUnhandled) document.execCommand("insertText", false, content.getData("text/plain"));
}

function fieldEntries(field: HTMLElement): MenuEntry[] {
  const isPlain = field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement;
  const isSecret = field instanceof HTMLInputElement && field.type === "password";
  // read here, because opening the menu must not cost the field its selection
  const selected = isPlain ? field.selectionStart !== field.selectionEnd || field.type === "email" : !document.getSelection()?.isCollapsed;
  const run = (command: string) => () => {
    field.focus();
    document.execCommand(command);
  };
  const pasteAs = (plain: boolean) => () => void paste(field, plain).catch(() => undefined);
  return [
    { label: "Ausschneiden", icon: Scissors, keys: "Strg+X", disabled: !selected || isSecret, run: run("cut") },
    { label: "Kopieren", icon: Copy, keys: "Strg+C", disabled: !selected || isSecret, run: run("copy") },
    { label: "Einfügen", icon: ClipboardPaste, keys: "Strg+V", run: pasteAs(false) },
    ...(isPlain ? [] : [{ label: "Als reinen Text einfügen", icon: Type, run: pasteAs(true) }]),
    "line",
    { label: "Alles auswählen", icon: TextSelect, keys: "Strg+A", run: run("selectAll") },
  ];
}

/** What there is under the pointer, also inside the frame that shows a message. */
function elementAt(target: Element, x: number, y: number): Element {
  if (!(target instanceof HTMLIFrameElement)) return target;
  const { left, top } = target.getBoundingClientRect();
  return target.contentDocument?.elementFromPoint(x - left, y - top) ?? target;
}

const EDITABLE = "input:not([type=radio], [type=checkbox]), textarea, [contenteditable=true]";

/** The entries for the text, link or field under the pointer. `isField`: nothing else applies there. */
export function textMenu(client: MailClient, target: Element, x: number, y: number): { entries: MenuEntry[]; isField: boolean } {
  const field = target.closest<HTMLElement>(EDITABLE);
  if (field) return { entries: field.matches(":disabled") ? [] : fieldEntries(field), isField: true };

  const element = elementAt(target, x, y);
  const page = element.ownerDocument;
  const entries: MenuEntry[] = [];
  const href = element.closest("a[href]")?.getAttribute("href");
  if (href) {
    const address = mailAddress(href);
    entries.push({ label: address === null ? "Link öffnen" : `Nachricht an ${address}`, icon: address === null ? ExternalLink : MailPlus, run: () => void followLink(client, href).catch(() => undefined) });
    entries.push({ ...copyEntry(address === null ? "Link-Adresse kopieren" : "Adresse kopieren", address ?? href), icon: address === null ? Link : Copy }, "line");
  }
  const selection = page.getSelection();
  if (selection && !selection.isCollapsed && selection.containsNode(element, true)) entries.push({ label: "Kopieren", icon: Copy, keys: "Strg+C", run: () => void page.execCommand("copy") });
  const text = page === document ? element.closest(".selectable") : page.body;
  if (text) entries.push({ label: "Alles auswählen", icon: TextSelect, run: () => selection?.selectAllChildren(text) });
  return { entries, isField: false };
}
