import { Archive, Download, FolderInput, Forward, ImageOff, Mail, MailOpen, MailPlus, OctagonAlert, Reply, ReplyAll, Star, Tag, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Avatar } from "../../components/avatar";
import { type MenuEntry, useContextMenu } from "../../components/context-menu";
import { Button, IconButton, LabelChip } from "../../components/controls";
import { HtmlFrame } from "../../components/html-frame";
import { Menu, MenuHeading, MenuItem } from "../../components/menu";
import { useNotices } from "../../components/notices";
import { copyEntry } from "../../components/text-menu";
import { TextBody } from "../../components/text-body";
import { Stage } from "../../components/window";
import type { Account } from "../../core/bindings/Account";
import type { Folder } from "../../core/bindings/Folder";
import type { Label } from "../../core/bindings/Label";
import type { Message } from "../../core/bindings/Message";
import type { MessageId } from "../../core/bindings/MessageId";
import type { Settings } from "../../core/bindings/Settings";
import { useClient } from "../../core/context";
import { useConversation, useMessageBody } from "../../core/queries";
import { displayName, errorText, fileSize, folderName, longDate, messagesText, shortDate } from "../../core/text";
import type { MailActions } from "./actions";
import { answerEntries } from "./menus";

const READ_DELAY_MS = 2000;

function Attachments({ message }: { message: Message }) {
  const client = useClient();
  const { attempt, tell } = useNotices();
  const openMenu = useContextMenu();
  if (message.attachments.length === 0) return null;
  const save = (index: number, name: string) => void attempt(async () => (await client.saveAttachment(message.id, index)) && tell({ text: `${name} gespeichert` }));
  return (
    <ul className="mt-4 flex flex-wrap gap-2" aria-label="Anhänge">
      {message.attachments.map(({ index, name, size }) => (
        <li key={index}>
          <button
            type="button"
            data-tip={`${name} speichern`}
            onClick={() => save(index, name)}
            onContextMenu={(event) => openMenu(event, [{ label: "Speichern unter …", icon: Download, run: () => save(index, name) }, copyEntry("Dateinamen kopieren", name)])}
            className="flex h-11 max-w-80 items-center gap-2.5 rounded-full bg-field px-4.5 text-left transition-colors duration-150 hover:bg-selected"
          >
            <Download size={16} strokeWidth={1.75} className="shrink-0 text-ink-2" aria-hidden />
            <span className="truncate font-semibold">{name}</span>
            <span className="shrink-0 text-sm text-ink-2 tabular-nums">{fileSize(size)}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Body({ id, loadImages }: { id: MessageId; loadImages: boolean }) {
  const { data: body, error } = useMessageBody(id);
  const [imagesWanted, setImagesWanted] = useState(false);
  if (error) return <p className="text-danger">{errorText(error)}</p>;
  if (!body) return <div className="h-24 animate-pulse rounded-xl bg-field" />;
  if (body.html === null) return <TextBody text={body.text} />;
  const showsImages = loadImages || imagesWanted;
  return (
    <>
      {body.hasRemoteImages && !showsImages && (
        <div className="mb-3 flex items-center gap-3 rounded-2xl bg-field py-2 pr-2 pl-4 text-sm">
          <ImageOff size={16} strokeWidth={1.75} className="shrink-0 text-ink-2" aria-hidden />
          <span className="flex-1">Externe Bilder sind blockiert. Sie verraten dem Absender, dass du die Nachricht geöffnet hast.</span>
          <Button onClick={() => setImagesWanted(true)}>
            Bilder laden
          </Button>
        </div>
      )}
      <HtmlFrame html={body.html} remoteImages={showsImages} fold />
    </>
  );
}

interface MessageProps {
  message: Message;
  initiallyOpen: boolean;
  /** Written by the user. */
  isOwn: boolean;
  /** Stands to one side, so that own messages and others' are told apart at a glance. */
  isIndented: boolean;
  settings: Settings;
  labels: Label[];
}

function MessageView({ message, initiallyOpen, isOwn, isIndented, settings, labels }: MessageProps) {
  const client = useClient();
  const { attempt } = useNotices();
  const openMenu = useContextMenu();
  const [isOpen, setIsOpen] = useState(initiallyOpen);
  const { envelope } = message;
  const toggleFlag = () => void attempt(() => client.setFlagged([message.id], !message.flagged));
  const sender = envelope.from?.address;
  const menu: MenuEntry[] = [
    ...answerEntries(client, attempt, message),
    "line",
    { label: message.flagged ? "Stern entfernen" : "Mit Stern markieren", icon: Star, run: toggleFlag },
    ...(sender ? ["line" as const, { label: "Neue Nachricht an Absender", icon: MailPlus, run: () => void attempt(() => client.compose({ kind: "new", accountId: message.accountId, to: [sender] })) }, copyEntry("Adresse des Absenders kopieren", sender)] : []),
  ];
  const recipients = [...envelope.to, ...envelope.cc];
  const people = (list: typeof recipients) => list.map((person) => (person.name ? `${person.name} <${person.address}>` : person.address)).join(", ");
  const onHover = "opacity-0 group-hover:opacity-100 focus-visible:opacity-100";
  return (
    <article onContextMenu={(event) => openMenu(event, menu)} className={`group rounded-panel bg-panel px-6 pt-4 pb-5 ${isIndented ? (isOwn ? "ml-6 @3xl:ml-14" : "mr-6 @3xl:mr-14") : ""}`}>
      <header className="flex items-start gap-3">
        <button type="button" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)} className="min-w-0 flex-1 rounded-md text-left">
          <span className="flex items-baseline gap-2">
            <span className={`truncate text-[0.9375rem] ${message.seen ? "font-semibold" : "font-bold"}`}>{isOwn ? "Du" : displayName(envelope.from)}</span>
            {isOpen && !isOwn && envelope.from?.name && <span className="truncate text-sm text-ink-2">{envelope.from.address}</span>}
          </span>
          <span className="block truncate text-sm text-ink-2" data-tip={isOpen ? people(recipients) : undefined}>
            {isOpen ? `An ${recipients.map(displayName).join(", ")}` : message.preview}
          </span>
        </button>
        {labels
          .filter(({ id }) => message.labelIds.includes(id))
          .map((label) => (
            <LabelChip key={label.id} name={label.name} color={label.color} />
          ))}
        <IconButton icon={Reply} label="Auf diese Nachricht antworten" className={`-my-1.5 -mr-2 ${onHover}`} onClick={() => void attempt(() => client.compose({ kind: "reply", messageId: message.id, everyone: false }))} />
        <IconButton icon={Star} label={message.flagged ? "Stern entfernen" : "Mit Stern markieren"} filled={message.flagged} className={`-my-1.5 -mr-1 ${message.flagged ? "text-star!" : onHover}`} onClick={toggleFlag} />
        <time data-tip={longDate(envelope.date)} className="shrink-0 pt-0.5 text-sm text-ink-2 tabular-nums">
          {shortDate(envelope.date)}
        </time>
      </header>
      {isOpen && (
        <div className="mt-3.5">
          <Body id={message.id} loadImages={settings.loadRemoteImages} />
          <Attachments message={message} />
        </div>
      )}
    </article>
  );
}

const SHOWN_PEOPLE = 4;

/** Who has written in the conversation. */
function People({ messages, isOwn }: { messages: Message[]; isOwn: (message: Message) => boolean }) {
  const senders = new Map(messages.map((message) => [`${isOwn(message)} ${message.envelope.from?.address.toLowerCase()}`, message]));
  const people = [...senders.values()].map(({ envelope }) => envelope.from);
  const names = [...senders.values()].map((message) => (isOwn(message) ? "Du" : displayName(message.envelope.from)));
  return (
    <div className="mt-4 flex items-center gap-3 text-[0.9375rem] text-ink-2">
      <span className="flex shrink-0">
        {people.slice(0, SHOWN_PEOPLE).map((person, index) => (
          <Avatar key={person?.address} person={person} look="open" size={38} className={`ring-2 ring-stage ${index > 0 ? "-ml-2" : ""}`} />
        ))}
      </span>
      <span className="truncate">{names.join(", ")}</span>
      {messages.length > 1 && <span className="shrink-0">{messagesText(messages.length)}</span>}
    </div>
  );
}

function Dock({ children }: { children: ReactNode }) {
  return <div className="flex items-center gap-0.5 rounded-full bg-accent p-1.5 text-accent-ink shadow-panel">{children}</div>;
}

function Placeholder({ children }: { children: ReactNode }) {
  return (
    <Stage aria-label="Nachricht">
      <div className="grid flex-1 content-center justify-items-center gap-3 p-8 text-center text-ink-2">{children}</div>
    </Stage>
  );
}

interface ReaderProps {
  /** The message whose conversation is open. */
  anchor: MessageId | null;
  selectedCount: number;
  settings: Settings;
  accounts: Account[];
  folders: Folder[];
  labels: Label[];
  actions: MailActions;
}

export function Reader({ anchor, selectedCount, settings, accounts, folders, labels, actions }: ReaderProps) {
  const client = useClient();
  const { attempt } = useNotices();
  const { data: messages, error } = useConversation(anchor);
  const unread = messages?.filter(({ seen }) => !seen).map(({ id }) => id) ?? [];
  const unreadKey = unread.join();
  // Which messages were new when the conversation was opened: they stay open once they count as read.
  const [opened, setOpened] = useState<{ anchor: MessageId | null; unread: Set<MessageId> }>({ anchor: null, unread: new Set() });
  if (messages && opened.anchor !== anchor) setOpened({ anchor, unread: new Set(unread) });

  useEffect(() => {
    if (anchor === null || unreadKey === "" || settings.markRead === "manually" || actions.keepsUnread(anchor)) return;
    const timer = window.setTimeout(() => void client.setSeen(unreadKey.split(",").map(Number), true), settings.markRead === "immediately" ? 0 : READ_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [anchor, unreadKey, settings.markRead]);

  const accountId = messages?.at(-1)?.accountId;
  const accountFolders = folders.filter((folder) => folder.accountId === accountId);
  const has = (role: Folder["role"]) => accountFolders.some((folder) => folder.role === role);
  const labelIds = new Set(messages?.flatMap((message) => message.labelIds));
  const toolbar = (
    <>
      <IconButton look="dock" icon={Archive} label="Archivieren" keys="E" disabled={!has("archive")} onClick={actions.archive} />
      <IconButton look="dock" icon={Trash2} label="Löschen" keys="Entf" onClick={actions.remove} />
      <IconButton look="dock" icon={OctagonAlert} label="Als Spam ablegen" disabled={!has("junk")} onClick={actions.markJunk} />
      <Menu look="dock" icon={FolderInput} label="Verschieben nach">
        {(close) => (
          <>
            <MenuHeading>Verschieben nach</MenuHeading>
            {accountFolders.map((folder) => (
              <MenuItem
                key={folder.id}
                depth={folder.depth}
                onSelect={() => {
                  close();
                  actions.moveTo(folder.id);
                }}
              >
                {folderName(folder)}
              </MenuItem>
            ))}
          </>
        )}
      </Menu>
      <Menu look="dock" icon={Tag} label="Labels vergeben">
        {() => (
          <>
            {labels.length === 0 && <MenuHeading>Noch keine Labels. Lege sie in den Einstellungen an.</MenuHeading>}
            {labels.map((label) => (
              <MenuItem key={label.id} checked={labelIds.has(label.id)} onSelect={() => actions.toggleLabel(label.id, !labelIds.has(label.id))}>
                <span className="size-2.5 shrink-0 rounded-full" style={{ background: label.color }} />
                <span className="truncate">{label.name}</span>
              </MenuItem>
            ))}
          </>
        )}
      </Menu>
      <IconButton look="dock" icon={unread.length > 0 ? MailOpen : Mail} label={unread.length > 0 ? "Als gelesen markieren" : "Als ungelesen markieren"} keys="U" onClick={actions.toggleSeen} />
    </>
  );

  if (selectedCount > 1) {
    return (
      <Placeholder>
        <p className="font-display text-xl font-semibold text-ink">{selectedCount} Unterhaltungen ausgewählt</p>
        <Dock>{toolbar}</Dock>
      </Placeholder>
    );
  }
  if (error) return <Placeholder>{errorText(error)}</Placeholder>;
  if (anchor === null || !messages) return <Placeholder>{anchor === null && <p>Wähle links eine Nachricht aus.</p>}</Placeholder>;

  const newest = messages.at(-1);
  if (!newest) return <Placeholder>Diese Unterhaltung ist leer.</Placeholder>;
  const reply = (everyone: boolean) => void attempt(() => client.compose({ kind: "reply", messageId: newest.id, everyone }));
  const forward = () => void attempt(() => client.compose({ kind: "forward", messageId: newest.id }));
  const severalPeople = newest.envelope.to.length + newest.envelope.cc.length > 1;
  const ordered = settings.newestMessageFirst ? messages.toReversed() : messages;

  const own = new Set(accounts.map(({ address }) => address.toLowerCase()));
  // anyone can write the user's address into a message as its sender, but only the user's own lie in the sent folder
  const isOwn = ({ envelope: { from }, folderId }: Message) => from !== null && own.has(from.address.toLowerCase()) && folders.some(({ id, role }) => id === folderId && role === "sent");

  return (
    <Stage aria-label="Nachricht">
      <div key={anchor} className="conversation-opens min-h-0 flex-1 overflow-y-auto px-6 pt-8 pb-28 @3xl:px-11 @3xl:pt-11">
        <h2 className="selectable max-w-[22ch] font-display text-[2.125rem] leading-[1.05] font-semibold tracking-tight text-balance wrap-anywhere @3xl:text-[2.75rem]">{newest.envelope.subject || "(kein Betreff)"}</h2>
        <People messages={messages} isOwn={isOwn} />
        <div className="mt-7 grid max-w-195 grid-cols-[minmax(0,1fr)] gap-2.5">
          {ordered.map((message) => (
            <MessageView
              key={message.id}
              message={message}
              settings={settings}
              labels={labels}
              isOwn={isOwn(message)}
              isIndented={messages.length > 1}
              initiallyOpen={message.id === newest.id || message.id === anchor || opened.unread.has(message.id) || !message.seen}
            />
          ))}
        </div>
      </div>
      <div className="pointer-events-none absolute inset-x-0 bottom-5 flex justify-center *:pointer-events-auto">
        <Dock>
          <button type="button" data-tip={severalPeople ? "Allen antworten" : "Antworten"} data-keys={severalPeople ? "A" : "R"} onClick={() => reply(severalPeople)} className="mr-1 flex h-10 items-center gap-2.5 rounded-full bg-accent-ink px-4 font-semibold whitespace-nowrap text-accent focus-visible:outline-accent">
            {severalPeople ? <ReplyAll size={18} strokeWidth={1.75} aria-hidden /> : <Reply size={18} strokeWidth={1.75} aria-hidden />}
            <span className="@max-2xl:sr-only">{severalPeople ? "Allen antworten" : "Antworten"}</span>
          </button>
          {severalPeople && <IconButton look="dock" icon={Reply} label="Nur dem Absender antworten" keys="R" onClick={() => reply(false)} />}
          <IconButton look="dock" icon={Forward} label="Weiterleiten" keys="F" onClick={forward} />
          {toolbar}
        </Dock>
      </div>
    </Stage>
  );
}
