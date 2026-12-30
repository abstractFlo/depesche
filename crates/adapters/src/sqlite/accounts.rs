use depesche_application::Result;
use depesche_application::ports::AccountStore;
use depesche_domain::account::{Account, AccountProfile};
use depesche_domain::id::AccountId;
use rusqlite::Row;

use super::{Database, json, to_json};

fn read(row: &Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account { id: AccountId(row.get("id")?), profile: json(row, "profile")? })
}

impl AccountStore for Database {
    fn accounts(&self) -> Result<Vec<Account>> {
        self.all("SELECT * FROM accounts ORDER BY id", [], read)
    }

    fn account(&self, id: AccountId) -> Result<Account> {
        self.one("the account", "SELECT * FROM accounts WHERE id = ?", [id.0], read)
    }

    fn create_account(&self, profile: &AccountProfile) -> Result<AccountId> {
        self.insert("INSERT INTO accounts (profile) VALUES (?)", [to_json(profile)?]).map(AccountId)
    }

    fn update_account(&self, account: &Account) -> Result<()> {
        self.execute("UPDATE accounts SET profile = ? WHERE id = ?", (to_json(&account.profile)?, account.id.0)).map(drop)
    }

    fn delete_account(&self, id: AccountId) -> Result<()> {
        self.execute("DELETE FROM accounts WHERE id = ?", [id.0]).map(drop)
    }
}
