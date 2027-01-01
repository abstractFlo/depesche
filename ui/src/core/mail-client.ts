// Everything the page can ask of the app. The page knows this interface, not what is behind it.
import type { Account } from "./bindings/Account";
import type { AccountId } from "./bindings/AccountId";
import type { AccountProfile } from "./bindings/AccountProfile";
import type { AccountStatus } from "./bindings/AccountStatus";
import type { ComposeRequest } from "./bindings/ComposeRequest";
import type { ConversationQuery } from "./bindings/ConversationQuery";
import type { ConversationSummary } from "./bindings/ConversationSummary";
import type { Draft } from "./bindings/Draft";
import type { DraftAttachmentId } from "./bindings/DraftAttachmentId";
import type { DraftContent } from "./bindings/DraftContent";
import type { DraftId } from "./bindings/DraftId";
import type { FolderChoice } from "./bindings/FolderChoice";
import type { FolderId } from "./bindings/FolderId";
import type { FolderRemoval } from "./bindings/FolderRemoval";
import type { FolderRole } from "./bindings/FolderRole";
import type { Label } from "./bindings/Label";
import type { LabelId } from "./bindings/LabelId";
import type { Message } from "./bindings/Message";
import type { MessageBody } from "./bindings/MessageBody";
import type { MessageId } from "./bindings/MessageId";
import type { Navigation } from "./bindings/Navigation";
import type { Release } from "./bindings/Release";
import type { ServerSuggestion } from "./bindings/ServerSuggestion";
import type { Settings } from "./bindings/Settings";
import type { Signature } from "./bindings/Signature";
import type { SignatureId } from "./bindings/SignatureId";

export type Topic = "accounts-changed" | "mail-changed" | "drafts-changed" | "preferences-changed";

/** Which of the app's windows a page is, with what it is about. */
export type WindowRole = { kind: "main" } | { kind: "composer"; id: DraftId };

export interface MailClient {
  accounts(): Promise<Account[]>;
  addAccount(profile: AccountProfile, password: string): Promise<AccountId>;
  /** A `null` password stays as it is. */
  updateAccount(account: Account, password: string | null): Promise<void>;
  removeAccount(id: AccountId): Promise<void>;
  suggestServers(address: string): Promise<ServerSuggestion | null>;
  syncStates(): Promise<AccountStatus[]>;
  refresh(): Promise<void>;

  navigation(): Promise<Navigation>;
  conversations(query: ConversationQuery): Promise<ConversationSummary[]>;
  conversation(id: MessageId): Promise<Message[]>;
  messageBody(id: MessageId): Promise<MessageBody>;
  setSeen(ids: MessageId[], on: boolean): Promise<void>;
  setFlagged(ids: MessageId[], on: boolean): Promise<void>;
  setLabel(ids: MessageId[], label: LabelId, on: boolean): Promise<void>;
  moveToFolder(ids: MessageId[], folder: FolderId): Promise<void>;
  moveToRole(ids: MessageId[], role: FolderRole): Promise<void>;
  /** Moves to the trash, or removes for good what is there already. */
  deleteMessages(ids: MessageId[]): Promise<void>;
  /** All folders of an account, those the user has hidden too. */
  folderChoices(account: AccountId): Promise<FolderChoice[]>;
  /** Showing brings the folders around it along, hiding takes its subfolders along. */
  showFolder(id: FolderId, shown: boolean): Promise<void>;
  /** Removes everything in the trash or the junk folder for good. */
  clearFolder(id: FolderId): Promise<void>;
  /** What would go with the folder. */
  folderRemoval(id: FolderId): Promise<FolderRemoval>;
  /** Deletes a folder with its subfolders and moves their mail. Without a destination they must be empty. */
  deleteFolder(id: FolderId, destination: FolderId | null): Promise<void>;
  /** False when the user closed the file dialog. */
  saveAttachment(message: MessageId, index: number): Promise<boolean>;

  drafts(): Promise<Draft[]>;
  draft(id: DraftId): Promise<Draft>;
  compose(request: ComposeRequest): Promise<void>;
  openDraft(id: DraftId): Promise<void>;
  saveDraft(id: DraftId, content: DraftContent): Promise<void>;
  discardDraft(id: DraftId): Promise<void>;
  attachFiles(id: DraftId): Promise<Draft>;
  detachFile(id: DraftId, attachment: DraftAttachmentId): Promise<Draft>;
  sendDraft(id: DraftId): Promise<void>;

  settings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<void>;
  labels(): Promise<Label[]>;
  createLabel(name: string, color: string): Promise<LabelId>;
  updateLabel(label: Label): Promise<void>;
  deleteLabel(id: LabelId): Promise<void>;
  signatures(): Promise<Signature[]>;
  createSignature(name: string): Promise<SignatureId>;
  updateSignature(signature: Signature): Promise<void>;
  deleteSignature(id: SignatureId): Promise<void>;

  openLink(url: string): Promise<void>;

  /** The version that is running. */
  version(): Promise<string>;
  /** A newer version, or `null` when this is the newest. */
  findUpdate(): Promise<Release | null>;
  /** Installs what `findUpdate` found. The app ends with that, so this only returns by failing. */
  installUpdate(): Promise<void>;

  /** All of them return a function that ends the subscription. */
  onChange(topic: Topic, listener: () => void): () => void;
  onSyncState(listener: (status: AccountStatus) => void): () => void;
  /** How much of an update has arrived, in percent. */
  onUpdateProgress(listener: (percent: number) => void): () => void;
}

/** The frame around the page, which the page draws itself. */
export interface WindowFrame {
  readonly role: WindowRole;
  show(): Promise<void>;
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  /** Asks to close, which `onClose` listeners see. */
  close(): Promise<void>;
  /** The user closes the main window and has not said yet what that should do. */
  onCloseAsked(listener: () => void): () => void;
  /** Runs before the window goes, and holds it until done. */
  onClose(listener: () => Promise<void>): () => void;
}
