import { useNotices } from "../../../components/notices";
import type { AccountId } from "../../../core/bindings/AccountId";
import { useClient } from "../../../core/context";
import { useFolderChoices } from "../../../core/queries";
import { folderName } from "../../../core/text";

const INDENT_PX = 24;

/** Which folders of an account the app shows. A change applies at once, unlike those in the form above. */
export function AccountFolders({ id }: { id: AccountId }) {
  const client = useClient();
  const { attempt } = useNotices();
  const { data: choices = [] } = useFolderChoices(id);
  if (choices.length === 0) return null;
  return (
    <section aria-labelledby="account-folders" className="mt-4 rounded-panel bg-panel p-6">
      <h3 id="account-folders" className="font-semibold">
        Ordner
      </h3>
      <p className="mt-1 max-w-[62ch] text-sm text-ink-2">
        Abgewählte Ordner verschwinden aus der Seitenleiste und werden nicht mehr abgeglichen. Ihre Nachrichten bleiben auf dem Server. Auch andere Mailprogramme können den Ordner dann ausblenden.
      </p>
      <ul className="mt-3 max-w-xl">
        {choices.map(({ folder, canBeHidden }) => (
          <li key={folder.id} style={{ paddingLeft: folder.depth * INDENT_PX }}>
            <label className={`-mx-2 flex min-h-9 items-center gap-3 rounded-lg px-2 ${canBeHidden ? "hover:bg-hover" : ""}`}>
              <input type="checkbox" className="size-4 shrink-0 accent-accent" checked={!folder.hidden} disabled={!canBeHidden} onChange={(event) => void attempt(() => client.showFolder(folder.id, event.target.checked))} />
              <span className="min-w-0 flex-1 truncate">{folderName(folder)}</span>
              {!canBeHidden && <span className="shrink-0 text-sm text-ink-2">Immer sichtbar</span>}
            </label>
          </li>
        ))}
      </ul>
    </section>
  );
}
