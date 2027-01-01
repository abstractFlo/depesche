import { type ReactNode, useMemo } from "react";
import { useClient } from "../core/context";
import { followLink, linkTarget } from "../core/links";

interface Block {
  kind: "text" | "quote" | "signature";
  lines: string[];
}

function blocksOf(text: string): Block[] {
  const blocks: Block[] = [];
  let inSignature = false;
  for (const line of text.trimEnd().split(/\r?\n/)) {
    if (line === "-- " || line === "--") inSignature = true;
    const kind = line.startsWith(">") ? "quote" : inSignature ? "signature" : "text";
    const last = blocks.at(-1);
    if (last?.kind === kind) last.lines.push(line);
    else blocks.push({ kind, lines: [line] });
  }
  return blocks;
}

function Linked({ text }: { text: string }) {
  const client = useClient();
  const parts: ReactNode[] = [];
  let end = 0;
  for (const match of text.matchAll(/https?:\/\/[^\s<>"]+[^\s<>".,;:!?)\]}'„“]/g)) {
    const url = match[0];
    const { before, host, after } = linkTarget(url);
    parts.push(
      text.slice(end, match.index),
      <a
        key={match.index}
        href={url}
        // letters that only look like others
        data-tip={url.toLowerCase().includes(host) ? undefined : before + host + after}
        className="text-accent underline underline-offset-2"
        onClick={(event) => {
          event.preventDefault();
          void followLink(client, url).catch(() => undefined);
        }}
      >
        {url}
      </a>,
    );
    end = match.index + url.length;
  }
  parts.push(text.slice(end));
  return parts;
}

/** A plain text message, with its quotes folded and its signature set back. */
export function TextBody({ text }: { text: string }) {
  const blocks = useMemo(() => blocksOf(text), [text]);
  return (
    <div tabIndex={-1} className="selectable max-w-[75ch] leading-relaxed wrap-anywhere whitespace-pre-wrap">
      {blocks.map((block, index) => {
        const content = <Linked text={block.lines.join("\n")} />;
        if (block.kind === "text") return <div key={index}>{content}</div>;
        if (block.kind === "signature") {
          return (
            <div key={index} className="mt-3 text-sm text-ink-2">
              {content}
            </div>
          );
        }
        return (
          <details key={index} className="my-2 whitespace-normal">
            <summary className="w-fit select-none list-none rounded-full bg-field px-3 text-sm leading-[22px] text-ink-2 hover:text-ink">Zitierter Text</summary>
            <div className="mt-2 whitespace-pre-wrap text-ink-2">{content}</div>
          </details>
        );
      })}
    </div>
  );
}
