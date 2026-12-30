import { Plus } from "lucide-react";
import { AccountMark } from "../../../components/account-mark";
import { Button } from "../../../components/controls";
import { useNotices } from "../../../components/notices";
import { useClient } from "../../../core/context";
import { useAccounts } from "../../../core/queries";
import { ACCOUNTS, useOpenPage } from "../pages";

export function AccountsSection() {
  const client = useClient();
  const openPage = useOpenPage();
  const { attempt, ask } = useNotices();
  const { data: accounts = [] } = useAccounts();
  const remove = async (id: number, label: string) => {
    const question = { title: `„${label}“ entfernen?`, text: "Die Nachrichten verschwinden von diesem Computer. Auf dem Server bleiben sie, noch nicht gesendete Entwürfe dieses Kontos gehen verloren.", confirm: "Konto entfernen" };
    if (await ask(question)) await attempt(() => client.removeAccount(id));
  };
  return (
    <>
      <ul>
        {accounts.map((account) => (
          <li key={account.id} className="flex items-center gap-3 border-t border-line py-3 first:border-t-0">
            <AccountMark account={account} size={36} />
            <span className="min-w-0 flex-1">
              <span className="block truncate font-semibold">{account.label}</span>
              <span className="block truncate text-sm text-ink-2">{account.address}</span>
            </span>
            <Button onClick={() => openPage({ kind: "account", id: account.id, back: ACCOUNTS })}>Bearbeiten</Button>
            <Button look="danger" onClick={() => void remove(account.id, account.label)}>
              Entfernen
            </Button>
          </li>
        ))}
      </ul>
      <Button icon={Plus} className="mt-3" onClick={() => openPage({ kind: "account", id: null, back: ACCOUNTS })}>
        Konto hinzufügen
      </Button>
    </>
  );
}
