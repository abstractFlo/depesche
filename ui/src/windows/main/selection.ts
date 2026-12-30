import type { Account } from "../../core/bindings/Account";
import type { AccountId } from "../../core/bindings/AccountId";
import type { ConversationSummary } from "../../core/bindings/ConversationSummary";
import type { Folder } from "../../core/bindings/Folder";
import type { Label } from "../../core/bindings/Label";
import type { MailView } from "../../core/bindings/MailView";
import { folderName } from "../../core/text";

/** What the list shows: messages on the servers, or the drafts kept here. */
export type View = MailView | { kind: "drafts" };

export const isSameView = (a: View, b: View) => a.kind === b.kind && ("id" in a ? a.id : null) === ("id" in b ? b.id : null);

export function viewTitle(view: View, folders: Folder[], labels: Label[]): string {
  switch (view.kind) {
    case "inbox":
      return "Posteingang";
    case "flagged":
      return "Markiert";
    case "drafts":
      return "Entwürfe";
    case "folder": {
      const folder = folders.find(({ id }) => id === view.id);
      return folder ? folderName(folder) : "Ordner";
    }
    case "label":
      return labels.find(({ id }) => id === view.id)?.name ?? "Label";
  }
}

/** Which mailbox the view belongs to. */
export function viewScope(view: View, folders: Folder[], accounts: Account[]): string {
  if (view.kind !== "folder") return "Alle Postfächer";
  const accountId = accountOf(view, folders);
  return accounts.find(({ id }) => id === accountId)?.label ?? "";
}

export const accountOf = (view: View, folders: Folder[]): AccountId | null => (view.kind === "folder" ? (folders.find(({ id }) => id === view.id)?.accountId ?? null) : null);

/** Names a row for as long as it is in the list, also when a new message makes it move. */
export const rowKey = (row: ConversationSummary, grouped: boolean) => (grouped ? row.threadId : row.latest.id);

/** What messages carry while they are dragged onto a folder. */
export const DRAG_TYPE = "application/x-depesche-messages";

/** As a limit: no limit. */
export const EVERYTHING = 1_000_000;
