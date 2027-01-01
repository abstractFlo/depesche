import { keepPreviousData, useMutation, useMutationState, useQuery, useQueryClient } from "@tanstack/react-query";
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

export function useVersion() {
  const client = useClient();
  return useQuery({ queryKey: ["version"], queryFn: () => client.version() });
}

const HOUR_MS = 3_600_000;
const UPDATE: readonly string[] = ["update"];

/** The newer version, if there is one. It is looked up once, and again when `useUpdateSearch` or the user says so. */
export function useUpdate() {
  const client = useClient();
  return useQuery({ queryKey: UPDATE, queryFn: () => client.findUpdate() });
}

/** Keeps looking for a newer version, since the app may run for weeks. After a failure it tries again sooner. */
export function useUpdateSearch() {
  const queries = useQueryClient();
  const { dataUpdatedAt, errorUpdatedAt, isError } = useUpdate();
  useEffect(() => {
    const timer = window.setTimeout(() => void queries.invalidateQueries({ queryKey: UPDATE }), isError ? HOUR_MS : 6 * HOUR_MS);
    return () => window.clearTimeout(timer);
  }, [queries, dataUpdatedAt, errorUpdatedAt, isError]);
}

/** Installing goes on when its page is left, and is still seen when the user comes back to it. */
export function useInstallUpdate() {
  const client = useClient();
  const { mutate } = useMutation({ mutationKey: UPDATE, mutationFn: () => client.installUpdate() });
  const last = useMutationState({ filters: { mutationKey: UPDATE }, select: ({ state }) => state }).at(-1);
  return { install: () => mutate(), isInstalling: last?.status === "pending", error: last?.error ?? null };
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
