import { type ReactNode, createContext, useCallback, useContext, useMemo, useRef, useState } from "react";
import { errorText } from "../core/text";
import { Button } from "./controls";

interface Notice {
  text: string;
  isError?: boolean;
  action?: { label: string; run: () => void };
}

interface Question {
  title: string;
  text: string;
  confirm: string;
}

interface Notices {
  /** Says something at the bottom of the window for a few seconds. */
  tell: (notice: Notice) => void;
  /** Does something and tells when it fails. True when it worked. */
  attempt: (work: () => Promise<unknown>) => Promise<boolean>;
  /** Asks before something that cannot be undone. */
  ask: (question: Question) => Promise<boolean>;
}

const NoticeContext = createContext<Notices | null>(null);
const SHOWN_MS = 6000;

export function useNotices(): Notices {
  const notices = useContext(NoticeContext);
  if (!notices) throw new Error("useNotices is used outside of NoticeProvider");
  return notices;
}

export function NoticeProvider({ children }: { children: ReactNode }) {
  const [notice, setNotice] = useState<Notice | null>(null);
  const [question, setQuestion] = useState<Question | null>(null);
  const timer = useRef<number>(undefined);
  const dialog = useRef<HTMLDialogElement>(null);
  const answer = useRef<(confirmed: boolean) => void>(undefined);

  const tell = useCallback((next: Notice) => {
    window.clearTimeout(timer.current);
    setNotice(next);
    timer.current = window.setTimeout(() => setNotice(null), SHOWN_MS);
  }, []);
  const attempt = useCallback(
    async (work: () => Promise<unknown>) => {
      try {
        await work();
        return true;
      } catch (error) {
        tell({ text: errorText(error), isError: true });
        return false;
      }
    },
    [tell],
  );
  const ask = useCallback((next: Question) => {
    setQuestion(next);
    dialog.current?.showModal();
    return new Promise<boolean>((resolve) => {
      answer.current = resolve;
    });
  }, []);
  const notices = useMemo(() => ({ tell, attempt, ask }), [tell, attempt, ask]);

  return (
    <NoticeContext value={notices}>
      {children}
      <div aria-live="polite" className="pointer-events-none fixed inset-x-0 bottom-24 z-10 flex justify-center px-6">
        {notice && (
          <div className={`pointer-events-auto flex max-w-xl items-center gap-4 rounded-full bg-accent py-2 pl-5 text-accent-ink shadow-panel ${notice.action ? "pr-2" : "pr-5"}`}>
            <span className={notice.isError ? "font-semibold" : ""}>{notice.text}</span>
            {notice.action && (
              <button
                type="button"
                className="h-8 shrink-0 rounded-full px-3 font-semibold hover:bg-accent-ink/15"
                onClick={() => {
                  notice.action?.run();
                  setNotice(null);
                }}
              >
                {notice.action.label}
              </button>
            )}
          </div>
        )}
      </div>
      <dialog ref={dialog} onClose={(event) => answer.current?.(event.currentTarget.returnValue === "yes")} className="m-auto w-96 rounded-panel bg-panel p-6 text-ink shadow-panel backdrop:bg-black/40">
        <h2 className="font-display text-xl font-semibold">{question?.title}</h2>
        <p className="mt-1.5 text-ink-2">{question?.text}</p>
        <form method="dialog" className="mt-5 flex justify-end gap-2">
          <Button type="submit" value="no">
            Abbrechen
          </Button>
          <Button type="submit" value="yes" look="danger">
            {question?.confirm}
          </Button>
        </form>
      </dialog>
    </NoticeContext>
  );
}
