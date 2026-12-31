// What a right click offers on conversations, folders and accounts.
import { Archive, CheckCheck, FolderInput, Forward, Inbox, ListChecks, Mail, MailOpen, OctagonAlert, PenLine, RefreshCw, Reply, ReplyAll, Settings as SettingsIcon, Star, Tag, Trash2 } from "lucide-react";
import type { MenuEntry } from "../../components/context-menu";
import { useNotices } from "../../components/notices";
import { copyEntry } from "../../components/text-menu";
import type { Account } from "../../core/bindings/Account";
import type { ConversationSummary } from "../../core/bindings/ConversationSummary";
import type { Folder } from "../../core/bindings/Folder";
import type { FolderRole } from "../../core/bindings/FolderRole";
import type { Label } from "../../core/bindings/Label";
import type { MailView } from "../../core/bindings/MailView";
import type { Message } from "../../core/bindings/Message";
import { useClient } from "../../core/context";
import type { MailClient } from "../../core/mail-client";
import { folderName } from "../../core/text";
import { type MailActions, canBeCleared } from "./actions";
import { MAIL, useOpenPage } from "./pages";
import { EVERYTHING, type View, accountOf } from "./selection";

export function answerEntries(client: MailClient, attempt: (work: () => Promise<unknown>) => Promise<boolean>, { id, envelope }: Message, keys?: { reply: string; replyAll: string; forward: string }): MenuEntry[] {
  const reply = (everyone: boolean) => () => void attempt(() => client.compose({ kind: "reply", messageId: id, everyone }));
  return [
    { label: "Antworten", icon: Reply, keys: keys?.reply, run: reply(false) },
    ...(envelope.to.length + envelope.cc.length > 1 ? [{ label: "Allen antworten", icon: ReplyAll, keys: keys?.replyAll, run: reply(true) }] : []),
    { label: "Weiterleiten", icon: Forward, keys: keys?.forward, run: () => void attempt(() => client.compose({ kind: "forward", messageId: id })) },
  ];
}

/** For one conversation or several. */
export function useConversationMenu(folders: Folder[], labels: Label[], selectAll: () => void) {
  const client = useClient();
  const { attempt } = useNotices();
  return (rows: ConversationSummary[], actions: MailActions): MenuEntry[] => {
    const [first] = rows;
    if (!first) return [];
    const { accountId } = first.latest;
    // folders belong to one account
    const targets = rows.every(({ latest }) => latest.accountId === accountId) ? folders.filter((folder) => folder.accountId === accountId) : [];
    const places = new Set(rows.map(({ latest }) => folders.find(({ id }) => id === latest.folderId)?.role));
    const isIn = (...roles: FolderRole[]) => [...places].every((role) => role !== undefined && roles.includes(role));
    const inbox = targets.find(({ role }) => role === "inbox");
    const unread = rows.some((row) => row.unread);
    const flagged = rows.every((row) => row.flagged);
    const labelEntries = labels.map(({ id, name, color }) => {
      const checked = rows.every((row) => row.labelIds.includes(id));
      return { label: name, color, checked, run: () => actions.toggleLabel(id, !checked) };
    });
    return [
      ...(rows.length === 1 ? answerEntries(client, attempt, first.latest, { reply: "R", replyAll: "A", forward: "F" }) : []),
      "line",
      { label: unread ? "Als gelesen markieren" : "Als ungelesen markieren", icon: unread ? MailOpen : Mail, keys: "U", run: actions.toggleSeen },
      { label: flagged ? "Stern entfernen" : "Mit Stern markieren", icon: Star, keys: "S", run: actions.toggleFlagged },
      { label: "Labels", icon: Tag, disabled: labels.length === 0, entries: labelEntries },
      "line",
      ...(inbox && isIn("junk", "trash", "archive") ? [{ label: isIn("junk") ? "Kein Spam" : "In den Posteingang", icon: Inbox, run: () => actions.moveTo(inbox.id) }] : []),
      ...(isIn("archive") ? [] : [{ label: "Archivieren", icon: Archive, keys: "E", run: actions.archive }]),
      { label: "Verschieben nach", icon: FolderInput, disabled: targets.length === 0, entries: targets.map((folder) => ({ label: folderName(folder), depth: folder.depth, disabled: folder.id === first.latest.folderId, run: () => actions.moveTo(folder.id) })) },
      ...(isIn("junk") ? [] : [{ label: "Als Spam ablegen", icon: OctagonAlert, run: actions.markJunk }]),
      "line",
      { label: "Alle auswählen", icon: ListChecks, keys: "Strg+A", run: selectAll },
      "line",
      { label: isIn("trash") ? "Endgültig löschen" : "Löschen", icon: Trash2, keys: "Entf", danger: true, run: actions.remove },
    ];
  };
}

/** For what the sidebar shows. */
export function useNavigationMenus(folders: Folder[], onDeleteFolder?: (folder: Folder) => void, onClearFolder?: (folder: Folder) => void) {
  const client = useClient();
  const openPage = useOpenPage();
  const { attempt } = useNotices();
  const compose = (accountId: number | null): MenuEntry => ({ label: "Neue Nachricht", icon: PenLine, keys: accountId === null ? "Strg+N" : undefined, run: () => void attempt(() => client.compose({ kind: "new", accountId, to: [] })) });
  const refresh: MenuEntry = { label: "Jetzt abrufen", icon: RefreshCw, keys: "F5", run: () => void attempt(() => client.refresh()) };
  const markAllRead = async (view: MailView) => {
    const rows = await client.conversations({ view, search: "", unreadOnly: true, limit: EVERYTHING });
    if (rows.length > 0) await client.setSeen(rows.flatMap(({ messageIds }) => messageIds), true);
  };
  const removal = (view: View): MenuEntry[] => {
    const folder = view.kind === "folder" ? folders.find(({ id }) => id === view.id) : undefined;
    if (folder && canBeCleared(folder) && onClearFolder) return ["line", { label: `${folderName(folder)} leeren`, icon: Trash2, danger: true, disabled: folder.total === 0, run: () => onClearFolder(folder) }];
    // the mailbox needs the others itself
    if (folder?.role !== "other" || !onDeleteFolder) return [];
    return ["line", { label: "Ordner löschen", icon: Trash2, danger: true, run: () => onDeleteFolder(folder) }];
  };
  return {
    view: (view: View, unread: number): MenuEntry[] => [
      ...(view.kind === "drafts" ? [] : [{ label: "Alle als gelesen markieren", icon: CheckCheck, disabled: unread === 0, run: () => void attempt(() => markAllRead(view)) }, "line" as const]),
      compose(accountOf(view, folders)),
      refresh,
      ...(view.kind === "label" ? ["line" as const, { label: "Labels verwalten", icon: Tag, run: () => openPage({ kind: "settings", section: "labels" }) }] : []),
      ...removal(view),
    ],
    account: (account: Account): MenuEntry[] => [
      compose(account.id),
      refresh,
      copyEntry("Adresse kopieren", account.address),
      "line",
      { label: "Konto bearbeiten", icon: SettingsIcon, run: () => openPage({ kind: "account", id: account.id, back: MAIL }) },
    ],
  };
}
