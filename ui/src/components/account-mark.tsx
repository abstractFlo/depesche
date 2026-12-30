import type { Account } from "../core/bindings/Account";

export const initialOf = (account: Account) => account.label.slice(0, 1).toUpperCase();

/** Stands for an account by its initial, in the colour chosen for it. */
export function AccountMark({ account, size, className = "" }: { account: Account; size: number; className?: string }) {
  return (
    <span role="img" aria-label={`Konto ${account.label}`} data-tip={account.label} className={`grid shrink-0 place-items-center rounded-[34%] font-display font-semibold text-white ${className}`} style={{ width: size, height: size, fontSize: Math.max(size * 0.5, 10), background: account.color }}>
      {initialOf(account)}
    </span>
  );
}
