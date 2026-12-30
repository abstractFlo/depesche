use depesche_application::Result;
use depesche_application::ports::PreferenceStore;
use depesche_domain::id::{LabelId, SignatureId};
use depesche_domain::label::Label;
use depesche_domain::settings::Settings;
use depesche_domain::signature::Signature;

use super::{Database, json, optional, to_json};

impl PreferenceStore for Database {
    fn settings(&self) -> Result<Settings> {
        Ok(optional(&self.connection(), "SELECT value FROM settings", [], |row| json(row, "value"))?.unwrap_or_default())
    }

    fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.execute("INSERT INTO settings VALUES (1, ?) ON CONFLICT DO UPDATE SET value = excluded.value", [to_json(settings)?]).map(drop)
    }

    fn labels(&self) -> Result<Vec<Label>> {
        self.all("SELECT * FROM labels ORDER BY name COLLATE NOCASE", [], |row| {
            Ok(Label { id: LabelId(row.get("id")?), name: row.get("name")?, color: row.get("color")?, keyword: row.get("keyword")? })
        })
    }

    fn create_label(&self, name: &str, color: &str, keyword: &str) -> Result<LabelId> {
        self.insert("INSERT INTO labels (name, color, keyword) VALUES (?, ?, ?)", (name, color, keyword)).map(LabelId)
    }

    fn update_label(&self, label: &Label) -> Result<()> {
        self.execute("UPDATE labels SET name = ?, color = ? WHERE id = ?", (&label.name, &label.color, label.id.0)).map(drop)
    }

    fn delete_label(&self, id: LabelId) -> Result<()> {
        self.execute("DELETE FROM labels WHERE id = ?", [id.0]).map(drop)
    }

    fn signatures(&self) -> Result<Vec<Signature>> {
        self.all("SELECT * FROM signatures ORDER BY id", [], |row| {
            Ok(Signature { id: SignatureId(row.get("id")?), name: row.get("name")?, html: row.get("html")? })
        })
    }

    fn create_signature(&self, name: &str, html: &str) -> Result<SignatureId> {
        self.insert("INSERT INTO signatures (name, html) VALUES (?, ?)", (name, html)).map(SignatureId)
    }

    fn update_signature(&self, signature: &Signature) -> Result<()> {
        self.execute("UPDATE signatures SET name = ?, html = ? WHERE id = ?", (&signature.name, &signature.html, signature.id.0)).map(drop)
    }

    /// Also takes the signature away from the accounts and drafts that use it.
    fn delete_signature(&self, id: SignatureId) -> Result<()> {
        self.transaction(|transaction| {
            super::execute(transaction, "DELETE FROM signatures WHERE id = ?", [id.0])?;
            super::execute(
                transaction,
                "UPDATE accounts SET profile = json_set(profile, '$.signatureId', NULL) WHERE profile ->> '$.signatureId' = ?",
                [id.0],
            )?;
            super::execute(transaction, "UPDATE drafts SET content = json_set(content, '$.signatureId', NULL) WHERE content ->> '$.signatureId' = ?", [id.0])?;
            Ok(())
        })
    }
}
