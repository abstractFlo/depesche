use depesche_application::Result;
use depesche_application::ports::{DraftStore, File};
use depesche_domain::draft::{Draft, DraftAttachment, DraftContent, DraftOrigin};
use depesche_domain::id::{DraftAttachmentId, DraftId};
use rusqlite::{Connection, Row};

use super::{Database, all, execute, json, new_id, optional, to_json};

fn read(row: &Row<'_>) -> rusqlite::Result<Draft> {
    Ok(Draft {
        id: DraftId(row.get("id")?),
        content: json(row, "content")?,
        origin: json(row, "origin")?,
        attachments: Vec::new(),
        updated_at: row.get("updated_at")?,
    })
}

fn with_attachments(connection: &Connection, mut draft: Draft) -> Result<Draft> {
    draft.attachments =
        all(connection, "SELECT id, name, length(content) AS size FROM draft_attachments WHERE draft_id = ? ORDER BY id", [draft.id.0], |row| {
            Ok(DraftAttachment { id: DraftAttachmentId(row.get("id")?), name: row.get("name")?, size: row.get("size")? })
        })?;
    Ok(draft)
}

impl DraftStore for Database {
    fn drafts(&self) -> Result<Vec<Draft>> {
        let connection = self.connection();
        let drafts = all(&connection, "SELECT * FROM drafts ORDER BY updated_at DESC, id DESC", [], read)?;
        drafts.into_iter().map(|draft| with_attachments(&connection, draft)).collect()
    }

    fn draft(&self, id: DraftId) -> Result<Draft> {
        let connection = self.connection();
        let draft = optional(&connection, "SELECT * FROM drafts WHERE id = ?", [id.0], read)?;
        with_attachments(&connection, draft.ok_or_else(|| depesche_application::Error::NotFound("the draft".to_owned()))?)
    }

    fn create_draft(&self, content: &DraftContent, origin: &DraftOrigin) -> Result<DraftId> {
        self.transaction(|transaction| {
            let id = new_id(transaction)?;
            execute(
                transaction,
                "INSERT INTO drafts (id, account_id, content, origin, updated_at) VALUES (?, ?, ?, ?, unixepoch())",
                (id, content.account_id.0, to_json(content)?, to_json(origin)?),
            )?;
            Ok(DraftId(id))
        })
    }

    fn update_draft(&self, id: DraftId, content: &DraftContent) -> Result<()> {
        let sql = "UPDATE drafts SET account_id = ?, content = ?, updated_at = unixepoch() WHERE id = ?";
        match self.execute(sql, (content.account_id.0, to_json(content)?, id.0))? {
            0 => Err(depesche_application::Error::NotFound("the draft".to_owned())),
            _ => Ok(()),
        }
    }

    fn delete_draft(&self, id: DraftId) -> Result<()> {
        self.execute("DELETE FROM drafts WHERE id = ?", [id.0]).map(drop)
    }

    fn add_attachment(&self, draft: DraftId, file: &File) -> Result<()> {
        self.execute(
            "INSERT INTO draft_attachments (draft_id, name, media_type, content) VALUES (?, ?, ?, ?)",
            (draft.0, &file.name, &file.media_type, &file.content),
        )
        .map(drop)
    }

    fn remove_attachment(&self, draft: DraftId, id: DraftAttachmentId) -> Result<()> {
        self.execute("DELETE FROM draft_attachments WHERE id = ? AND draft_id = ?", [id.0, draft.0]).map(drop)
    }

    fn attachment_files(&self, draft: DraftId) -> Result<Vec<File>> {
        self.all("SELECT name, media_type, content FROM draft_attachments WHERE draft_id = ? ORDER BY id", [draft.0], |row| {
            Ok(File { name: row.get("name")?, media_type: row.get("media_type")?, content: row.get("content")? })
        })
    }
}
