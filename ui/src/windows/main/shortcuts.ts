import { useEffect, useRef } from "react";
import { keyName } from "../../core/browser-keys";

type Command = "next" | "previous" | "extendDown" | "extendUp" | "selectAll" | "clear" | "archive" | "remove" | "toggleSeen" | "toggleFlagged" | "compose" | "reply" | "replyAll" | "forward" | "search" | "refresh" | "toggleSidebar" | "settings" | "help";

interface Shortcut {
  command: Command;
  /** As `keyName` gives them. */
  keys: string[];
  /** Also works while a text field has the focus. */
  inFields?: boolean;
}

const SHORTCUTS: Shortcut[] = [
  { command: "next", keys: ["ArrowDown", "j"] },
  { command: "previous", keys: ["ArrowUp", "k"] },
  { command: "extendDown", keys: ["Shift+ArrowDown"] },
  { command: "extendUp", keys: ["Shift+ArrowUp"] },
  { command: "selectAll", keys: ["Ctrl+a"] },
  { command: "clear", keys: ["Escape"] },
  { command: "archive", keys: ["e"] },
  { command: "remove", keys: ["Delete"] },
  { command: "toggleSeen", keys: ["u"] },
  { command: "toggleFlagged", keys: ["s"] },
  { command: "compose", keys: ["n", "Ctrl+n"], inFields: true },
  { command: "reply", keys: ["r", "Ctrl+r"] },
  { command: "replyAll", keys: ["a", "Ctrl+Shift+r"] },
  { command: "forward", keys: ["f"] },
  { command: "search", keys: ["/", "Ctrl+f"], inFields: true },
  { command: "refresh", keys: ["F5"], inFields: true },
  { command: "toggleSidebar", keys: ["Ctrl+b"], inFields: true },
  { command: "settings", keys: ["Ctrl+,"], inFields: true },
  { command: "help", keys: ["F1"], inFields: true },
];

/** The overview in the settings. */
export const SHORTCUT_GROUPS: { name: string; entries: [text: string, ...keys: string[]][] }[] = [
  {
    name: "Auswählen",
    entries: [
      ["Nächste oder vorige Nachricht", "↓ ↑", "J K"],
      ["Auswahl erweitern", "Umschalt+↓ ↑", "Umschalt+Klick"],
      ["Einzelne dazunehmen oder abwählen", "Strg+Klick"],
      ["Alle im Ordner auswählen", "Strg+A"],
      ["Auswahl aufheben", "Esc"],
    ],
  },
  {
    name: "Ausgewählte Nachrichten",
    entries: [
      ["Archivieren", "E"],
      ["Löschen", "Entf"],
      ["Gelesen oder ungelesen", "U"],
      ["Stern setzen oder entfernen", "S"],
    ],
  },
  {
    name: "Schreiben",
    entries: [
      ["Neue Nachricht", "Strg+N", "N"],
      ["Antworten", "Strg+R", "R"],
      ["Allen antworten", "Strg+Umschalt+R", "A"],
      ["Weiterleiten", "F"],
      ["Senden", "Strg+Enter"],
    ],
  },
  {
    name: "Allgemein",
    entries: [
      ["Suchen", "Strg+F", "/"],
      ["Jetzt abrufen", "F5"],
      ["Ordner ein- oder ausklappen", "Strg+B"],
      ["Einstellungen", "Strg+,"],
      ["Diese Übersicht", "F1"],
    ],
  },
];

const FIELDS = "input, textarea, select, [contenteditable=true]";

export function useShortcuts(run: Record<Command, () => void>) {
  const latest = useRef(run);
  latest.current = run;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      if (event.altKey || event.metaKey || target?.closest("dialog, [popover]")) return;
      const name = keyName(event);
      const shortcut = SHORTCUTS.find(({ keys }) => keys.includes(name));
      if (!shortcut) return;
      // a bare letter is text there
      if (target?.closest(FIELDS) && !(shortcut.inFields && name.length > 1)) return;
      // in the text of a message it marks that text
      if (shortcut.command === "selectAll" && target?.closest(".selectable, iframe")) return;
      event.preventDefault();
      latest.current[shortcut.command]();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
