import { ArrowLeft, AtSign, BookOpen, CircleArrowUp, Info, Keyboard, type LucideIcon, Palette, PenLine, RefreshCw, Signature as SignatureIcon, Tag } from "lucide-react";
import { type ComponentType, useEffect } from "react";
import { IconButton } from "../../../components/controls";
import { Stage, WindowLayout } from "../../../components/window";
import type { Settings } from "../../../core/bindings/Settings";
import { AccountFolders } from "../account/account-folders";
import { AccountForm } from "../account/account-form";
import { MAIL, type Page, type SettingsSection, useOpenPage } from "../pages";
import { AboutSection } from "./about-section";
import { AccountsSection } from "./accounts-section";
import { AppearanceSection, ComposingSection, ReadingSection, SyncSection } from "./general-sections";
import { LabelsSection } from "./labels-section";
import { ShortcutsSection } from "./shortcuts-section";
import { SignaturesSection } from "./signatures-section";
import { UpdatesSection } from "./updates-section";

export interface SectionProps {
  settings: Settings;
}

const SECTIONS: Record<SettingsSection, { name: string; icon: LucideIcon; content: ComponentType<SectionProps> }> = {
  accounts: { name: "Konten", icon: AtSign, content: AccountsSection },
  signatures: { name: "Signaturen", icon: SignatureIcon, content: SignaturesSection },
  labels: { name: "Labels", icon: Tag, content: LabelsSection },
  appearance: { name: "Darstellung", icon: Palette, content: AppearanceSection },
  reading: { name: "Lesen", icon: BookOpen, content: ReadingSection },
  composing: { name: "Verfassen", icon: PenLine, content: ComposingSection },
  sync: { name: "Abruf und Hinweise", icon: RefreshCw, content: SyncSection },
  shortcuts: { name: "Tastenkürzel", icon: Keyboard, content: ShortcutsSection },
  updates: { name: "Updates", icon: CircleArrowUp, content: UpdatesSection },
  about: { name: "Über Depesche", icon: Info, content: AboutSection },
};

export function SettingsPage({ page, settings }: { page: Exclude<Page, { kind: "mail" }>; settings: Settings }) {
  const openPage = useOpenPage();
  const back = page.kind === "account" ? page.back : MAIL;
  const active = page.kind === "account" ? "accounts" : page.section;
  const { name, content: Content } = SECTIONS[active];

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const isElsewhere = event.target instanceof Element && event.target.closest("input, textarea, select, dialog, [contenteditable]");
      if (event.key === "Escape" && !isElsewhere) openPage(back);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [openPage, back]);

  const bar = (
    <>
      <IconButton icon={ArrowLeft} label={back.kind === "mail" ? "Zurück zu den Nachrichten" : "Zurück zu den Konten"} keys="Esc" onClick={() => openPage(back)} />
      <h1 data-tauri-drag-region className="flex-1 self-stretch truncate pl-1 font-display text-lg leading-13 font-semibold">
        Einstellungen
      </h1>
    </>
  );
  return (
    <WindowLayout bar={bar}>
      <nav aria-label="Bereiche" className="grid w-68 shrink-0 content-start gap-px overflow-y-auto pt-3 pr-2.5 pl-3.5 max-[1080px]:w-58">
          {(Object.keys(SECTIONS) as SettingsSection[]).map((section) => {
            const { name, icon: Icon } = SECTIONS[section];
            const isActive = section === active;
            return (
              <button key={section} type="button" aria-current={isActive ? "page" : undefined} onClick={() => openPage({ kind: "settings", section })} className={`flex h-9 w-full items-center gap-3 rounded-xl px-3.5 text-left transition-colors duration-150 ${isActive ? "bg-selected font-semibold" : "text-ink-2 hover:bg-hover hover:text-ink"}`}>
                <Icon size={17} strokeWidth={1.75} aria-hidden />
                {name}
              </button>
            );
          })}
      </nav>
      <Stage>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-8 @3xl:px-11 @3xl:py-11">
          <div className="max-w-195">
            <h2 className="mb-6 font-display text-[2.125rem] leading-tight font-semibold tracking-tight">{page.kind === "account" ? (page.id === null ? "Konto hinzufügen" : "Konto bearbeiten") : name}</h2>
            <div className="rounded-panel bg-panel p-6">{page.kind === "account" ? <AccountForm key={page.id} id={page.id} onDone={() => openPage(back)} /> : <Content settings={settings} />}</div>
            {page.kind === "account" && page.id !== null && <AccountFolders id={page.id} />}
          </div>
        </div>
      </Stage>
    </WindowLayout>
  );
}
