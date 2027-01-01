import type { MailClient } from "./mail-client";

function decoded(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** The address of a mailto link, or null for any other one. */
export const mailAddress = (href: string) => (href.startsWith("mailto:") ? decoded(href.slice(7).split("?")[0] ?? "") : null);

/**
 * Where a link leads, with the part that decides it on its own. The host is the browser's reading of it: foreign letters
 * that look like others show as "xn--", and a name before an "@", which only looks like a host, is left out.
 */
export function linkTarget(href: string): { before: string; host: string; after: string } {
  const address = mailAddress(href);
  if (address !== null) return { before: "Nachricht an ", host: address, after: "" };
  const url = URL.canParse(href) ? new URL(href) : null;
  if (!url?.host) return { before: "", host: href, after: "" };
  return { before: `${url.protocol}//`, host: url.host, after: url.pathname + url.search + url.hash };
}

/** Opens a link from a message: an address starts a new message, the rest goes to the browser. */
export async function followLink(client: MailClient, href: string): Promise<void> {
  const address = mailAddress(href);
  // opened as it was read for showing it
  if (address === null) await client.openLink(URL.canParse(href) ? new URL(href).href : href);
  else await client.compose({ kind: "new", accountId: null, to: [address] });
}
