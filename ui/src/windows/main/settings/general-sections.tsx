import { Segments, Select, Switch } from "../../../components/controls";
import { useNotices } from "../../../components/notices";
import type { Settings } from "../../../core/bindings/Settings";
import { useClient } from "../../../core/context";
import { SettingRow } from "./setting-row";
import type { SectionProps } from "./settings-page";

function useChange(settings: Settings) {
  const client = useClient();
  const { attempt } = useNotices();
  return (part: Partial<Settings>) => void attempt(() => client.saveSettings({ ...settings, ...part }));
}

function NumberSelect({ label, value, options, onChange }: { label: string; value: number; options: [number, string][]; onChange: (value: number) => void }) {
  return (
    <Select aria-label={label} className="w-44! shrink-0" value={value} onChange={(event) => onChange(Number(event.target.value))}>
      {options.map(([option, text]) => (
        <option key={option} value={option}>
          {text}
        </option>
      ))}
    </Select>
  );
}

export function AppearanceSection({ settings }: SectionProps) {
  const change = useChange(settings);
  return (
    <>
      <SettingRow name="Design" hint="„System“ folgt der Einstellung von Windows.">
        <Segments label="Design" value={settings.theme} options={[["system", "System"], ["light", "Hell"], ["dark", "Dunkel"]]} onChange={(theme) => change({ theme })} />
      </SettingRow>
      <SettingRow name="Nachrichtenliste" hint="Kompakt lässt die Vorschauzeile weg und zeigt mehr Nachrichten.">
        <Segments label="Nachrichtenliste" value={settings.density} options={[["comfortable", "Normal"], ["compact", "Kompakt"]]} onChange={(density) => change({ density })} />
      </SettingRow>
    </>
  );
}

export function ReadingSection({ settings }: SectionProps) {
  const change = useChange(settings);
  return (
    <>
      <SettingRow name="Unterhaltungen zusammenfassen" hint="Antworten stehen mit der ursprünglichen Nachricht in einer Zeile, auch deine eigenen.">
        <Switch label="Unterhaltungen zusammenfassen" checked={settings.groupConversations} onChange={(groupConversations) => change({ groupConversations })} />
      </SettingRow>
      <SettingRow name="Reihenfolge in Unterhaltungen">
        <Segments label="Reihenfolge" value={settings.newestMessageFirst ? "newest" : "oldest"} options={[["oldest", "Älteste oben"], ["newest", "Neueste oben"]]} onChange={(order) => change({ newestMessageFirst: order === "newest" })} />
      </SettingRow>
      <SettingRow name="Als gelesen markieren">
        <Segments label="Als gelesen markieren" value={settings.markRead} options={[["immediately", "Sofort"], ["afterDelay", "Nach 2 s"], ["manually", "Von Hand"]]} onChange={(markRead) => change({ markRead })} />
      </SettingRow>
      <SettingRow name="Externe Bilder immer laden" hint="Damit erfährt der Absender, wann und von wo du eine Nachricht öffnest. Ausgeschaltet fragt Depesche bei jeder Nachricht.">
        <Switch label="Externe Bilder immer laden" checked={settings.loadRemoteImages} onChange={(loadRemoteImages) => change({ loadRemoteImages })} />
      </SettingRow>
    </>
  );
}

export function ComposingSection({ settings }: SectionProps) {
  const change = useChange(settings);
  return (
    <>
      <SettingRow name="Neue Nachrichten schreiben als" hint="Formatierte Nachrichten enthalten immer auch eine Textfassung.">
        <Segments label="Format" value={settings.composeFormat} options={[["html", "Formatiert"], ["plain", "Nur Text"]]} onChange={(composeFormat) => change({ composeFormat })} />
      </SettingRow>
      <SettingRow name="Beim Antworten zitieren" hint="Setzt die ursprüngliche Nachricht unter deine Antwort.">
        <Switch label="Beim Antworten zitieren" checked={settings.quoteOriginal} onChange={(quoteOriginal) => change({ quoteOriginal })} />
      </SettingRow>
    </>
  );
}

export function SyncSection({ settings }: SectionProps) {
  const change = useChange(settings);
  return (
    <>
      <SettingRow name="Alle Ordner abgleichen" hint="Neue Nachrichten im Posteingang meldet der Server sofort, wenn er das kann.">
        <NumberSelect label="Alle Ordner abgleichen" value={settings.syncIntervalMinutes} options={[[1, "Jede Minute"], [5, "Alle 5 Minuten"], [15, "Alle 15 Minuten"], [60, "Jede Stunde"]]} onChange={(syncIntervalMinutes) => change({ syncIntervalMinutes })} />
      </SettingRow>
      <SettingRow name="Nachrichten je Ordner" hint="So viele der neuesten Nachrichten liegen auf diesem Computer. Ältere bleiben auf dem Server.">
        <NumberSelect label="Nachrichten je Ordner" value={settings.messagesPerFolder} options={[[100, "100"], [500, "500"], [2000, "2.000"], [10000, "10.000"], [50000, "50.000"]]} onChange={(messagesPerFolder) => change({ messagesPerFolder })} />
      </SettingRow>
      <SettingRow name="Benachrichtigungen" hint="Windows meldet neue Nachrichten im Posteingang.">
        <Switch label="Benachrichtigungen" checked={settings.notifications} onChange={(notifications) => change({ notifications })} />
      </SettingRow>
      <SettingRow name="Beim Schließen des Fensters" hint="Läuft Depesche weiter, erreichst du die App über das Symbol neben der Uhr. Dort lässt sie sich auch beenden.">
        <Segments label="Beim Schließen des Fensters" value={settings.onClose} options={[["ask", "Fragen"], ["keepRunning", "Weiterlaufen"], ["quit", "Beenden"]]} onChange={(onClose) => change({ onClose })} />
      </SettingRow>
    </>
  );
}
