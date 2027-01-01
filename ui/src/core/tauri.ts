// The app behind the page: Tauri's commands, events and windows.
import { invoke } from "@tauri-apps/api/core";
import { type EventCallback, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AccountStatus } from "./bindings/AccountStatus";
import type { MailClient, WindowFrame, WindowRole } from "./mail-client";

function subscribe<T>(event: string, handler: EventCallback<T>): () => void {
  const listening = listen<T>(event, handler);
  return () => void listening.then((stop) => stop());
}

export const tauriClient: MailClient = {
  accounts: () => invoke("accounts"),
  addAccount: (profile, password) => invoke("add_account", { profile, password }),
  updateAccount: (account, password) => invoke("update_account", { account, password }),
  removeAccount: (id) => invoke("remove_account", { id }),
  suggestServers: (address) => invoke("suggest_servers", { address }),
  syncStates: () => invoke("sync_states"),
  refresh: () => invoke("refresh"),

  navigation: () => invoke("navigation"),
  conversations: (query) => invoke("conversations", { query }),
  conversation: (id) => invoke("conversation", { id }),
  messageBody: (id) => invoke("message_body", { id }),
  setSeen: (ids, on) => invoke("set_seen", { ids, on }),
  setFlagged: (ids, on) => invoke("set_flagged", { ids, on }),
  setLabel: (ids, label, on) => invoke("set_label", { ids, label, on }),
  moveToFolder: (ids, folder) => invoke("move_to_folder", { ids, folder }),
  moveToRole: (ids, role) => invoke("move_to_role", { ids, role }),
  deleteMessages: (ids) => invoke("delete_messages", { ids }),
  folderChoices: (account) => invoke("folder_choices", { account }),
  showFolder: (id, shown) => invoke("show_folder", { id, shown }),
  clearFolder: (id) => invoke("clear_folder", { id }),
  folderRemoval: (id) => invoke("folder_removal", { id }),
  deleteFolder: (id, destination) => invoke("delete_folder", { id, destination }),
  saveAttachment: (message, index) => invoke("save_attachment", { message, index }),

  drafts: () => invoke("drafts"),
  draft: (id) => invoke("draft", { id }),
  compose: (request) => invoke("compose", { request }),
  openDraft: (id) => invoke("open_draft", { id }),
  saveDraft: (id, content) => invoke("save_draft", { id, content }),
  discardDraft: (id) => invoke("discard_draft", { id }),
  attachFiles: (id) => invoke("attach_files", { id }),
  detachFile: (id, attachment) => invoke("detach_file", { id, attachment }),
  sendDraft: (id) => invoke("send_draft", { id }),

  settings: () => invoke("settings"),
  saveSettings: (settings) => invoke("save_settings", { settings }),
  labels: () => invoke("labels"),
  createLabel: (name, color) => invoke("create_label", { name, color }),
  updateLabel: (label) => invoke("update_label", { label }),
  deleteLabel: (id) => invoke("delete_label", { id }),
  signatures: () => invoke("signatures"),
  createSignature: (name) => invoke("create_signature", { name }),
  updateSignature: (signature) => invoke("update_signature", { signature }),
  deleteSignature: (id) => invoke("delete_signature", { id }),

  openLink: (url) => invoke("open_link", { url }),

  version: () => invoke("version"),
  findUpdate: () => invoke("find_update"),
  installUpdate: () => invoke("install_update"),

  onChange: (topic, listener) => subscribe(topic, listener),
  onSyncState: (listener) => subscribe<AccountStatus>("sync-state", ({ payload }) => listener(payload)),
  onUpdateProgress: (listener) => subscribe<number>("update-progress", ({ payload }) => listener(payload)),
};

/** The labels are given in apps/desktop/src/windows.rs. */
function roleOf(label: string): WindowRole {
  const [, draft] = /^composer-(\d+)$/.exec(label) ?? [];
  if (draft) return { kind: "composer", id: Number(draft) };
  return { kind: "main" };
}

const current = getCurrentWindow();

export const tauriFrame: WindowFrame = {
  role: roleOf(current.label),
  show: async () => {
    await current.show();
    await current.setFocus();
  },
  minimize: () => current.minimize(),
  toggleMaximize: () => current.toggleMaximize(),
  close: () => current.close(),
  onCloseAsked: (listener) => subscribe("close-asked", listener),
  onClose: (listener) => {
    // Tauri closes the window once the listener has finished
    const listening = current.onCloseRequested(listener);
    return () => void listening.then((stop) => stop());
  },
};
