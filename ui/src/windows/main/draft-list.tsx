import { Paperclip, PenLine, Trash2 } from "lucide-react";
import { useContextMenu } from "../../components/context-menu";
import { useNotices } from "../../components/notices";
import { Stage } from "../../components/window";
import type { DraftId } from "../../core/bindings/DraftId";
import { useClient } from "../../core/context";
import { useDrafts } from "../../core/queries";
import { shortDate } from "../../core/text";
import { ListHeader, type Tabs } from "./list-header";

/** Messages not sent yet. They are kept on this computer, and each opens in a window of its own. */
export function DraftList({ tabs }: { tabs: Tabs | null }) {
  const client = useClient();
  const { data: drafts } = useDrafts();
  const openMenu = useContextMenu();
  const { attempt, ask } = useNotices();
  const discard = async (id: DraftId) => {
    if (await ask({ title: "Entwurf verwerfen?", text: "Der geschriebene Text und die Anhänge gehen verloren.", confirm: "Verwerfen" })) await attempt(() => client.discardDraft(id));
  };
  return (
    <>
      <section aria-label="Entwürfe" className="ml-2 flex w-98 shrink-0 flex-col max-[1340px]:w-88 max-[1000px]:w-82">
        <ListHeader title="Entwürfe" scope="Auf diesem Computer" composeFrom={null} tabs={tabs} />
        <ul className="min-h-0 flex-1 overflow-y-auto pt-2 pr-3.5 pb-6">
          {drafts?.map(({ id, content, attachments, updatedAt }) => (
            <li key={id}>
              <button type="button" onClick={() => void client.openDraft(id)} onContextMenu={(event) => openMenu(event, [{ label: "Öffnen", icon: PenLine, run: () => void client.openDraft(id) }, "line", { label: "Verwerfen", icon: Trash2, danger: true, run: () => void discard(id) }])} className="data-menu-open:bg-hover flex w-full items-center gap-4 rounded-panel px-4 py-3 text-left transition-colors duration-150 hover:bg-hover">
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-semibold">{content.subject || "(kein Betreff)"}</span>
                  <span className="block truncate text-sm text-ink-2">{content.to.length > 0 ? `An: ${content.to.join(", ")}` : "Noch kein Empfänger"}</span>
                </span>
                {attachments.length > 0 && <Paperclip size={15} className="shrink-0 text-ink-2" data-tip="Mit Anhang" aria-label="mit Anhang" />}
                <time className="shrink-0 text-xs text-ink-2 tabular-nums">{shortDate(updatedAt)}</time>
              </button>
            </li>
          ))}
        </ul>
      </section>
      <Stage>
        <div className="grid flex-1 content-center justify-items-center gap-1 p-8 text-center text-ink-2">
          <PenLine size={26} strokeWidth={1.5} aria-hidden className="mb-2" />
          <p className="font-semibold text-ink">{drafts?.length === 0 ? "Keine Entwürfe" : "Ein Entwurf öffnet sich in einem eigenen Fenster"}</p>
          <p className="max-w-xs text-sm">Schließt du eine angefangene Nachricht, liegt sie links in der Liste, bis du sie sendest oder verwirfst.</p>
        </div>
      </Stage>
    </>
  );
}
