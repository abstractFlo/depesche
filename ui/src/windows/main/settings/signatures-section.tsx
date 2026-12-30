import { Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button, Field, IconButton, Select, TextInput } from "../../../components/controls";
import { useNotices } from "../../../components/notices";
import { RichTextEditor } from "../../../components/rich-text-editor";
import type { Signature } from "../../../core/bindings/Signature";
import type { SignatureId } from "../../../core/bindings/SignatureId";
import { useClient } from "../../../core/context";
import { useAccounts, useSignatures } from "../../../core/queries";

const SAVE_AFTER_MS = 500;

function SignatureEditor({ signature }: { signature: Signature }) {
  const client = useClient();
  const { attempt } = useNotices();
  const [name, setName] = useState(signature.name);
  const latest = useRef(signature);
  const timer = useRef<number>(undefined);
  const save = () => {
    window.clearTimeout(timer.current);
    timer.current = undefined;
    void attempt(() => client.updateSignature(latest.current));
  };
  const change = (part: Partial<Signature>) => {
    latest.current = { ...latest.current, ...part };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(save, SAVE_AFTER_MS);
  };
  const latestSave = useRef(save);
  latestSave.current = save;
  useEffect(() => () => void (timer.current !== undefined && latestSave.current()), []);
  return (
    <div className="mt-4 space-y-3">
      <Field label="Name">
        <TextInput
          value={name}
          onChange={(event) => {
            setName(event.target.value);
            if (event.target.value.trim() !== "") change({ name: event.target.value.trim() });
          }}
        />
      </Field>
      <RichTextEditor initialHtml={signature.html} placeholder="Name, Funktion, Telefon" onChange={(html) => change({ html })} className="h-60 rounded-xl border border-line" />
    </div>
  );
}

export function SignaturesSection() {
  const client = useClient();
  const { attempt, ask } = useNotices();
  const { data: signatures = [] } = useSignatures();
  const { data: accounts = [] } = useAccounts();
  const [selected, setSelected] = useState<SignatureId | null>(null);
  const current = signatures.find(({ id }) => id === selected) ?? signatures[0];
  const create = () => attempt(async () => setSelected(await client.createSignature(`Signatur ${signatures.length + 1}`)));
  const remove = async (signature: Signature) => {
    if (await ask({ title: `„${signature.name}“ löschen?`, text: "Konten, die sie benutzen, haben danach keine Signatur.", confirm: "Löschen" })) await attempt(() => client.deleteSignature(signature.id));
  };
  return (
    <>
      <div className="flex gap-2">
        {current && (
          <>
            <Select aria-label="Signatur" className="max-w-64" value={current.id} onChange={(event) => setSelected(Number(event.target.value))}>
              {signatures.map(({ id, name }) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </Select>
            <IconButton icon={Trash2} label="Signatur löschen" className="size-9" onClick={() => void remove(current)} />
          </>
        )}
        <Button icon={Plus} className="h-9" onClick={() => void create()}>
          Neue Signatur
        </Button>
      </div>
      {current ? <SignatureEditor key={current.id} signature={current} /> : <p className="mt-4 text-ink-2">Lege eine Signatur an und weise sie deinen Konten zu.</p>}
      {current && accounts.length > 0 && (
        <div className="mt-6">
          <h3 className="mb-2 font-semibold">Welches Konto benutzt welche?</h3>
          <div className="grid gap-3 sm:grid-cols-2">
            {accounts.map((account) => (
              <Field key={account.id} label={account.label}>
                <Select value={account.signatureId ?? ""} onChange={(event) => void attempt(() => client.updateAccount({ ...account, signatureId: event.target.value === "" ? null : Number(event.target.value) }, null))}>
                  <option value="">Keine</option>
                  {signatures.map(({ id, name }) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))}
                </Select>
              </Field>
            ))}
          </div>
        </div>
      )}
    </>
  );
}
