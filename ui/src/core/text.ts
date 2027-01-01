// How things read in the app.
import type { EmailAddress } from "./bindings/EmailAddress";
import type { Error as AppError } from "./bindings/Error";
import type { Folder } from "./bindings/Folder";
import type { FolderRole } from "./bindings/FolderRole";

const ROLE_NAMES: Partial<Record<FolderRole, string>> = {
  inbox: "Posteingang",
  drafts: "Entwürfe",
  sent: "Gesendet",
  archive: "Archiv",
  junk: "Spam",
  trash: "Papierkorb",
  all: "Alle Nachrichten",
};

export const folderName = (folder: Folder) => ROLE_NAMES[folder.role] ?? folder.name;

export const displayName = (address: EmailAddress | null) => address?.name ?? address?.address ?? "Unbekannter Absender";

export const isAppError = (error: unknown): error is AppError => typeof error === "object" && error !== null && "kind" in error;

export function errorText(error: unknown): string {
  if (!isAppError(error)) return `Das hat nicht geklappt: ${String(error)}`;
  switch (error.kind) {
    case "network":
      return `Der Server ist nicht erreichbar. Prüfe Verbindung, Servername und Port. (${error.detail})`;
    case "authentication":
      return `Der Server nimmt die Anmeldung nicht an. Prüfe Benutzername und Passwort. (${error.detail})`;
    case "refused":
      return `Der Server hat abgelehnt: ${error.detail}`;
    case "invalidAddress":
      return `„${error.detail}“ ist keine gültige E-Mail-Adresse.`;
    case "noRecipient":
      return "Trage mindestens einen Empfänger ein.";
    case "invalidAccount":
      return "Adresse und Serverdaten müssen vollständig sein. Ohne Verschlüsselung geht nur ein Server auf diesem Computer.";
    case "notFound":
      return "Das gibt es nicht mehr. Vielleicht wurde es gerade verschoben oder gelöscht.";
    case "folderNeeded":
      return `Den Ordner „${error.detail}“ braucht das Postfach selbst, er lässt sich nicht löschen.`;
    case "folderChanged":
      return "Der Ordner hat sich auf dem Server gerade geändert und wurde nicht gelöscht. Schließ das Fenster und versuch es noch einmal.";
    case "storage":
      return `Die lokale Datenbank meldet einen Fehler: ${error.detail}`;
    case "secrets":
      return `Windows konnte das Passwort nicht speichern oder lesen: ${error.detail}`;
    case "updateFailed":
      return `Das hat nicht geklappt, Depesche läuft unverändert weiter. Versuch es später noch einmal. (${error.detail})`;
    case "updateUntrusted":
      return `Die heruntergeladene Datei trägt nicht die Signatur von Depesche und wurde deshalb nicht installiert. (${error.detail})`;
    case "messageUnderWay":
      return "Eine Nachricht wird gerade gesendet oder lässt sich nicht speichern. Versuch es gleich noch einmal.";
    case "internal":
      return `In Depesche ist ein Fehler passiert. Aktualisiere, um es noch einmal zu versuchen. (${error.detail})`;
  }
}

const DAY_MS = 86_400_000;
const time = new Intl.DateTimeFormat("de", { hour: "2-digit", minute: "2-digit" });
const weekday = new Intl.DateTimeFormat("de", { weekday: "short" });
const dayAndMonth = new Intl.DateTimeFormat("de", { day: "numeric", month: "short" });
const fullDate = new Intl.DateTimeFormat("de", { day: "2-digit", month: "2-digit", year: "2-digit" });
const everything = new Intl.DateTimeFormat("de", { weekday: "long", day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });

/** Whole days between a time and today: 0 for today, 1 for yesterday. */
function daysAgo(timestamp: number): number {
  const midnight = (date: Date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
  return Math.round((midnight(new Date()) - midnight(new Date(timestamp * 1000))) / DAY_MS);
}

export function shortDate(timestamp: number): string {
  const date = new Date(timestamp * 1000);
  const days = daysAgo(timestamp);
  if (days <= 0) return time.format(date);
  if (days < 7) return `${weekday.format(date)} ${time.format(date)}`;
  return date.getFullYear() === new Date().getFullYear() ? dayAndMonth.format(date) : fullDate.format(date);
}

export const longDate = (timestamp: number) => everything.format(new Date(timestamp * 1000));

export function period(timestamp: number): string {
  const days = daysAgo(timestamp);
  if (days <= 0) return "Heute";
  if (days === 1) return "Gestern";
  if (days < 7) return "Diese Woche";
  if (days < 31) return "Diesen Monat";
  return "Älter";
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toLocaleString("de", { maximumFractionDigits: 1 })} MB`;
}

export const messagesText = (count: number) => (count === 1 ? "1 Nachricht" : `${count.toLocaleString("de")} Nachrichten`);
