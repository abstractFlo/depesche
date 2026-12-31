import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { AccountId } from "./bindings/AccountId";
import type { ConversationQuery } from "./bindings/ConversationQuery";
import type { MessageId } from "./bindings/MessageId";
import type { SyncState } from "./bindings/SyncState";
import { useClient } from "./context";

export function useAccounts() {
  const client = useClient();
  return useQuery({ queryKey: ["accounts"], queryFn: () => client.accounts() });
}

export function useNavigation() {
  const client = useClient();
  return useQuery({ queryKey: ["navigation"], queryFn: () => client.navigation() });
}

export function useFolderChoices(account: AccountId) {
  const client = useClient();
  return useQuery({ queryKey: ["folders", account], queryFn: () => client.folderChoices(account) });
}

export function useConversations(query: ConversationQuery) {
  const client = useClient();
  return useQuery({ queryKey: ["conversations", query], queryFn: () => client.conversations(query), placeholderData: keepPreviousData });
}

export function useConversation(id: MessageId | null) {
  const client = useClient();
  return useQuery({ queryKey: ["conversation", id], queryFn: () => client.conversation(id ?? 0), enabled: id !== null });
}

export function useMessageBody(id: MessageId) {
  const client = useClient();
  return useQuery({ queryKey: ["body", id], queryFn: () => client.messageBody(id) });
}

export function useDrafts() {
  const client = useClient();
  return useQuery({ queryKey: ["drafts"], queryFn: () => client.drafts() });
}

export function useSettings() {
  const client = useClient();
  return useQuery({ queryKey: ["settings"], queryFn: () => client.settings() });
}

export function useLabels() {
  const client = useClient();
  return useQuery({ queryKey: ["labels"], queryFn: () => client.labels() });
}

export function useSignatures() {
  const client = useClient();
  return useQuery({ queryKey: ["signatures"], queryFn: () => client.signatures() });
}

export function useSyncStates(): ReadonlyMap<AccountId, SyncState> {
  const client = useClient();
  const [states, setStates] = useState<ReadonlyMap<AccountId, SyncState>>(new Map());
  useEffect(() => {
    const stop = client.onSyncState(({ accountId, state }) => setStates((known) => new Map(known).set(accountId, state)));
    // what happened before this window listened; what it heard since is newer
    void client.syncStates().then((all) => setStates((known) => new Map([...all.map(({ accountId, state }) => [accountId, state] as const), ...known])));
    return stop;
  }, [client]);
  return states;
}
