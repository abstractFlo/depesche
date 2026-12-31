import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { type ReactNode, createContext, useContext, useEffect, useState } from "react";
import type { MailClient, Topic, WindowFrame } from "./mail-client";

const ClientContext = createContext<MailClient | null>(null);
const FrameContext = createContext<WindowFrame | null>(null);

function required<T>(value: T | null, name: string): T {
  if (!value) throw new Error(`${name} is used outside of AppProvider`);
  return value;
}

export const useClient = () => required(useContext(ClientContext), "useClient");
export const useFrame = () => required(useContext(FrameContext), "useFrame");

/** Which answers a change makes out of date, by the first part of their query key. */
const STALE_AFTER: Record<Topic, string[]> = {
  "accounts-changed": ["accounts", "navigation"],
  "mail-changed": ["navigation", "folders", "conversations", "conversation"],
  "drafts-changed": ["drafts", "navigation"],
  "preferences-changed": ["settings", "labels", "signatures", "navigation", "conversations", "conversation"],
};

/** A first sync reports every few messages; the lists follow at a calm pace. */
const SETTLE_MS = 120;

export function AppProvider({ client, frame, children }: { client: MailClient; frame: WindowFrame; children: ReactNode }) {
  const [queries] = useState(() => new QueryClient({ defaultOptions: { queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false } } }));

  useEffect(() => {
    const stale = new Set<string>();
    let timer: number | undefined;
    const subscriptions = (Object.keys(STALE_AFTER) as Topic[]).map((topic) =>
      client.onChange(topic, () => {
        for (const key of STALE_AFTER[topic]) stale.add(key);
        timer ??= window.setTimeout(() => {
          timer = undefined;
          for (const key of stale) void queries.invalidateQueries({ queryKey: [key] });
          stale.clear();
        }, SETTLE_MS);
      }),
    );
    return () => {
      window.clearTimeout(timer);
      for (const stop of subscriptions) stop();
    };
  }, [client, queries]);

  return (
    <ClientContext value={client}>
      <FrameContext value={frame}>
        <QueryClientProvider client={queries}>{children}</QueryClientProvider>
      </FrameContext>
    </ClientContext>
  );
}
