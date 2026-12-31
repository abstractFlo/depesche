import { ChevronDown } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { Button, COLORS, ColorPicker, ErrorNote, Field, Select, TextInput } from "../../../components/controls";
import type { AccountId } from "../../../core/bindings/AccountId";
import type { AccountProfile } from "../../../core/bindings/AccountProfile";
import type { ProviderHint } from "../../../core/bindings/ProviderHint";
import type { Security } from "../../../core/bindings/Security";
import type { Server } from "../../../core/bindings/Server";
import { useClient } from "../../../core/context";
import { useAccounts, useSignatures } from "../../../core/queries";
import { errorText } from "../../../core/text";

const HINTS: Record<ProviderHint, string> = {
  appPassword: "Dieser Anbieter braucht ein App-Passwort. Du erzeugst es in den Sicherheitseinstellungen deines Kontos und trägst es hier statt des normalen Passworts ein.",
  enableImap: "Schalte bei diesem Anbieter zuerst den Zugriff über IMAP ein. Du findest ihn in den E-Mail-Einstellungen im Browser.",
  oAuthOnly: "Outlook.com verlangt eine Anmeldung über Microsoft. Die kann Depesche noch nicht, das Konto lässt sich deshalb im Moment nicht verbinden.",
};

const SECURITY: [Security, string][] = [["tls", "TLS"], ["startTls", "STARTTLS"], ["none", "Keine"]];

type Ports = Record<Security, number>;
const IMAP_PORTS: Ports = { tls: 993, startTls: 143, none: 143 };
const SMTP_PORTS: Ports = { tls: 465, startTls: 587, none: 25 };

const emptyServer = (port: number): Server => ({ host: "", port, security: "tls", username: "" });
const emptyProfile = (color: string): AccountProfile => ({ label: "", senderName: "", address: "", color, incoming: emptyServer(IMAP_PORTS.tls), outgoing: emptyServer(SMTP_PORTS.tls), signatureId: null });

function ServerFields({ title, ports, server, onChange }: { title: string; ports: Ports; server: Server; onChange: (server: Server) => void }) {
  const changeSecurity = (security: Security) => onChange({ ...server, security, port: ports[security] });
  return (
    <fieldset className="grid grid-cols-[1fr_5.5rem_8.5rem] gap-x-2 gap-y-3">
      <legend className="mb-2 font-semibold">{title}</legend>
      <Field label="Server">
        <TextInput required value={server.host} onChange={(event) => onChange({ ...server, host: event.target.value })} />
      </Field>
      <Field label="Port">
        <TextInput required inputMode="numeric" pattern="\d{1,5}" value={server.port || ""} onChange={(event) => onChange({ ...server, port: Math.min(Number(event.target.value.replace(/\D/g, "")), 65535) })} />
      </Field>
      <Field label="Verschlüsselung">
        <Select value={server.security} onChange={(event) => changeSecurity(event.target.value as Security)}>
          {SECURITY.map(([value, text]) => (
            <option key={value} value={value}>
              {text}
            </option>
          ))}
        </Select>
      </Field>
      <div className="col-span-3">
        <Field label="Benutzername">
          <TextInput required value={server.username} onChange={(event) => onChange({ ...server, username: event.target.value })} />
        </Field>
      </div>
    </fieldset>
  );
}

/** Adds an account, or changes one. */
export function AccountForm({ id, onDone }: { id: AccountId | null; onDone: () => void }) {
  const { data: accounts } = useAccounts();
  if (!accounts) return null;
  const account = accounts.find((candidate) => candidate.id === id);
  const color = COLORS[accounts.length % COLORS.length] ?? COLORS[0];
  return <ProfileForm id={account?.id ?? null} initial={account ?? emptyProfile(color)} onDone={onDone} />;
}

function ProfileForm({ id, initial, onDone }: { id: AccountId | null; initial: AccountProfile; onDone: () => void }) {
  const client = useClient();
  const { data: signatures = [] } = useSignatures();
  const [profile, setProfile] = useState(initial);
  const [password, setPassword] = useState("");
  const [hint, setHint] = useState<ProviderHint | null>(null);
  const [showsServers, setShowsServers] = useState(id !== null);
  const [ownServers, setOwnServers] = useState(id !== null);
  const [isBusy, setIsBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const change = (part: Partial<AccountProfile>) => setProfile((current) => ({ ...current, ...part }));
  const changeServer = (part: Partial<AccountProfile>) => {
    setOwnServers(true);
    change(part);
  };

  // the address says which servers it takes, until the user enters other ones
  useEffect(() => {
    let isCurrent = true;
    void client.suggestServers(profile.address).then((suggestion) => {
      if (!isCurrent) return;
      setHint(suggestion?.hint ?? null);
      if (suggestion && !ownServers) setProfile((current) => ({ ...current, incoming: suggestion.incoming, outgoing: suggestion.outgoing }));
    });
    return () => {
      isCurrent = false;
    };
  }, [client, profile.address, ownServers]);

  // the stored password goes only to the servers it was entered for
  const needsPassword = id === null || profile.incoming.host !== initial.incoming.host || profile.outgoing.host !== initial.outgoing.host;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setIsBusy(true);
    setError(null);
    const complete = { ...profile, label: profile.label.trim() || profile.address };
    try {
      if (id === null) await client.addAccount(complete, password);
      else await client.updateAccount({ ...complete, id }, password === "" ? null : password);
      onDone();
    } catch (problem) {
      setError(errorText(problem));
      setShowsServers(true);
      setIsBusy(false);
    }
  };

  return (
    <form onSubmit={submit} className="flex max-w-xl flex-col">
      <div className="space-y-4">
        <Field label="E-Mail-Adresse">
          <TextInput type="email" required autoFocus value={profile.address} onChange={(event) => change({ address: event.target.value })} placeholder="anna@example.org" />
        </Field>
        {hint && <p className="rounded-xl bg-field px-3 py-2">{HINTS[hint]}</p>}
        <Field label="Passwort" hint={id === null ? undefined : needsPassword ? "Für einen anderen Server bitte noch einmal eingeben." : "Leer lassen, um das gespeicherte Passwort zu behalten."}>
          <TextInput type="password" required={needsPassword} value={password} onChange={(event) => setPassword(event.target.value)} autoComplete="off" />
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Dein Name" hint="Sehen die Empfänger">
            <TextInput value={profile.senderName} onChange={(event) => change({ senderName: event.target.value })} placeholder="Anna Berger" />
          </Field>
          <Field label="Name des Kontos" hint="Siehst nur du">
            <TextInput value={profile.label} onChange={(event) => change({ label: event.target.value })} placeholder="Privat" />
          </Field>
        </div>
        <div className="flex items-center justify-between gap-4">
          <span className="text-ink-2">Farbe</span>
          <ColorPicker value={profile.color} onChange={(color) => change({ color })} />
        </div>
        {signatures.length > 0 && (
          <Field label="Signatur">
            <Select value={profile.signatureId ?? ""} onChange={(event) => change({ signatureId: event.target.value === "" ? null : Number(event.target.value) })}>
              <option value="">Keine</option>
              {signatures.map((signature) => (
                <option key={signature.id} value={signature.id}>
                  {signature.name}
                </option>
              ))}
            </Select>
          </Field>
        )}
        <button type="button" aria-expanded={showsServers} onClick={() => setShowsServers(!showsServers)} className="-mx-2 flex h-9 items-center gap-2 rounded-lg px-2 font-semibold hover:bg-hover">
          <ChevronDown size={16} aria-hidden className={`transition-transform duration-150 ${showsServers ? "" : "-rotate-90"}`} />
          Servereinstellungen
        </button>
        {showsServers && (
          <div className="space-y-5">
            <ServerFields title="Empfang (IMAP)" ports={IMAP_PORTS} server={profile.incoming} onChange={(incoming) => changeServer({ incoming })} />
            <ServerFields title="Versand (SMTP)" ports={SMTP_PORTS} server={profile.outgoing} onChange={(outgoing) => changeServer({ outgoing })} />
          </div>
        )}
      </div>
      <footer className="mt-6 space-y-3">
        {error && <ErrorNote>{error}</ErrorNote>}
        <div className="flex justify-end gap-2">
          <Button onClick={onDone}>Abbrechen</Button>
          <Button type="submit" look="primary" disabled={isBusy}>
            {isBusy ? "Verbindung wird geprüft …" : id === null ? "Verbinden" : "Speichern"}
          </Button>
        </div>
      </footer>
    </form>
  );
}
