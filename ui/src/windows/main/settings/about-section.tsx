import { useQuery } from "@tanstack/react-query";
import { ChevronRight } from "lucide-react";
import { useDeferredValue, useState } from "react";
import type { UsedPackage } from "virtual:licenses";
import { Button, TextInput } from "../../../components/controls";
import { Logo } from "../../../components/logo";
import { useNotices } from "../../../components/notices";
import { useClient } from "../../../core/context";
import { REPOSITORY } from "../../../core/project";
import { useVersion } from "../../../core/queries";

/** Large, and only of interest here, so it is loaded when it is looked at. */
const useLicenses = () => useQuery({ queryKey: ["licenses"], queryFn: async () => (await import("virtual:licenses")).default, staleTime: Number.POSITIVE_INFINITY });

const readable = (license: string) => license.replaceAll(" OR ", " oder ").replaceAll(" AND ", " und ");

function PackageRow({ used, texts }: { used: UsedPackage; texts: string[] }) {
  const client = useClient();
  const { attempt } = useNotices();
  const [isOpen, setIsOpen] = useState(false);
  return (
    <li className="border-t border-line first:border-t-0">
      <button type="button" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)} className="flex min-h-10 w-full items-center gap-2 rounded-lg py-1.5 text-left">
        <ChevronRight size={16} strokeWidth={1.75} aria-hidden className={`shrink-0 text-ink-2 transition-transform duration-150 ${isOpen ? "rotate-90" : ""}`} />
        <span className="min-w-0 flex-1 truncate">
          {used.name} <span className="text-sm text-ink-2">{used.version?.split("+")[0]}</span>
        </span>
        <span className="max-w-1/2 shrink-0 text-right text-sm text-ink-2">{readable(used.license)}</span>
      </button>
      {isOpen && (
        <div className="pb-4 pl-6">
          <Button onClick={() => void attempt(() => client.openLink(used.url))}>Projektseite öffnen</Button>
          {used.texts.map((place) => (
            <pre key={place} tabIndex={0} className="selectable mt-3 max-h-80 overflow-y-auto rounded-xl bg-field p-4 font-sans text-sm wrap-anywhere whitespace-pre-wrap text-ink-2">
              {texts[place]}
            </pre>
          ))}
        </div>
      )}
    </li>
  );
}

function UsedPackages() {
  const { data } = useLicenses();
  const [search, setSearch] = useState("");
  const wanted = useDeferredValue(search.trim().toLowerCase());
  if (!data) return <div className="mt-4 h-24 animate-pulse rounded-xl bg-field" />;
  const found = data.packages.filter(({ name, license }) => `${name} ${readable(license)}`.toLowerCase().includes(wanted));
  return (
    <>
      <p className="mb-4 max-w-[64ch] text-ink-2">Depesche benutzt {data.packages.length} Bibliotheken und Programme von anderen. Ein Klick zeigt den Text der Lizenz.</p>
      <TextInput type="search" aria-label="Verwendete Software durchsuchen" placeholder="Name oder Lizenz" value={search} onChange={(event) => setSearch(event.target.value)} />
      <ul className="mt-3">
        {found.map((used) => (
          <PackageRow key={`${used.name} ${used.version}`} used={used} texts={data.texts} />
        ))}
      </ul>
      {found.length === 0 && <p className="mt-3 text-ink-2">Nichts gefunden.</p>}
    </>
  );
}

export function AboutSection() {
  const client = useClient();
  const { attempt } = useNotices();
  const { data: version } = useVersion();
  const open = (url: string) => () => void attempt(() => client.openLink(url));
  return (
    <>
      <div className="flex items-center gap-4">
        <Logo size={48} />
        <div>
          <p className="font-display text-xl font-semibold">Depesche</p>
          <p className="text-ink-2">Version {version}</p>
        </div>
      </div>
      <p className="mt-5 max-w-[64ch]">Ein E-Mail-Programm für Windows, privat gebaut und zu 100 % mit KI entstanden. Es ist nicht für den produktiven Einsatz gedacht. Du benutzt es auf eigene Gefahr, ohne Gewähr und ohne Support.</p>
      <p className="mt-2 max-w-[64ch] text-ink-2">Der Code steht unter der MIT-Lizenz.</p>
      <div className="mt-4 flex flex-wrap gap-2">
        <Button onClick={open(REPOSITORY)}>Code auf GitHub</Button>
        <Button onClick={open(`${REPOSITORY}/blob/main/LICENSE`)}>Lizenz</Button>
      </div>
      <section className="mt-7 border-t border-line pt-5">
        <h3 className="mb-2 font-display text-xl font-semibold">Verwendete Software</h3>
        <UsedPackages />
      </section>
    </>
  );
}
