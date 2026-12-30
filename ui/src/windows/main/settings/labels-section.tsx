import { Plus, Trash2 } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Button, COLORS, ColorPicker, IconButton, TextInput } from "../../../components/controls";
import { useNotices } from "../../../components/notices";
import type { Label } from "../../../core/bindings/Label";
import { useClient } from "../../../core/context";
import { useLabels } from "../../../core/queries";

function LabelRow({ label }: { label: Label }) {
  const client = useClient();
  const { attempt, ask } = useNotices();
  const [name, setName] = useState(label.name);
  const rename = () => {
    if (name.trim() === "") setName(label.name);
    else if (name !== label.name) void attempt(() => client.updateLabel({ ...label, name: name.trim() }));
  };
  const remove = async () => {
    if (await ask({ title: `Label „${label.name}“ löschen?`, text: "Die Nachrichten bleiben, sie verlieren nur dieses Label.", confirm: "Löschen" })) await attempt(() => client.deleteLabel(label.id));
  };
  return (
    <li className="flex items-center gap-4 border-t border-line py-2.5 first:border-t-0">
      <TextInput aria-label="Name" value={name} onChange={(event) => setName(event.target.value)} onBlur={rename} onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()} className="flex-1" />
      <ColorPicker value={label.color} onChange={(color) => void attempt(() => client.updateLabel({ ...label, color }))} />
      <IconButton icon={Trash2} label={`Label ${label.name} löschen`} onClick={() => void remove()} />
    </li>
  );
}

export function LabelsSection() {
  const client = useClient();
  const { attempt } = useNotices();
  const { data: labels = [] } = useLabels();
  const [name, setName] = useState("");
  const create = async (event: FormEvent) => {
    event.preventDefault();
    const color = COLORS[labels.length % COLORS.length] ?? COLORS[0];
    if (name.trim() !== "" && (await attempt(() => client.createLabel(name, color)))) setName("");
  };
  return (
    <>
      <p className="mb-4 max-w-[62ch] text-ink-2">Labels gelten für alle Konten und liegen als Schlüsselwörter auf dem Server, damit andere Mailprogramme sie auch sehen. Manche Anbieter speichern sie nicht, dann bleiben sie auf diesem Computer.</p>
      <ul>
        {labels.map((label) => (
          <LabelRow key={label.id} label={label} />
        ))}
      </ul>
      <form onSubmit={create} className="mt-3 flex gap-2">
        <TextInput value={name} onChange={(event) => setName(event.target.value)} placeholder="Neues Label" aria-label="Neues Label" className="max-w-64" />
        <Button type="submit" icon={Plus} disabled={name.trim() === ""}>
          Anlegen
        </Button>
      </form>
    </>
  );
}
