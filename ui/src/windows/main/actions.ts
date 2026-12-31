import type { ConversationSummary } from "../../core/bindings/ConversationSummary";
import type { Folder } from "../../core/bindings/Folder";
import type { FolderId } from "../../core/bindings/FolderId";
import type { FolderRole } from "../../core/bindings/FolderRole";
import type { LabelId } from "../../core/bindings/LabelId";
import type { MessageId } from "../../core/bindings/MessageId";
import { useRef } from "react";
import { useNotices } from "../../components/notices";
import { useClient } from "../../core/context";
import { useAccounts } from "../../core/queries";
import { folderName } from "../../core/text";

export interface MailActions {
  archive: () => void;
  remove: () => void;
  markJunk: () => void;
  moveTo: (folder: FolderId) => void;
  /** Moves messages that need not be the selected ones. */
  move: (ids: MessageId[], folder: FolderId) => void;
  toggleSeen: () => void;
  toggleFlagged: () => void;
  toggleLabel: (label: LabelId, on: boolean) => void;
  /** Whether the user just marked this conversation as unread, so that looking at it does not undo that. */
  keepsUnread: (anchor: MessageId) => boolean;
}

/** Says what can be done with the given conversations. `onLeave` is called when they leave the list. */
export function useMailActions(folders: Folder[], onLeave: (ids: MessageId[]) => void): (rows: ConversationSummary[]) => MailActions {
  const client = useClient();
  const { attempt, ask, tell } = useNotices();
  const keptUnread = useRef<MessageId>(undefined);
  const folderOf = (row: ConversationSummary) => folders.find(({ id }) => id === row.latest.folderId);

  const undoMove = (moved: ConversationSummary[]) => async () => {
    const origins = new Map<FolderId, MessageId[]>();
    for (const { latest, messageIds } of moved) origins.set(latest.folderId, [...(origins.get(latest.folderId) ?? []), ...messageIds]);
    for (const [folder, messages] of origins) await attempt(() => client.moveToFolder(messages, folder));
  };

  return (rows) => {
    const ids = rows.flatMap((row) => row.messageIds);
    const leave = async (work: () => Promise<void>, text: string) => {
      if (ids.length === 0) return;
      const moved = rows;
      onLeave(ids);
      if (await attempt(work)) tell({ text, action: { label: "Rückgängig", run: () => void undoMove(moved)() } });
    };
    const toRole = (role: FolderRole, text: string) => void leave(() => client.moveToRole(ids, role), text);

    const remove = async () => {
      const isFinal = rows.some((row) => folderOf(row)?.role === "trash");
      if (!isFinal) return leave(() => client.deleteMessages(ids), "In den Papierkorb verschoben");
      const what = rows.length === 1 ? "Diese Unterhaltung liegt schon im Papierkorb und lässt" : `${rows.length} Unterhaltungen liegen schon im Papierkorb und lassen`;
      if (await ask({ title: "Endgültig löschen?", text: `${what} sich danach nicht wiederherstellen.`, confirm: "Endgültig löschen" })) {
        onLeave(ids);
        await attempt(() => client.deleteMessages(ids));
      }
    };

    return {
      archive: () => toRole("archive", "Archiviert"),
      remove: () => void remove(),
      markJunk: () => toRole("junk", "Als Spam abgelegt"),
      moveTo: (folder) => {
        const target = folders.find(({ id }) => id === folder);
        void leave(() => client.moveToFolder(ids, folder), `Verschoben nach ${target ? folderName(target) : "Ordner"}`);
      },
      move: (messages, folder) => {
        onLeave(messages);
        void attempt(() => client.moveToFolder(messages, folder));
      },
      toggleSeen: () => {
        const isUnread = rows.some((row) => row.unread);
        keptUnread.current = isUnread ? undefined : rows[0]?.latest.id;
        // one unread message is enough to find the conversation again
        const messages = isUnread ? ids : rows.map((row) => row.latest.id);
        void attempt(() => client.setSeen(messages, isUnread));
      },
      toggleFlagged: () => {
        const isFlagged = rows.every((row) => row.flagged);
        void attempt(() => client.setFlagged(isFlagged ? ids : rows.map((row) => row.latest.id), !isFlagged));
      },
      toggleLabel: (label, on) => void attempt(() => client.setLabel(ids, label, on)),
      keepsUnread: (anchor) => keptUnread.current === anchor,
    };
  };
}

/** The folders whose mail can be removed all at once. */
export const canBeCleared = (folder: Folder) => folder.role === "trash" || folder.role === "junk";

/** Empties the trash or the junk folder once the user has agreed. `onClear` is called when it begins. */
export function useClearFolder(onClear: (folder: Folder) => void): (folder: Folder) => Promise<void> {
  const client = useClient();
  const { data: accounts = [] } = useAccounts();
  const { attempt, ask, tell } = useNotices();
  return async (folder) => {
    const name = folderName(folder);
    const account = accounts.find(({ id }) => id === folder.accountId)?.label;
    const text = `Alle Nachrichten in „${name}“ von „${account}“ werden endgültig gelöscht, auch auf dem Server. Sie lassen sich danach nicht wiederherstellen.`;
    if (!(await ask({ title: `${name} leeren?`, text, confirm: `${name} leeren` }))) return;
    onClear(folder);
    tell({ text: `${name} wird geleert …` });
    if (await attempt(() => client.clearFolder(folder.id))) tell({ text: `${name} geleert` });
  };
}
