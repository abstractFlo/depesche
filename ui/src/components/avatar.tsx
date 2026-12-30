import type { EmailAddress } from "../core/bindings/EmailAddress";
import { displayName } from "../core/text";

/** Few hues, all as quiet as each other. */
const HUES = [10, 45, 85, 150, 190, 215, 250, 305];

function hueOf(text: string): number {
  let hash = 0;
  for (const c of text.toLowerCase()) hash = (hash * 31 + (c.codePointAt(0) ?? 0)) % 9973;
  return HUES[hash % HUES.length] ?? 0;
}

function initials(name: string): string {
  const words = name.replace(/@.*/, "").match(/[\p{L}\p{N}]+/gu) ?? ["?"];
  const letters = words.length > 1 ? [words[0], words.at(-1)] : [words[0]];
  return letters.map((word) => [...(word ?? "")][0]?.toUpperCase()).join("");
}

type AvatarLook = "quiet" | "unread" | "open";

function colors(look: AvatarLook, hue: number): { background: string; color: string } {
  switch (look) {
    case "quiet":
      return { background: `oklch(var(--initials) ${hue})`, color: "var(--ink-2)" };
    case "unread":
      return { background: `oklch(var(--initials-new) ${hue})`, color: "white" };
    case "open":
      return { background: "var(--accent)", color: "var(--accent-ink)" };
  }
}

export function Avatar({ person, look = "quiet", size, className = "" }: { person: EmailAddress | null; look?: AvatarLook; size: number; className?: string }) {
  return (
    <span aria-hidden className={`grid shrink-0 place-items-center rounded-[34%] font-display font-semibold ${className}`} style={{ width: size, height: size, fontSize: size * 0.34, ...colors(look, hueOf(person?.address ?? "")) }}>
      {initials(displayName(person))}
    </span>
  );
}
