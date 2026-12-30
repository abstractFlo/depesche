import type { MailClient } from "./mail-client";

/** The address of a mailto link, or null for any other one. */
export const mailAddress = (href: string) => (href.startsWith("mailto:") ? decodeURIComponent(href.slice(7).split("?")[0] ?? "") : null);

/** Opens a link from a message: an address starts a new message, the rest goes to the browser. */
export async function followLink(client: MailClient, href: string): Promise<void> {
  const address = mailAddress(href);
  if (address === null) await client.openLink(href);
  else await client.compose({ kind: "new", accountId: null, to: [address] });
}
