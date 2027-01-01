import { createContext, useContext } from "react";
import type { AccountId } from "../../core/bindings/AccountId";

export type SettingsSection = "accounts" | "signatures" | "labels" | "appearance" | "reading" | "composing" | "sync" | "shortcuts" | "updates" | "about";

/** What the main window shows. */
export type Page =
  | { kind: "mail" }
  | { kind: "settings"; section: SettingsSection }
  /** The form of an account, `null` for a new one. `back` is where it leads to when done. */
  | { kind: "account"; id: AccountId | null; back: Page };

export const MAIL: Page = { kind: "mail" };
export const ACCOUNTS: Page = { kind: "settings", section: "accounts" };
export const UPDATES: Page = { kind: "settings", section: "updates" };

export const PageContext = createContext<(page: Page) => void>(() => {
  throw new Error("useOpenPage is used outside of the main window");
});

export const useOpenPage = () => useContext(PageContext);
