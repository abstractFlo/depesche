import { Paperclip, SendHorizontal, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, ErrorNote, IconButton, Segments } from "../../components/controls";
import { HtmlFrame } from "../../components/html-frame";
import { useNotices } from "../../components/notices";
import { RichTextEditor } from "../../components/rich-text-editor";
import { WindowLayout } from "../../components/window";
import type { Account } from "../../core/bindings/Account";
import type { BodyFormat } from "../../core/bindings/BodyFormat";
import type { Draft } from "../../core/bindings/Draft";
import type { DraftContent } from "../../core/bindings/DraftContent";
import type { DraftId } from "../../core/bindings/DraftId";
import type { Signature } from "../../core/bindings/Signature";
import { useClient, useFrame } from "../../core/context";
import { useAccounts, useSignatures } from "../../core/queries";
import { errorText, fileSize, isAppError } from "../../core/text";
import { RecipientField } from "./recipient-field";

const SAVE_AFTER_MS = 600;
const PLAIN_SELECT = "h-8 max-w-full rounded-lg bg-transparent hover:bg-hover [&>option]:bg-panel";

const toPlain = (html: string) => {
  const page = new DOMParser().parseFromString(html.replace(/<\/(p|li|blockquote)>|<br\s*\/?>/g, "$&\n"), "text/html");
  return (page.body.textContent ?? "").replace(/\n{3,}/g, "\n\n").trim();
};
const toHtml = (text: string) => {
  const paragraph = document.createElement("p");
  return text
    .split("\n")
    .map((line) => {
      paragraph.textContent = line;
      return paragraph.outerHTML;
    })
    .join("");
};

export function ComposerWindow({ id }: { id: DraftId }) {
  const client = useClient();
  const { data: accounts } = useAccounts();
  const { data: signatures } = useSignatures();
  const [draft, setDraft] = useState<Draft | null>(null);
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    client.draft(id).then(setDraft, setError);
  }, [client, id]);
  if (error) {
    return (
      <WindowLayout bar="Nachricht verfassen">
        <div className="ml-3 flex-1 rounded-panel bg-panel p-5">
          <ErrorNote>{errorText(error)}</ErrorNote>
        </div>
      </WindowLayout>
    );
  }
  return draft && accounts && signatures ? <Composer draft={draft} accounts={accounts} signatures={signatures} /> : null;
}

function Composer({ draft, accounts, signatures }: { draft: Draft; accounts: Account[]; signatures: Signature[] }) {
  const client = useClient();
  const frame = useFrame();
  const { attempt, ask } = useNotices();
  const [content, setContent] = useState(draft.content);
  const [attachments, setAttachments] = useState(draft.attachments);
  const [showsCopies, setShowsCopies] = useState(draft.content.cc.length + draft.content.bcc.length > 0);
  const [isSending, setIsSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Saves a moment after the last change, and what is left when the window closes.
  const unsaved = useRef<DraftContent>(undefined);
  const timer = useRef<number>(undefined);
  const takeUnsaved = useCallback(() => {
    window.clearTimeout(timer.current);
    const latest = unsaved.current;
    unsaved.current = undefined;
    return latest;
  }, []);
  const save = useCallback(async () => {
    const latest = takeUnsaved();
    if (latest) await client.saveDraft(draft.id, latest);
  }, [client, draft.id, takeUnsaved]);
  const change = useCallback(
    (part: Partial<DraftContent>) =>
      setContent((current) => {
        const next = { ...current, ...part };
        unsaved.current = next;
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => void attempt(save), SAVE_AFTER_MS);
        return next;
      }),
    [attempt, save],
  );
  const saveForClosing = useCallback(async () => {
    try {
      await save();
    } catch (problem) {
      // a draft that was discarded in the list has nothing left to save, and must not hold its window
      if (!isAppError(problem) || problem.kind !== "notFound") throw problem;
    }
  }, [save]);
  useEffect(() => frame.onClose(saveForClosing), [frame, saveForClosing]);

  // a ref, because a held Ctrl+Enter repeats faster than the window is drawn again
  const isUnderWay = useRef(false);
  const send = async () => {
    if (isUnderWay.current) return;
    isUnderWay.current = true;
    // a recipient still being typed becomes one when its field loses the focus
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    await new Promise((resolve) => window.setTimeout(resolve));
    setIsSending(true);
    setError(null);
    try {
      await save();
      await client.sendDraft(draft.id);
      takeUnsaved();
      await frame.close();
    } catch (problem) {
      setError(errorText(problem));
      setIsSending(false);
    } finally {
      isUnderWay.current = false;
    }
  };
  const latestSend = useRef(send);
  latestSend.current = send;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key === "Enter") void latestSend.current();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  const discard = async () => {
    const hasText = content.body.trim() !== "" || attachments.length > 0;
    if (hasText && !(await ask({ title: "Entwurf verwerfen?", text: "Der geschriebene Text und die Anhänge gehen verloren.", confirm: "Verwerfen" }))) return;
    takeUnsaved();
    if (await attempt(() => client.discardDraft(draft.id))) await frame.close();
  };
  const switchFormat = (format: BodyFormat) => {
    if (format !== content.format) change({ format, body: format === "plain" ? toPlain(content.body) : toHtml(content.body) });
  };
  const switchAccount = (accountId: number) => change({ accountId, signatureId: accounts.find((account) => account.id === accountId)?.signatureId ?? null });

  const signature = signatures.find((candidate) => candidate.id === content.signatureId);
  const isReply = draft.origin.answers !== null;

  return (
    <WindowLayout bar={content.subject || "Neue Nachricht"}>
      <div className="ml-3 flex min-w-0 flex-1 flex-col overflow-hidden rounded-panel bg-panel shadow-panel ring-1 ring-line">
        <div className="flex h-12 shrink-0 items-center gap-2 border-b border-line px-5">
          <label htmlFor="account" className="w-14 text-ink-2">
            Von
          </label>
          <select id="account" value={content.accountId} onChange={(event) => switchAccount(Number(event.target.value))} disabled={isReply} className={`${PLAIN_SELECT} -ml-1 disabled:appearance-none`}>
            {accounts.map((account) => (
              <option key={account.id} value={account.id}>
                {account.senderName} ({account.address})
              </option>
            ))}
          </select>
        </div>
        <RecipientField label="An" value={content.to} onChange={(to) => change({ to })} autoFocus={content.to.length === 0}>
          {!showsCopies && (
            <button type="button" className="h-7 rounded-lg px-2 text-ink-2 hover:bg-hover hover:text-ink" onClick={() => setShowsCopies(true)}>
              Cc/Bcc
            </button>
          )}
        </RecipientField>
        {showsCopies && (
          <>
            <RecipientField label="Cc" value={content.cc} onChange={(cc) => change({ cc })} />
            <RecipientField label="Bcc" value={content.bcc} onChange={(bcc) => change({ bcc })} />
          </>
        )}
        <div className="flex h-11 shrink-0 items-center gap-2 border-b border-line px-5">
          <label htmlFor="subject" className="w-14 text-ink-2">
            Betreff
          </label>
          <input id="subject" value={content.subject} onChange={(event) => change({ subject: event.target.value })} className="h-8 min-w-0 flex-1 bg-transparent font-display text-lg font-semibold focus-visible:outline-none" />
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto">
          {content.format === "html" ? (
            <RichTextEditor key="html" initialHtml={content.body} placeholder="Schreib deine Nachricht" autoFocus={content.to.length > 0} onChange={(body) => change({ body })} className="min-h-44" />
          ) : (
            <textarea value={content.body} onChange={(event) => change({ body: event.target.value })} placeholder="Schreib deine Nachricht" aria-label="Nachricht" className="field-sizing-content block min-h-44 w-full resize-none bg-transparent px-5 py-3 leading-relaxed focus-visible:outline-none" />
          )}
          <div className="px-5 pb-4">
            <div className="flex items-center gap-1 text-sm text-ink-2">
              <label htmlFor="signature">Signatur</label>
              <select id="signature" value={content.signatureId ?? ""} onChange={(event) => change({ signatureId: event.target.value === "" ? null : Number(event.target.value) })} className={PLAIN_SELECT}>
                <option value="">Keine</option>
                {signatures.map(({ id, name }) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
              </select>
            </div>
            {signature && <HtmlFrame html={signature.html} remoteImages={false} />}
            {content.quote !== null && (
              <div className="mt-4 border-t border-line pt-3">
                <div className="mb-2 flex items-center justify-between text-sm text-ink-2">
                  {isReply ? "Zitierte Nachricht" : "Weitergeleitete Nachricht"}
                  <Button icon={X} className="h-7" onClick={() => change({ quote: null })}>
                    Entfernen
                  </Button>
                </div>
                <HtmlFrame html={content.quote} remoteImages={false} />
              </div>
            )}
          </div>
        </div>

        {attachments.length > 0 && (
          <ul aria-label="Anhänge" className="flex max-h-28 shrink-0 flex-wrap gap-2 overflow-y-auto border-t border-line px-5 py-3">
            {attachments.map((attachment) => (
              <li key={attachment.id} className="flex h-8 max-w-72 items-center gap-2 rounded-lg bg-field pr-1 pl-3">
                <span className="truncate">{attachment.name}</span>
                <span className="shrink-0 text-sm text-ink-2">{fileSize(attachment.size)}</span>
                <button type="button" data-tip="Anhang entfernen" aria-label={`${attachment.name} entfernen`} className="grid size-6 shrink-0 place-items-center rounded-md hover:bg-selected" onClick={() => void attempt(async () => setAttachments((await client.detachFile(draft.id, attachment.id)).attachments))}>
                  <X size={14} aria-hidden />
                </button>
              </li>
            ))}
          </ul>
        )}
        {error && (
          <div className="px-5 pb-3">
            <ErrorNote>{error}</ErrorNote>
          </div>
        )}
        <footer className="flex h-15 shrink-0 items-center gap-2 border-t border-line px-4">
          <Button look="primary" icon={SendHorizontal} className="h-10 px-5" disabled={isSending} data-tip="Nachricht senden" data-keys="Strg+Enter" onClick={() => void send()}>
            {isSending ? "Wird gesendet …" : "Senden"}
          </Button>
          <IconButton icon={Paperclip} label="Dateien anhängen" onClick={() => void attempt(async () => setAttachments((await client.attachFiles(draft.id)).attachments))} />
          <span className="flex-1" />
          <Segments label="Format" value={content.format} options={[["html", "Formatiert"], ["plain", "Nur Text"]]} onChange={switchFormat} />
          <IconButton icon={Trash2} label="Entwurf verwerfen" onClick={() => void discard()} />
        </footer>
      </div>
    </WindowLayout>
  );
}
