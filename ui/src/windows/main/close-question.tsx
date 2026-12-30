import { useEffect, useRef } from "react";
import { Button } from "../../components/controls";
import { useNotices } from "../../components/notices";
import type { OnClose } from "../../core/bindings/OnClose";
import type { Settings } from "../../core/bindings/Settings";
import { useClient, useFrame } from "../../core/context";

/** Asks once what closing the window should do. The answer becomes the setting. */
export function CloseQuestion({ settings }: { settings: Settings }) {
  const client = useClient();
  const frame = useFrame();
  const { attempt } = useNotices();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(
    () =>
      frame.onCloseAsked(() => {
        if (!dialog.current?.open) dialog.current?.showModal();
      }),
    [frame],
  );
  const decide = async (onClose: OnClose) => {
    dialog.current?.close();
    if (await attempt(() => client.saveSettings({ ...settings, onClose }))) await frame.close();
  };
  return (
    <dialog ref={dialog} aria-labelledby="close-question" className="m-auto w-108 rounded-panel bg-panel p-6 text-ink shadow-panel backdrop:bg-black/40">
      <h2 id="close-question" className="font-display text-xl font-semibold">
        Soll Depesche weiterlaufen?
      </h2>
      <p className="mt-1.5 text-ink-2">Dann ruft die App weiter Nachrichten ab und meldet neue. Du öffnest sie über das Symbol neben der Uhr. Deine Antwort gilt ab jetzt immer, ändern kannst du sie in den Einstellungen unter „Abruf und Hinweise“.</p>
      <div className="mt-5 flex justify-end gap-2">
        <Button onClick={() => void decide("quit")}>Beenden</Button>
        <Button look="primary" autoFocus onClick={() => void decide("keepRunning")}>
          Weiterlaufen lassen
        </Button>
      </div>
    </dialog>
  );
}
