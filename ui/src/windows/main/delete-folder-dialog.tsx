import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button, ErrorNote, Select } from "../../components/controls";
import { useNotices } from "../../components/notices";
import type { Folder } from "../../core/bindings/Folder";
import type { FolderId } from "../../core/bindings/FolderId";
import type { FolderRemoval } from "../../core/bindings/FolderRemoval";
import type { FolderRole } from "../../core/bindings/FolderRole";
import { useClient } from "../../core/context";
import { errorText, folderName } from "../../core/text";

function Choice({ checked, onChoose, title, children }: { checked: boolean; onChoose: () => void; title: string; children: ReactNode }) {
  return (
    <div className={`rounded-2xl px-4 py-3 transition-colors duration-150 ${checked ? "bg-field" : "hover:bg-hover"}`}>
      <label className="flex items-center gap-3">
        <input type="radio" name="mail" checked={checked} onChange={onChoose} className="size-4 shrink-0 accent-accent" />
        <span className="font-semibold">{title}</span>
      </label>
      <div className="mt-1 pl-7 text-ink-2">{children}</div>
    </div>
  );
}

/** Mail put there would be taken for something else. */
const NO_TARGETS: FolderRole[] = ["trash", "junk", "drafts"];
const listed = new Intl.ListFormat("de", { type: "conjunction" });

/** Asks what becomes of the mail in a folder, and deletes the folder. */
export function DeleteFolderDialog({ folder, folders, onClose }: { folder: Folder; folders: Folder[]; onClose: () => void }) {
  const client = useClient();
  const { tell } = useNotices();
  const dialog = useRef<HTMLDialogElement>(null);
  const [removal, setRemoval] = useState<FolderRemoval | null>(null);
  const [keeps, setKeeps] = useState(true);
  const [chosen, setChosen] = useState<FolderId | null>(null);
  const [isDeleting, setIsDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);
  useEffect(() => {
    client.folderRemoval(folder.id).then(setRemoval, (problem: unknown) => setError(errorText(problem)));
  }, [client, folder.id]);

  const doomed = new Set(removal?.folders.map(({ id }) => id));
  const others = folders.filter(({ id, accountId }) => accountId === folder.accountId && !doomed.has(id));
  const trash = others.find(({ role }) => role === "trash");
  const targets = others.filter(({ role }) => !NO_TARGETS.includes(role));
  const target = targets.find(({ id }) => id === chosen) ?? targets.find(({ role }) => role === "inbox");
  const subfolders = removal?.folders.slice(1).map(({ name }) => `„${name}“`) ?? [];
  const hasMail = removal !== null && removal.messages > 0;
  // mail that turns up in a folder thought empty goes where it can be found again
  const destination = hasMail && (keeps || !trash) ? target : trash;

  const remove = async () => {
    setIsDeleting(true);
    setError(null);
    try {
      await client.deleteFolder(folder.id, destination?.id ?? null);
      tell({ text: hasMail && destination ? `„${folder.name}“ gelöscht, Nachrichten in „${folderName(destination)}“` : `„${folder.name}“ gelöscht` });
      dialog.current?.close();
    } catch (problem) {
      setError(errorText(problem));
      setIsDeleting(false);
    }
  };

  return (
    <dialog ref={dialog} aria-labelledby="delete-folder" onClose={onClose} onCancel={(event) => isDeleting && event.preventDefault()} className="m-auto w-116 rounded-panel bg-panel p-6 text-ink shadow-panel backdrop:bg-black/40">
      <h2 id="delete-folder" className="font-display text-xl font-semibold wrap-anywhere">
        Ordner „{folder.name}“ löschen?
      </h2>
      {removal && (
        <>
          <p className="mt-1.5 text-ink-2">
            {subfolders.length > 0 && `${subfolders.length === 1 ? "Der Unterordner" : "Die Unterordner"} ${listed.format(subfolders)} ${subfolders.length === 1 ? "wird" : "werden"} mitgelöscht. `}
            {hasMail ? "Was soll mit den Nachrichten darin passieren?" : "Es liegen keine Nachrichten darin."}
          </p>
          {hasMail && (
            <fieldset disabled={isDeleting} className="-mx-2 mt-4 grid gap-1">
              <Choice checked={keeps || !trash} onChoose={() => setKeeps(true)} title="Verschieben">
                <Select
                  aria-label="Zielordner"
                  className="mt-1"
                  value={target?.id}
                  onChange={(event) => {
                    setChosen(Number(event.target.value));
                    setKeeps(true);
                  }}
                >
                  {targets.map((other) => (
                    <option key={other.id} value={other.id}>
                      {"\u2003".repeat(other.depth) + folderName(other)}
                    </option>
                  ))}
                </Select>
              </Choice>
              {trash && (
                <Choice checked={!keeps} onChoose={() => setKeeps(false)} title="Löschen">
                  Sie kommen in den Papierkorb.
                </Choice>
              )}
            </fieldset>
          )}
          {hasMail && <p className="mt-3 text-sm text-ink-2">Das gilt auch für ältere Nachrichten, die nur auf dem Server liegen.</p>}
        </>
      )}
      {error && (
        <div className="mt-4">
          <ErrorNote>{error}</ErrorNote>
        </div>
      )}
      <div className="mt-5 flex justify-end gap-2">
        <Button disabled={isDeleting} onClick={() => dialog.current?.close()}>
          Abbrechen
        </Button>
        <Button look="danger" disabled={!removal || isDeleting} onClick={() => void remove()}>
          {isDeleting ? "Wird gelöscht …" : "Ordner löschen"}
        </Button>
      </div>
    </dialog>
  );
}
