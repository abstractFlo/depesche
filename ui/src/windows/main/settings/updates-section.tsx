import { useEffect, useState } from "react";
import { Button, ErrorNote } from "../../../components/controls";
import { useNotices } from "../../../components/notices";
import type { Release } from "../../../core/bindings/Release";
import { useClient } from "../../../core/context";
import { REPOSITORY } from "../../../core/project";
import { useInstallUpdate, useUpdate, useVersion } from "../../../core/queries";
import { errorText } from "../../../core/text";
import { SettingRow } from "./setting-row";

const ALL_VERSIONS = `${REPOSITORY}/releases`;

/** A section of CHANGELOG.md, which knows headings, lists and plain lines. */
function Notes({ text }: { text: string }) {
  const lines = text.split("\n").filter((line) => line.trim() !== "");
  return (
    <div className="selectable">
      {lines.map((line, index) => {
        if (line.startsWith("#")) return <h4 key={index} className="mt-4 mb-1 font-semibold first:mt-0">{line.replace(/^#+\s*/, "")}</h4>;
        if (line.startsWith("- ")) return <p key={index} className="ml-4 list-item max-w-[64ch] list-disc text-ink-2">{line.slice(2)}</p>;
        return <p key={index} className="max-w-[64ch] text-ink-2">{line}</p>;
      })}
    </div>
  );
}

function Update({ release }: { release: Release }) {
  const client = useClient();
  const { attempt } = useNotices();
  const { install, isInstalling, error } = useInstallUpdate();
  const [percent, setPercent] = useState(0);
  useEffect(() => client.onUpdateProgress(setPercent), [client]);
  return (
    <section className="mt-3 border-t border-line pt-5">
      <h3 className="mb-3 font-display text-xl font-semibold">Version {release.version} ist da</h3>
      <Notes text={release.notes} />
      <p className="mt-5 max-w-[64ch] text-sm text-ink-2">Depesche schließt sich dafür kurz und öffnet sich dann wieder. Nachrichten, an denen du gerade schreibst, liegen danach unter „Entwürfe“.</p>
      <div className="mt-3 flex items-center gap-2">
        <Button look="primary" disabled={isInstalling} onClick={install}>
          {isInstalling ? (percent < 100 ? `Wird geladen … ${percent} %` : "Wird installiert …") : "Aktualisieren"}
        </Button>
        <Button onClick={() => void attempt(() => client.openLink(ALL_VERSIONS))}>Alle Änderungen</Button>
      </div>
      {error && !isInstalling && (
        <div className="mt-4">
          <ErrorNote>{errorText(error)}</ErrorNote>
        </div>
      )}
    </section>
  );
}

export function UpdatesSection() {
  const { data: version } = useVersion();
  const { data: release, error, isFetching, refetch } = useUpdate();
  const { isInstalling } = useInstallUpdate();
  return (
    <>
      <SettingRow name={release === null && !error ? `Version ${version} ist die neueste` : `Version ${version}`} hint="Depesche fragt beim Start und dann alle paar Stunden bei GitHub nach einer neueren Version. Installiert wird sie erst, wenn du zustimmst.">
        <Button disabled={isFetching || isInstalling} onClick={() => void refetch()}>
          {isFetching ? "Wird gesucht …" : "Jetzt suchen"}
        </Button>
      </SettingRow>
      {error && !isFetching && <ErrorNote>{errorText(error)}</ErrorNote>}
      {release && <Update release={release} />}
    </>
  );
}
