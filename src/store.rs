use crate::{i18n::tr, model::*};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ITEM_FILTER_SQL: &str = "(?1=-1 OR group_id=?1) AND (instr(unicode_lower(content),?2)>0 OR instr(unicode_lower(title),?2)>0)
    AND (?3='' OR kind=?3) AND (?4='' OR source=?4) AND (?5=0 OR created_at>=?5) AND (?6=0 OR created_at<=?6)
    AND (?7 IS NULL OR (?7=0 AND NOT EXISTS(SELECT 1 FROM item_classifications a WHERE a.item_id=items.id AND a.category_id IS NOT NULL))
         OR EXISTS(SELECT 1 FROM item_classifications a WHERE a.item_id=items.id AND a.category_id=?7))
    AND (?8 IS NULL OR EXISTS(SELECT 1 FROM item_classifications a WHERE a.item_id=items.id AND a.subcategory_id=?8))
    AND (?9='' OR EXISTS(SELECT 1 FROM item_classifications a WHERE a.item_id=items.id AND instr(unicode_lower(a.comment),?9)>0))
    AND (?10 IS NULL OR (?10=1 AND pinned_at>0) OR (?10=0 AND pinned_at=0))
    AND (?11=0 OR group_id>=1)";

const ITEM_ORDER_SQL: &str =
    "CASE WHEN ?1>=1 AND pinned_at>0 THEN 1 ELSE 0 END DESC, CASE WHEN ?1>=1 AND pinned_at>0 THEN pinned_at ELSE 0 END DESC, copied_at DESC, id DESC";

pub struct Store {
    pub db: Connection,
    pub settings: Settings,
    pub config_path: PathBuf,
}

pub fn xdg_path(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME must be set")).join(fallback)
        })
}

fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

impl Store {
    pub fn open_for_backup() -> Result<Self> {
        let path = xdg_path("XDG_DATA_HOME", ".local/share").join("gnome-clip-notes/data.db");
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Self {
            db,
            settings: Settings::default(),
            config_path: PathBuf::new(),
        })
    }
    pub fn open() -> Result<Self> {
        let data = xdg_path("XDG_DATA_HOME", ".local/share").join("gnome-clip-notes");
        let config = xdg_path("XDG_CONFIG_HOME", ".config").join("gnome-clip-notes");
        private_dir(&data)?;
        private_dir(&config)?;
        let config_path = config.join("settings.json");
        let settings = if config_path.exists() {
            serde_json::from_slice(&fs::read(&config_path)?)?
        } else {
            Settings::default()
        };
        let db_path = data.join("data.db");
        let db = Connection::open(&db_path)?;
        fs::set_permissions(&db_path, fs::Permissions::from_mode(0o600))?;
        let mut store = Self {
            db,
            settings,
            config_path,
        };
        store.migrate()?;
        Ok(store)
    }

    pub(crate) fn migrate(&mut self) -> Result<()> {
        self.db.create_scalar_function(
            "unicode_lower",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |context| Ok(context.get::<String>(0)?.to_lowercase()),
        )?;
        self.db.busy_timeout(std::time::Duration::from_secs(5))?;
        let version: i64 = self.db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 4 {
            return Err(
                tr("Database was created by a newer application; refusing to open it").into(),
            );
        }
        self.db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA secure_delete=ON;",
        )?;
        if version == 0 {
            let tx = self.db.transaction()?;
            tx.execute_batch("CREATE TABLE groups(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, position INTEGER NOT NULL);
                INSERT INTO groups VALUES(0,'History',0),(1,'Notes',1);
                CREATE TABLE items(id INTEGER PRIMARY KEY, title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
                kind TEXT NOT NULL CHECK(kind IN ('text','link')), origin TEXT NOT NULL CHECK(origin IN ('clipboard','manual')),
                source TEXT NOT NULL DEFAULT '', source_id TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL, copied_at INTEGER NOT NULL, group_id INTEGER NOT NULL DEFAULT 0 REFERENCES groups(id));
                CREATE INDEX items_group_copied ON items(group_id,copied_at DESC);
                CREATE INDEX items_created ON items(created_at);
                PRAGMA user_version=1;")?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = self.db.transaction()?;
            tx.execute_batch("CREATE TABLE item_export_revisions(item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE, token BLOB NOT NULL);
                CREATE TABLE group_export_revisions(group_id INTEGER PRIMARY KEY REFERENCES groups(id) ON DELETE CASCADE, token BLOB NOT NULL);
                INSERT INTO item_export_revisions SELECT id,randomblob(16) FROM items;
                INSERT INTO group_export_revisions SELECT id,randomblob(16) FROM groups;
                CREATE TRIGGER item_export_revision_insert AFTER INSERT ON items BEGIN INSERT INTO item_export_revisions VALUES(new.id,randomblob(16)); END;
                CREATE TRIGGER item_export_revision_update AFTER UPDATE ON items BEGIN UPDATE item_export_revisions SET token=randomblob(16) WHERE item_id=new.id; END;
                CREATE TRIGGER group_export_revision_insert AFTER INSERT ON groups BEGIN INSERT INTO group_export_revisions VALUES(new.id,randomblob(16)); END;
                CREATE TRIGGER group_export_revision_update AFTER UPDATE ON groups BEGIN UPDATE group_export_revisions SET token=randomblob(16) WHERE group_id=new.id; END;
                PRAGMA user_version=2;")?;
            tx.commit()?;
        }
        if version < 3 {
            crate::classification::migrate(&mut self.db)?;
        }
        if version < 4 {
            let tx = self.db.transaction()?;
            tx.execute_batch(
                "ALTER TABLE items ADD COLUMN pinned_at INTEGER NOT NULL DEFAULT 0;
                 CREATE INDEX items_group_pinned ON items(group_id, pinned_at DESC, copied_at DESC, id DESC);
                 PRAGMA user_version=4;",
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn save_settings(&self) -> Result<()> {
        let tmp = self.config_path.with_extension("json.tmp");
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(&self.settings)?)?;
        file.sync_all()?;
        fs::rename(tmp, &self.config_path)?;
        Ok(())
    }

    pub fn capture(
        &mut self,
        content: &str,
        source: &str,
        source_id: &str,
        sensitive: bool,
    ) -> Result<bool> {
        self.capture_rich(content, None, source, source_id, sensitive)
    }

    pub fn capture_rich(
        &mut self,
        content: &str,
        html: Option<&str>,
        source: &str,
        source_id: &str,
        sensitive: bool,
    ) -> Result<bool> {
        if content.trim().is_empty()
            || content.len() > MAX_CONTENT
            || content.contains('\0')
            || ignored(&self.settings, source, source_id, sensitive)
        {
            return Ok(false);
        }
        let valid_html =
            html.filter(|h| !h.trim().is_empty() && h.len() <= MAX_CONTENT && !h.contains('\0'));
        let converted = crate::rich_capture::capture_content(
            content,
            valid_html,
            self.settings.convert_rich_text,
        );
        let final_content = if converted.trim().is_empty()
            || converted.len() > MAX_CONTENT
            || converted.contains('\0')
        {
            content
        } else {
            &converted
        };
        let existing: Option<i64> = self
            .db
            .query_row(
                "SELECT id FROM items WHERE group_id=0 AND content=?1 LIMIT 1",
                [final_content],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            self.db.execute(
                "UPDATE items SET copied_at=?1,source=?2,source_id=?3 WHERE id=?4",
                params![now(), source, source_id, id],
            )?;
        } else {
            self.db.execute("INSERT INTO items(content,kind,origin,source,source_id,created_at,updated_at,copied_at) VALUES(?1,?2,'clipboard',?3,?4,?5,?5,?5)", params![final_content,kind(final_content),source,source_id,now()])?;
        }
        Ok(true)
    }

    pub(crate) fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
        Ok(Item {
            id: r.get(0)?,
            title: r.get(1)?,
            content: r.get(2)?,
            kind: r.get(3)?,
            origin: r.get(4)?,
            source: r.get(5)?,
            source_id: r.get(6)?,
            created_at: r.get(7)?,
            updated_at: r.get(8)?,
            copied_at: r.get(9)?,
            group_id: r.get(10)?,
            pinned_at: r.get(11)?,
        })
    }
    pub fn get(&self, id: i64) -> Result<Item> {
        Ok(self
            .db
            .query_row("SELECT * FROM items WHERE id=?1", [id], Self::row)?)
    }
    pub fn groups(&self) -> Result<Vec<Group>> {
        Ok(self
            .db
            .prepare("SELECT id,name FROM groups ORDER BY position,id")?
            .query_map([], |r| {
                Ok(Group {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn query(&self, query: &Query) -> Result<Vec<Item>> {
        let limit = if query.limit <= 0 {
            60
        } else {
            query.limit.min(200)
        };
        let pattern = query.search.to_lowercase();
        let mut stmt = self.db.prepare(&format!(
            "SELECT * FROM items WHERE {ITEM_FILTER_SQL} ORDER BY {ITEM_ORDER_SQL} LIMIT ?12 OFFSET ?13"
        ))?;
        let items = stmt
            .query_map(
                params![
                    query.group_id,
                    pattern,
                    query.kind,
                    query.source,
                    query.since,
                    query.until,
                    query.category_id,
                    query.subcategory_id,
                    query.comment.to_lowercase(),
                    query.pinned.map(i64::from),
                    i64::from(query.exclude_history),
                    limit,
                    query.offset.max(0)
                ],
                Self::row,
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(items)
    }
    pub fn matching_item_ids(&self, query: &Query) -> Result<Vec<i64>> {
        let mut stmt = self.db.prepare(&format!(
            "SELECT id FROM items WHERE {ITEM_FILTER_SQL} ORDER BY {ITEM_ORDER_SQL}"
        ))?;
        let ids = stmt
            .query_map(
                params![
                    query.group_id,
                    query.search.to_lowercase(),
                    query.kind,
                    query.source,
                    query.since,
                    query.until,
                    query.category_id,
                    query.subcategory_id,
                    query.comment.to_lowercase(),
                    query.pinned.map(i64::from),
                    i64::from(query.exclude_history)
                ],
                |r| r.get(0),
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }
    pub fn query_json(&self, query: &Query) -> Result<String> {
        let sources = self.sources()?;
        let items = if query.metadata_only {
            Vec::new()
        } else {
            self.query(query)?
        };
        let mut result = json!({"items":items,"groups":self.groups()?,"settings":self.settings,"sources":sources});
        if query.metadata_only {
            result["localization"] = crate::i18n::shell_catalog().clone();
        }
        Ok(result.to_string())
    }
    pub fn sources(&self) -> Result<Vec<String>> {
        let sources: Vec<String> = self
            .db
            .prepare("SELECT DISTINCT source FROM items WHERE source<>'' ORDER BY source")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(sources)
    }
    pub fn save_item(&mut self, id: Option<i64>, title: &str, content: &str) -> Result<i64> {
        if content.len() > MAX_CONTENT || content.contains('\0') {
            return Err(tr("Text must be at most 1 MiB and contain no NUL characters").into());
        }
        if content.trim().is_empty() {
            return Err(tr("A note cannot be empty").into());
        }
        if let Some(id) = id {
            let changed = self.db.execute(
                "UPDATE items SET title=?1,content=?2,kind=?3,updated_at=?4 WHERE id=?5",
                params![title, content, kind(content), now(), id],
            )?;
            if changed == 0 {
                return Err(tr("This item was removed. Copy your text into a new note before closing the editor.").into());
            }
            Ok(id)
        } else {
            self.db.execute("INSERT INTO items(title,content,kind,origin,created_at,updated_at,copied_at,group_id) VALUES(?1,?2,?3,'manual',?4,?4,?4,1)", params![title,content,kind(content),now()])?;
            Ok(self.db.last_insert_rowid())
        }
    }
    pub fn rename(&self, id: i64, title: &str) -> Result<()> {
        self.db.execute(
            "UPDATE items SET title=?1,updated_at=?2 WHERE id=?3",
            params![title, now(), id],
        )?;
        Ok(())
    }
    pub fn delete(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM items WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn move_item(&self, id: i64, group: i64) -> Result<()> {
        self.db.execute(
            "UPDATE items SET pinned_at=CASE WHEN group_id=?1 THEN pinned_at ELSE 0 END,group_id=?1,updated_at=?2 WHERE id=?3",
            params![group, now(), id],
        )?;
        Ok(())
    }
    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<()> {
        if pinned {
            let changed = self.db.execute(
                "UPDATE items SET pinned_at=MAX(?1, pinned_at+1) WHERE id=?2 AND group_id>=1",
                params![now(), id],
            )?;
            if changed == 0 {
                return Err(tr("Only items in Notes or folders can be pinned.").into());
            }
        } else {
            self.db
                .execute("UPDATE items SET pinned_at=0 WHERE id=?1", [id])?;
        }
        Ok(())
    }
    pub fn create_group(&self, name: &str) -> Result<()> {
        if name.trim().is_empty() || name.len() > 100 {
            return Err(tr("Choose a folder name of 1–100 bytes").into());
        }
        self.db.execute("INSERT INTO groups(name,position) VALUES(?1,(SELECT COALESCE(MAX(position),1)+1 FROM groups))",[name.trim()])?;
        Ok(())
    }
    pub fn create_group_for_item(&mut self, id: i64, name: &str) -> Result<()> {
        if name.trim().is_empty() || name.len() > 100 {
            return Err(tr("Choose a folder name of 1–100 bytes").into());
        }
        let tx = self.db.transaction()?;
        tx.execute("INSERT INTO groups(name,position) VALUES(?1,(SELECT COALESCE(MAX(position),1)+1 FROM groups))", [name.trim()])?;
        let group = tx.last_insert_rowid();
        let changed = tx.execute(
            "UPDATE items SET group_id=?1,pinned_at=0,updated_at=?2 WHERE id=?3",
            params![group, now(), id],
        )?;
        if changed == 0 {
            return Err(tr("This item no longer exists. No folder was created.").into());
        }
        tx.commit()?;
        Ok(())
    }
    pub fn rename_group(&self, id: i64, name: &str) -> Result<()> {
        if id < 2 || name.trim().is_empty() || name.len() > 100 {
            return Err(tr("This folder cannot be renamed").into());
        }
        self.db.execute(
            "UPDATE groups SET name=?1 WHERE id=?2",
            params![name.trim(), id],
        )?;
        Ok(())
    }
    pub fn delete_group(&mut self, id: i64) -> Result<()> {
        if id < 2 {
            return Err(tr("Built-in folders cannot be deleted").into());
        }
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE items SET group_id=1,pinned_at=0 WHERE group_id=?1",
            [id],
        )?;
        tx.execute("DELETE FROM groups WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    }
    pub fn reorder_group(&mut self, id: i64, direction: i64) -> Result<()> {
        if id < 2 {
            return Ok(());
        }
        let groups = self.groups()?;
        if let Some(index) = groups.iter().position(|g| g.id == id) {
            let other = index as i64 + direction;
            if other < 2 || other >= groups.len() as i64 {
                return Ok(());
            }
            let tx = self.db.transaction()?;
            for (position, g) in groups.iter().enumerate() {
                let position = if position == index {
                    other
                } else if position == other as usize {
                    index as i64
                } else {
                    position as i64
                };
                tx.execute(
                    "UPDATE groups SET position=?1 WHERE id=?2",
                    params![position, g.id],
                )?;
            }
            tx.commit()?;
        }
        Ok(())
    }
    pub fn expiry_count(&self, days: i64) -> Result<i64> {
        if days <= 0 {
            return Ok(0);
        }
        Ok(self.db.query_row(
            "SELECT count(*) FROM items WHERE group_id=0 AND copied_at<?1",
            [now() - days * 86400],
            |r| r.get(0),
        )?)
    }
    pub fn prune(&self) -> Result<usize> {
        if self.settings.retention_days <= 0 {
            return Ok(0);
        }
        Ok(self.db.execute(
            "DELETE FROM items WHERE group_id=0 AND copied_at<?1",
            [now() - self.settings.retention_days * 86400],
        )?)
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        if path.exists() {
            return Err(tr("Backup destination already exists; choose a new file").into());
        }
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
        self.db.backup(rusqlite::DatabaseName::Main, path, None)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeFolder {
    pub id: i64,
    pub name: String,
    pub item_count: i64,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeItemSummary {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub updated_at: i64,
    pub created_at: i64,
    pub pinned_at: i64,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeItem {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub content: String,
    pub updated_at: i64,
    pub created_at: i64,
    pub pinned_at: i64,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeItemDetails {
    pub id: i64,
    pub folder_id: i64,
    pub folder_name: String,
    pub title: String,
    pub kind: String,
    pub origin: String,
    pub source: String,
    pub source_id: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub copied_at: i64,
    pub pinned_at: i64,
    pub char_count: usize,
    pub word_count: usize,
    pub category_name: Option<String>,
    pub subcategory_name: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeSaveResult {
    pub id: i64,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeRenameResult {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeMoveResult {
    pub id: i64,
    pub folder_id: i64,
    pub pinned_at: i64,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct BridgeSearchParams {
    pub query: String,
    pub folder_id: Option<i64>,
    pub include_history: bool,
    pub kind: String,
    pub source: String,
    pub since: i64,
    pub until: i64,
    pub category_id: Option<i64>,
    pub subcategory_id: Option<i64>,
    pub comment: String,
    pub pinned: Option<bool>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeSearchItem {
    pub id: i64,
    pub folder_id: i64,
    pub folder_name: String,
    pub title: String,
    pub snippet: String,
    pub kind: String,
    pub origin: String,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub copied_at: i64,
    pub pinned_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BridgeFilters {
    pub sources: Vec<String>,
    pub classification_enabled: bool,
    pub comments_enabled: bool,
    pub categories: Vec<Category>,
}

const MAX_BRIDGE_TITLE_BYTES: usize = 4096;
const BRIDGE_SNIPPET_CHARS: usize = 160;
const BRIDGE_SNIPPET_LEAD_CHARS: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    NotFound(String),
    ContentTooLarge {
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidContent(String),
    Conflict {
        current_revision: String,
        title: String,
        content: String,
        updated_at: i64,
    },
    Forbidden(String),
    Internal(String),
}

impl From<rusqlite::Error> for BridgeError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn validate_bridge_content(content: &str) -> std::result::Result<(), BridgeError> {
    if content.len() > MAX_CONTENT {
        return Err(BridgeError::ContentTooLarge {
            max_bytes: MAX_CONTENT,
            actual_bytes: content.len(),
        });
    }
    if content.trim().is_empty() || content.contains('\0') {
        return Err(BridgeError::InvalidContent(
            "Content must not be empty or contain NUL characters".to_string(),
        ));
    }
    Ok(())
}

fn validate_bridge_title(title: &str) -> std::result::Result<&str, BridgeError> {
    if title.contains('\0') {
        return Err(BridgeError::InvalidContent(
            "Title must not contain NUL characters".to_string(),
        ));
    }
    let trimmed = title.trim();
    if trimmed.len() > MAX_BRIDGE_TITLE_BYTES {
        return Err(BridgeError::InvalidContent(
            "Title exceeds maximum length".to_string(),
        ));
    }
    Ok(trimmed)
}

fn build_search_snippet(content: &str, query: &str) -> String {
    let normalized: String = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return String::new();
    }
    let orig_chars: Vec<char> = normalized.chars().collect();
    let needle: Vec<char> = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .flat_map(|c| c.to_lowercase())
        .collect();

    let match_char_idx = if !needle.is_empty() {
        let mut lower_chars = Vec::with_capacity(orig_chars.len());
        let mut lower_to_orig = Vec::with_capacity(orig_chars.len());
        for (idx, ch) in orig_chars.iter().enumerate() {
            for lc in ch.to_lowercase() {
                lower_chars.push(lc);
                lower_to_orig.push(idx);
            }
        }
        lower_chars
            .windows(needle.len())
            .position(|w| w == needle.as_slice())
            .map(|pos| lower_to_orig[pos])
    } else {
        None
    };

    let mut start = match match_char_idx {
        Some(idx) => idx.saturating_sub(BRIDGE_SNIPPET_LEAD_CHARS),
        None => 0,
    };
    let end = (start + BRIDGE_SNIPPET_CHARS).min(orig_chars.len());
    if end == orig_chars.len() {
        start = end.saturating_sub(BRIDGE_SNIPPET_CHARS);
    }

    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(&orig_chars[start..end]);
    if end < orig_chars.len() {
        out.push('…');
    }
    out
}

impl Store {
    pub fn bridge_list_folders(
        &self,
        include_history: bool,
    ) -> std::result::Result<Vec<BridgeFolder>, BridgeError> {
        let mut stmt = self.db.prepare(
            "SELECT g.id, g.name, COUNT(i.id) AS item_count, g.position
             FROM groups g
             LEFT JOIN items i ON i.group_id = g.id
             WHERE (?1 = 1 OR g.id <> 0)
             GROUP BY g.id, g.name, g.position
             ORDER BY g.position, g.id",
        )?;
        let folders = stmt
            .query_map([i64::from(include_history)], |r| {
                Ok(BridgeFolder {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    item_count: r.get(2)?,
                    position: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(folders)
    }

    pub fn bridge_list_items(
        &mut self,
        folder_id: i64,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> std::result::Result<Vec<BridgeItemSummary>, BridgeError> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM groups WHERE id=?1)",
            [folder_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(BridgeError::NotFound(format!(
                "Folder {folder_id} does not exist"
            )));
        }
        let sql_limit = limit.unwrap_or(-1);
        let sql_offset = offset.unwrap_or(0).max(0);
        let mut stmt = tx.prepare(
            "SELECT i.id, i.group_id, i.title, i.updated_at, i.created_at,
                    CASE WHEN i.group_id >= 1 THEN i.pinned_at ELSE 0 END,
                    r.token
             FROM items i
             JOIN item_export_revisions r ON r.item_id = i.id
             WHERE i.group_id = ?1
             ORDER BY CASE WHEN ?1 >= 1 AND i.pinned_at > 0 THEN 1 ELSE 0 END DESC,
                      CASE WHEN ?1 >= 1 AND i.pinned_at > 0 THEN i.pinned_at ELSE 0 END DESC,
                      i.copied_at DESC, i.id DESC
             LIMIT ?2 OFFSET ?3",
        )?;
        let items = stmt
            .query_map(params![folder_id, sql_limit, sql_offset], |r| {
                let token: Vec<u8> = r.get(6)?;
                Ok(BridgeItemSummary {
                    id: r.get(0)?,
                    folder_id: r.get(1)?,
                    title: r.get(2)?,
                    updated_at: r.get(3)?,
                    created_at: r.get(4)?,
                    pinned_at: r.get(5)?,
                    revision: hex_encode(&token),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        tx.commit()?;
        Ok(items)
    }

    pub fn bridge_read_item(&self, id: i64) -> std::result::Result<BridgeItem, BridgeError> {
        let item = self
            .db
            .query_row(
                "SELECT i.id, i.group_id, i.title, i.content, i.updated_at, i.created_at,
                        CASE WHEN i.group_id >= 1 THEN i.pinned_at ELSE 0 END,
                        r.token
                 FROM items i
                 JOIN item_export_revisions r ON r.item_id = i.id
                 WHERE i.id = ?1",
                [id],
                |r| {
                    let token: Vec<u8> = r.get(7)?;
                    Ok(BridgeItem {
                        id: r.get(0)?,
                        folder_id: r.get(1)?,
                        title: r.get(2)?,
                        content: r.get(3)?,
                        updated_at: r.get(4)?,
                        created_at: r.get(5)?,
                        pinned_at: r.get(6)?,
                        revision: hex_encode(&token),
                    })
                },
            )
            .optional()?;
        item.ok_or_else(|| BridgeError::NotFound(format!("Item {id} does not exist")))
    }

    fn effective_settings(&self) -> Settings {
        if !self.config_path.as_os_str().is_empty() && self.config_path.exists() {
            if let Ok(bytes) = fs::read(&self.config_path) {
                if let Ok(parsed) = serde_json::from_slice::<Settings>(&bytes) {
                    return parsed;
                }
            }
        }
        self.settings.clone()
    }

    pub fn bridge_read_item_details(
        &self,
        id: i64,
    ) -> std::result::Result<BridgeItemDetails, BridgeError> {
        let settings = self.effective_settings();
        let details = self
            .db
            .query_row(
                "SELECT i.id, i.group_id, g.name, i.title, i.content, i.kind, i.origin,
                        i.source, i.source_id, i.created_at, i.updated_at, i.copied_at,
                        CASE WHEN i.group_id >= 1 THEN i.pinned_at ELSE 0 END,
                        c.name, sc.name, COALESCE(a.comment, '')
                 FROM items i
                 JOIN groups g ON g.id = i.group_id
                 LEFT JOIN item_classifications a ON a.item_id = i.id
                 LEFT JOIN categories c ON c.id = a.category_id
                 LEFT JOIN subcategories sc ON sc.id = a.subcategory_id AND sc.category_id = a.category_id
                 WHERE i.id = ?1",
                [id],
                |r| {
                    let content: String = r.get(4)?;
                    let raw_category: Option<String> = r.get(13)?;
                    let raw_subcategory: Option<String> = r.get(14)?;
                    let raw_comment: String = r.get(15)?;
                    let (category_name, subcategory_name) = if settings.classification_enabled {
                        (raw_category, raw_subcategory)
                    } else {
                        (None, None)
                    };
                    let comment = if settings.comments_enabled && !raw_comment.trim().is_empty() {
                        Some(raw_comment)
                    } else {
                        None
                    };
                    Ok(BridgeItemDetails {
                        id: r.get(0)?,
                        folder_id: r.get(1)?,
                        folder_name: r.get(2)?,
                        title: r.get(3)?,
                        kind: r.get(5)?,
                        origin: r.get(6)?,
                        source: r.get(7)?,
                        source_id: r.get(8)?,
                        created_at: r.get(9)?,
                        updated_at: r.get(10)?,
                        copied_at: r.get(11)?,
                        pinned_at: r.get(12)?,
                        char_count: content.chars().count(),
                        word_count: content.split_whitespace().count(),
                        category_name,
                        subcategory_name,
                        comment,
                    })
                },
            )
            .optional()?;
        details.ok_or_else(|| BridgeError::NotFound(format!("Item {id} does not exist")))
    }

    pub fn bridge_save_item(
        &mut self,
        id: i64,
        content: &str,
        expected_revision: &str,
        title: Option<&str>,
    ) -> std::result::Result<BridgeSaveResult, BridgeError> {
        validate_bridge_content(content)?;
        let validated_title = match title {
            Some(t) => Some(validate_bridge_title(t)?),
            None => None,
        };

        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current: Option<(i64, String, String, i64, Vec<u8>)> = tx
            .query_row(
                "SELECT i.group_id, i.title, i.content, i.updated_at, r.token
                 FROM items i
                 JOIN item_export_revisions r ON r.item_id = i.id
                 WHERE i.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let (group_id, existing_title, existing_content, existing_updated_at, token) =
            current.ok_or_else(|| BridgeError::NotFound(format!("Item {id} does not exist")))?;

        if group_id == 0 {
            return Err(BridgeError::Forbidden(
                "History items cannot be edited via bridge".to_string(),
            ));
        }

        let current_revision = hex_encode(&token);
        if current_revision != expected_revision {
            return Err(BridgeError::Conflict {
                current_revision,
                title: existing_title,
                content: existing_content,
                updated_at: existing_updated_at,
            });
        }

        let new_title = validated_title.unwrap_or(&existing_title);
        let updated_at = now();
        tx.execute(
            "UPDATE items SET title=?1, content=?2, kind=?3, updated_at=?4 WHERE id=?5",
            params![new_title, content, kind(content), updated_at, id],
        )?;
        let new_token: Vec<u8> = tx.query_row(
            "SELECT token FROM item_export_revisions WHERE item_id=?1",
            [id],
            |r| r.get(0),
        )?;
        tx.commit()?;

        Ok(BridgeSaveResult {
            id,
            revision: hex_encode(&new_token),
            updated_at,
        })
    }

    pub fn bridge_create_item(
        &mut self,
        title: Option<&str>,
        content: &str,
    ) -> std::result::Result<BridgeItem, BridgeError> {
        validate_bridge_content(content)?;
        let normalized_title = validate_bridge_title(title.unwrap_or(""))?;
        let id = self
            .save_item(None, normalized_title, content)
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        self.bridge_read_item(id)
    }

    pub fn bridge_rename_item(
        &mut self,
        id: i64,
        title: &str,
        expected_revision: Option<&str>,
    ) -> std::result::Result<BridgeRenameResult, BridgeError> {
        let normalized_title = validate_bridge_title(title)?;
        let current = self.bridge_read_item(id)?;
        if current.folder_id == 0 {
            return Err(BridgeError::Forbidden(
                "History items cannot be renamed via bridge".to_string(),
            ));
        }
        if let Some(expected) = expected_revision {
            if current.revision != expected {
                return Err(BridgeError::Conflict {
                    current_revision: current.revision,
                    title: current.title,
                    content: current.content,
                    updated_at: current.updated_at,
                });
            }
        }
        self.rename(id, normalized_title)
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        let updated = self.bridge_read_item(id)?;
        Ok(BridgeRenameResult {
            id: updated.id,
            folder_id: updated.folder_id,
            title: updated.title,
            revision: updated.revision,
            updated_at: updated.updated_at,
        })
    }

    pub fn bridge_move_item(
        &mut self,
        id: i64,
        folder_id: i64,
        expected_revision: Option<&str>,
    ) -> std::result::Result<BridgeMoveResult, BridgeError> {
        if folder_id == 0 {
            return Err(BridgeError::Forbidden(
                "Items cannot be moved to History via bridge".to_string(),
            ));
        }
        if folder_id < 0 {
            return Err(BridgeError::NotFound(format!(
                "Folder {folder_id} does not exist"
            )));
        }
        let current = self.bridge_read_item(id)?;
        if current.folder_id == 0 {
            return Err(BridgeError::Forbidden(
                "History items cannot be moved via bridge".to_string(),
            ));
        }
        let groups = self
            .groups()
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        if !groups.iter().any(|g| g.id == folder_id) {
            return Err(BridgeError::NotFound(format!(
                "Folder {folder_id} does not exist"
            )));
        }
        if let Some(expected) = expected_revision {
            if current.revision != expected {
                return Err(BridgeError::Conflict {
                    current_revision: current.revision,
                    title: current.title,
                    content: current.content,
                    updated_at: current.updated_at,
                });
            }
        }
        self.move_item(id, folder_id)
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        let updated = self.bridge_read_item(id)?;
        Ok(BridgeMoveResult {
            id: updated.id,
            folder_id: updated.folder_id,
            pinned_at: updated.pinned_at,
            revision: updated.revision,
            updated_at: updated.updated_at,
        })
    }

    pub fn bridge_search_items(
        &self,
        params: &BridgeSearchParams,
    ) -> std::result::Result<Vec<BridgeSearchItem>, BridgeError> {
        let settings = self.effective_settings();
        let groups = self
            .groups()
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        let mut folder_names: std::collections::HashMap<i64, String> =
            groups.into_iter().map(|g| (g.id, g.name)).collect();
        folder_names
            .entry(0)
            .or_insert_with(|| "History".to_string());

        let (group_id, exclude_history) = match params.folder_id {
            Some(fid) => {
                if !folder_names.contains_key(&fid) {
                    return Err(BridgeError::NotFound(format!(
                        "Folder {fid} does not exist"
                    )));
                }
                (fid, false)
            }
            None => (-1, !params.include_history),
        };

        let query = Query {
            metadata_only: false,
            search: params.query.clone(),
            group_id,
            exclude_history,
            kind: params.kind.clone(),
            source: params.source.clone(),
            since: params.since,
            until: params.until,
            category_id: if settings.classification_enabled {
                params.category_id
            } else {
                None
            },
            subcategory_id: if settings.classification_enabled {
                params.subcategory_id
            } else {
                None
            },
            comment: if settings.comments_enabled {
                params.comment.clone()
            } else {
                String::new()
            },
            pinned: params.pinned,
            limit: if params.limit <= 0 {
                50
            } else {
                params.limit.min(200)
            },
            offset: params.offset.max(0),
        };

        let items = self
            .query(&query)
            .map_err(|e| BridgeError::Internal(e.to_string()))?;

        Ok(items
            .into_iter()
            .map(|item| {
                let folder_name = folder_names
                    .get(&item.group_id)
                    .cloned()
                    .unwrap_or_else(|| "Notes".to_string());
                let pinned_at = if item.group_id >= 1 {
                    item.pinned_at
                } else {
                    0
                };
                let snippet = build_search_snippet(&item.content, &params.query);
                BridgeSearchItem {
                    id: item.id,
                    folder_id: item.group_id,
                    folder_name,
                    title: item.title,
                    snippet,
                    kind: item.kind,
                    origin: item.origin,
                    source: item.source,
                    created_at: item.created_at,
                    updated_at: item.updated_at,
                    copied_at: item.copied_at,
                    pinned_at,
                }
            })
            .collect())
    }

    pub fn bridge_list_filters(&self) -> std::result::Result<BridgeFilters, BridgeError> {
        let settings = self.effective_settings();
        let sources = self
            .sources()
            .map_err(|e| BridgeError::Internal(e.to_string()))?;
        let categories = if settings.classification_enabled {
            self.categories()
                .map_err(|e| BridgeError::Internal(e.to_string()))?
        } else {
            Vec::new()
        };
        Ok(BridgeFilters {
            sources,
            classification_enabled: settings.classification_enabled,
            comments_enabled: settings.comments_enabled,
            categories,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library_items::joined_content;
    fn store() -> Store {
        let mut s = Store {
            db: Connection::open_in_memory().unwrap(),
            settings: Settings::default(),
            config_path: PathBuf::new(),
        };
        s.migrate().unwrap();
        s
    }
    #[test]
    fn matching_ids_use_the_page_filters_without_the_page_limit() {
        let mut s = store();
        for n in 0..215 {
            s.save_item(None, "Match", &format!("body {n}")).unwrap();
        }
        s.capture("Match history", "Browser", "", false).unwrap();
        let notes = Query {
            group_id: 1,
            search: "MATCH".into(),
            ..Default::default()
        };
        assert_eq!(s.query(&notes).unwrap().len(), 60);
        assert_eq!(s.matching_item_ids(&notes).unwrap().len(), 215);
        let all = Query {
            group_id: -1,
            search: "MATCH".into(),
            limit: 500,
            ..Default::default()
        };
        assert_eq!(s.query(&all).unwrap().len(), 200);
        assert_eq!(s.matching_item_ids(&all).unwrap().len(), 216);
        assert!(s
            .matching_item_ids(&Query {
                group_id: -2,
                ..all
            })
            .unwrap()
            .is_empty());
    }

    #[test]
    fn combine_orders_contents_preserves_originals_and_checks_size() {
        let mut s = store();
        s.create_group("Work").unwrap();
        let folder = s.groups().unwrap().last().unwrap().id;
        let first = s.save_item(None, "A", "first").unwrap();
        let second = s.save_item(None, "B", "second").unwrap();
        s.move_item(first, folder).unwrap();
        s.move_item(second, folder).unwrap();
        s.db.execute("UPDATE items SET created_at=10 WHERE id=?1", [first])
            .unwrap();
        s.db.execute("UPDATE items SET created_at=20 WHERE id=?1", [second])
            .unwrap();
        let selected = s.selected_items(&[second, first, second]).unwrap();
        assert_eq!(
            selected.iter().map(|i| i.item.id).collect::<Vec<_>>(),
            vec![first, second]
        );
        assert_eq!(joined_content(&selected), "first\n\n---\n\nsecond");
        let (combined, originals) = s.combine_items(&[second, first]).unwrap();
        assert_eq!(originals.len(), 2);
        let new_item = s.get(combined).unwrap();
        assert_eq!(new_item.group_id, folder);
        assert_eq!(new_item.origin, "manual");
        assert_eq!(new_item.title, "");
        assert_eq!(new_item.content, joined_content(&selected));
        assert_eq!(s.get(first).unwrap().content, "first");
        assert_eq!(s.get(second).unwrap().content, "second");
        s.move_item(second, 1).unwrap();
        let mixed = s.combine_items(&[first, second]).unwrap().0;
        assert_eq!(s.get(mixed).unwrap().group_id, 1);
        s.save_item(Some(first), "", &"x".repeat(MAX_CONTENT / 2))
            .unwrap();
        s.save_item(Some(second), "", &"y".repeat(MAX_CONTENT / 2))
            .unwrap();
        assert!(s.combine_items(&[first, second]).is_err());
    }

    #[test]
    fn selected_mutations_reject_stale_or_protected_items_atomically() {
        let mut s = store();
        let a = s.save_item(None, "", "a").unwrap();
        let b = s.save_item(None, "", "b").unwrap();
        s.create_group("Target").unwrap();
        let target = s.groups().unwrap().last().unwrap().id;
        let selected = s.selected_items(&[a, b]).unwrap();
        assert!(s.delete_selected_items(&selected, &[b]).is_err());
        assert!(s.move_selected_items(&selected, 0).is_err());
        assert_eq!(s.get(a).unwrap().group_id, 1);
        s.save_item(Some(b), "", "edited").unwrap();
        assert!(s.delete_selected_items(&selected, &[]).is_err());
        assert!(s.move_selected_items(&selected, target).is_err());
        assert_eq!(s.get(a).unwrap().group_id, 1);
        assert_eq!(s.get(b).unwrap().content, "edited");
        let current = s.selected_items(&[a, b]).unwrap();
        s.move_selected_items(&current, target).unwrap();
        assert_eq!(s.get(a).unwrap().group_id, target);
        assert_eq!(s.get(b).unwrap().group_id, target);
        let moved = s.selected_items(&[a, b]).unwrap();
        s.delete_selected_items(&moved, &[]).unwrap();
        assert!(s.get(a).is_err());
        assert!(s.get(b).is_err());
    }
    #[test]
    fn capture_privacy_dedup_and_literal_search() {
        let mut s = store();
        assert!(!s.capture("secret", "KeePassXC", "", false).unwrap());
        assert!(!s.capture("secret", "Browser", "", true).unwrap());
        assert!(!s
            .capture(&"x".repeat(MAX_CONTENT + 1), "", "", false)
            .unwrap());
        s.capture("100%_hello", "Editor", "editor", false).unwrap();
        s.capture("100%_hello", "Editor", "editor", false).unwrap();
        s.capture("100xxhello", "Editor", "editor", false).unwrap();
        let q = Query {
            search: "%_".into(),
            ..Default::default()
        };
        assert_eq!(s.query(&q).unwrap().len(), 1);
        assert_eq!(s.query(&Query::default()).unwrap().len(), 2);
        s.capture("Привет, мир", "Editor", "", false).unwrap();
        assert_eq!(
            s.query(&Query {
                search: "ПРИВЕТ".into(),
                ..Default::default()
            })
            .unwrap()
            .len(),
            1
        );

        // Rich capture conversion
        let rich_html = "<h3>GnomeClipNotes</h3><p>See <a href=\"https://github.com\">Repo</a></p>";
        let plain = "GnomeClipNotes\nSee Repo";
        s.capture_rich(plain, Some(rich_html), "Browser", "browser", false)
            .unwrap();
        let items = s.query(&Query::default()).unwrap();
        let latest = &items[0];
        assert!(latest.content.contains("### GnomeClipNotes"));
        assert!(latest.content.contains("[Repo](https://github.com)"));
    }

    #[test]
    fn sources_disappear_only_after_last_item_and_prune() {
        let mut s = store();
        s.capture("first", "Shared app", "first", false).unwrap();
        s.capture("second", "Shared app", "second", false).unwrap();
        assert_eq!(s.sources().unwrap(), vec!["Shared app"]);

        let first = s
            .query(&Query {
                search: "first".into(),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        let second = s
            .query(&Query {
                search: "second".into(),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        s.delete(first).unwrap();
        assert_eq!(s.sources().unwrap(), vec!["Shared app"]);
        s.delete(second).unwrap();
        assert!(s.sources().unwrap().is_empty());

        s.capture("expires", "History app", "history", false)
            .unwrap();
        s.capture("notes", "Notes app", "notes", false).unwrap();
        s.capture("custom", "Custom app", "custom", false).unwrap();
        let notes = s
            .query(&Query {
                search: "notes".into(),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        let custom = s
            .query(&Query {
                search: "custom".into(),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        s.move_item(notes, 1).unwrap();
        s.create_group("Custom folder").unwrap();
        let custom_group = s.groups().unwrap().last().unwrap().id;
        s.move_item(custom, custom_group).unwrap();

        s.settings.retention_days = 1;
        s.db.execute("UPDATE items SET copied_at=0", []).unwrap();
        assert_eq!(s.prune().unwrap(), 1);
        assert_eq!(s.sources().unwrap(), vec!["Custom app", "Notes app"]);
    }

    #[test]
    fn notes_survive_retention_and_folder_deletion() {
        let mut s = store();
        let note = s.save_item(None, "Note", "Keep me").unwrap();
        s.capture("Expire me", "", "", false).unwrap();
        s.create_group("Pinned").unwrap();
        let pinned_group = s.groups().unwrap().last().unwrap().id;
        s.capture("Keep pinned capture", "", "", false).unwrap();
        let pinned = s
            .query(&Query {
                search: "Keep pinned capture".into(),
                ..Default::default()
            })
            .unwrap()[0]
            .id;
        s.move_item(pinned, pinned_group).unwrap();
        let custom_note = s
            .save_item(None, "Custom note", "Keep in my folder")
            .unwrap();
        s.move_item(custom_note, pinned_group).unwrap();
        s.db.execute("UPDATE items SET copied_at=0", []).unwrap();
        assert_eq!(s.expiry_count(1).unwrap(), 1);
        assert_eq!(s.prune().unwrap(), 1);
        assert!(s.get(pinned).is_ok());
        assert!(s.get(custom_note).is_ok());
        s.capture("Keep forever", "", "", false).unwrap();
        s.db.execute("UPDATE items SET copied_at=0", []).unwrap();
        s.settings.retention_days = 0;
        assert_eq!(s.expiry_count(0).unwrap(), 0);
        assert_eq!(s.prune().unwrap(), 0);
        assert_eq!(s.get(note).unwrap().content, "Keep me");
        s.create_group("Work").unwrap();
        let group = s.groups().unwrap().last().unwrap().id;
        s.move_item(note, group).unwrap();
        s.delete_group(group).unwrap();
        assert_eq!(s.get(note).unwrap().group_id, 1);
        assert!(s.delete_group(1).is_err());
    }
    #[test]
    fn create_group_for_item_is_atomic() {
        let mut s = store();
        let id = s.save_item(None, "Note", "Keep me").unwrap();
        s.create_group_for_item(id, "  New folder  ").unwrap();
        let group = s.groups().unwrap().last().unwrap().clone();
        assert_eq!(group.name, "New folder");
        let position: i64 =
            s.db.query_row("SELECT position FROM groups WHERE id=?1", [group.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(position, 2);
        assert_eq!(s.get(id).unwrap().group_id, group.id);

        for (missing_id, name) in [(id + 100, "Missing"), (id, " "), (id, "New folder")] {
            assert!(s.create_group_for_item(missing_id, name).is_err());
        }
        s.db.execute_batch("CREATE TRIGGER reject_move BEFORE UPDATE OF group_id ON items BEGIN SELECT RAISE(ABORT, 'move failed'); END;").unwrap();
        assert!(s.create_group_for_item(id, "Move fails").is_err());
        assert_eq!(s.groups().unwrap().len(), 3);
        assert_eq!(s.get(id).unwrap().group_id, group.id);
    }
    #[test]
    fn migration_and_edit_metadata() {
        let mut s = store();
        s.migrate().unwrap();
        let id = s.save_item(None, "", "https://example.org").unwrap();
        assert_eq!(s.get(id).unwrap().kind, "link");
        s.save_item(Some(id), "Example", "plain text").unwrap();
        let item = s.get(id).unwrap();
        assert_eq!(item.origin, "manual");
        assert_eq!(item.kind, "text");
        s.delete(id).unwrap();
        assert!(s.save_item(Some(id), "Lost item", "Unsaved text").is_err());
        s.db.execute_batch("PRAGMA user_version=999").unwrap();
        assert!(s.migrate().is_err());
    }

    #[test]
    fn migrate_v1_preserves_data_creates_revisions_and_is_idempotent() {
        let mut s = Store {
            db: Connection::open_in_memory().unwrap(),
            settings: Settings::default(),
            config_path: PathBuf::new(),
        };
        s.db.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE groups(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, position INTEGER NOT NULL);
             INSERT INTO groups VALUES(0,'History',0),(1,'Notes',1),(2,'Archive',2);
             CREATE TABLE items(id INTEGER PRIMARY KEY, title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
             kind TEXT NOT NULL CHECK(kind IN ('text','link')), origin TEXT NOT NULL CHECK(origin IN ('clipboard','manual')),
             source TEXT NOT NULL DEFAULT '', source_id TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL, copied_at INTEGER NOT NULL, group_id INTEGER NOT NULL DEFAULT 0 REFERENCES groups(id));
             INSERT INTO items VALUES(42,'Old title','Old content','text','manual','test','v1',10,11,12,2);
             PRAGMA user_version=1;",
        )
        .unwrap();

        s.migrate().unwrap();
        assert_eq!(s.get(42).unwrap().content, "Old content");
        let first_revision: Vec<u8> =
            s.db.query_row(
                "SELECT token FROM item_export_revisions WHERE item_id=42",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(first_revision.len(), 16);
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM group_export_revisions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            3
        );

        s.migrate().unwrap();
        let second_revision: Vec<u8> =
            s.db.query_row(
                "SELECT token FROM item_export_revisions WHERE item_id=42",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(first_revision, second_revision);
        assert_eq!(s.get(42).unwrap().content, "Old content");
        assert_eq!(s.get(42).unwrap().pinned_at, 0);
        assert_eq!(
            s.db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            4
        );
    }

    #[test]
    fn pinning_orders_within_folder_filters_and_clears_on_move() {
        let mut s = store();
        s.capture("history clip", "Browser", "", false).unwrap();
        let history_id = s.query(&Query::default()).unwrap()[0].id;
        assert!(s.set_pinned(history_id, true).is_err());

        let first = s.save_item(None, "First", "note 1").unwrap();
        let second = s.save_item(None, "Second", "note 2").unwrap();
        let third = s.save_item(None, "Third", "note 3").unwrap();
        s.db.execute("UPDATE items SET copied_at=10 WHERE id=?1", [first])
            .unwrap();
        s.db.execute("UPDATE items SET copied_at=20 WHERE id=?1", [second])
            .unwrap();
        s.db.execute("UPDATE items SET copied_at=30 WHERE id=?1", [third])
            .unwrap();

        s.set_pinned(first, true).unwrap();
        s.db.execute("UPDATE items SET pinned_at=100 WHERE id=?1", [first])
            .unwrap();
        s.set_pinned(second, true).unwrap();
        s.db.execute("UPDATE items SET pinned_at=200 WHERE id=?1", [second])
            .unwrap();

        let notes_q = Query {
            group_id: 1,
            ..Default::default()
        };
        let notes_ids: Vec<i64> = s
            .query(&notes_q)
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(notes_ids, vec![second, first, third]);
        assert_eq!(s.matching_item_ids(&notes_q).unwrap(), notes_ids);

        // Re-pinning updates pinned_at and moves first to the top.
        s.set_pinned(first, false).unwrap();
        assert_eq!(s.get(first).unwrap().pinned_at, 0);
        s.set_pinned(first, true).unwrap();
        assert!(s.get(first).unwrap().pinned_at > 200);
        let repinned_ids: Vec<i64> = s
            .query(&notes_q)
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(repinned_ids, vec![first, second, third]);

        // All Items preserves chronological order (copied_at DESC, id DESC).
        let all_ids: Vec<i64> = s
            .query(&Query {
                group_id: -1,
                ..Default::default()
            })
            .unwrap()
            .into_iter()
            .filter(|i| i.group_id == 1)
            .map(|i| i.id)
            .collect();
        assert_eq!(all_ids, vec![third, second, first]);

        // Filter by pinned / unpinned.
        let only_pinned: Vec<i64> = s
            .query(&Query {
                group_id: 1,
                pinned: Some(true),
                ..Default::default()
            })
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(only_pinned, vec![first, second]);
        let only_unpinned: Vec<i64> = s
            .query(&Query {
                group_id: 1,
                pinned: Some(false),
                ..Default::default()
            })
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(only_unpinned, vec![third]);

        // Moving to another folder clears pin; moving to the same folder keeps it.
        s.move_item(first, 1).unwrap();
        assert!(s.get(first).unwrap().pinned_at > 0);
        s.create_group("Work").unwrap();
        let work_id = s.groups().unwrap().last().unwrap().id;
        s.move_item(first, work_id).unwrap();
        assert_eq!(s.get(first).unwrap().pinned_at, 0);

        // Creating a folder for a pinned item clears its pin.
        s.create_group_for_item(second, "Archive").unwrap();
        assert_eq!(s.get(second).unwrap().pinned_at, 0);

        // Deleting a folder moves items to Notes and clears pins.
        s.set_pinned(first, true).unwrap();
        assert!(s.get(first).unwrap().pinned_at > 0);
        s.delete_group(work_id).unwrap();
        assert_eq!(s.get(first).unwrap().group_id, 1);
        assert_eq!(s.get(first).unwrap().pinned_at, 0);
    }

    #[test]
    fn consistent_backup_preserves_notes_and_refuses_overwrite() {
        let mut s = store();
        let id = s
            .save_item(None, "Backup fixture", "Keep this note")
            .unwrap();
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("gcn-backup-test-{}-{unique}", std::process::id()));
        private_dir(&dir).unwrap();
        let path = dir.join("snapshot.db");
        s.backup(&path).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let snapshot = Connection::open(&path).unwrap();
        assert_eq!(
            snapshot
                .query_row("SELECT content FROM items WHERE id=?1", [id], |r| r
                    .get::<_, String>(0))
                .unwrap(),
            "Keep this note"
        );
        assert_eq!(
            snapshot
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        assert!(s.backup(&path).is_err());
        drop(snapshot);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn bridge_folders_and_items_order_and_revisions() {
        let mut s = store();
        s.capture("History clip", "App", "", false).unwrap();
        let first = s.save_item(None, "First", "First body").unwrap();
        let second = s.save_item(None, "Second", "Second body").unwrap();
        s.set_pinned(first, true).unwrap();
        s.create_group("Projects").unwrap();

        let without_history = s.bridge_list_folders(false).unwrap();
        assert_eq!(without_history.len(), 2);
        assert_eq!(without_history[0].id, 1);
        assert_eq!(without_history[0].name, "Notes");
        assert_eq!(without_history[0].item_count, 2);
        assert_eq!(without_history[1].name, "Projects");
        assert_eq!(without_history[1].item_count, 0);

        let with_history = s.bridge_list_folders(true).unwrap();
        assert_eq!(with_history.len(), 3);
        assert_eq!(with_history[0].id, 0);
        assert_eq!(with_history[0].item_count, 1);

        assert!(matches!(
            s.bridge_list_items(999, None, None),
            Err(BridgeError::NotFound(_))
        ));
        let items = s.bridge_list_items(1, None, None).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(s.bridge_list_items(1, Some(1), Some(0)).unwrap().len(), 1);
        assert_eq!(
            s.bridge_list_items(1, Some(1), Some(1)).unwrap()[0].id,
            second
        );
        assert_eq!(items[0].id, first);
        assert!(items[0].pinned_at > 0);
        assert_eq!(items[1].id, second);
        assert_eq!(items[1].pinned_at, 0);
        assert_eq!(items[0].revision.len(), 32);
        assert!(items[0]
            .revision
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

        let read = s.bridge_read_item(first).unwrap();
        assert_eq!(read.content, "First body");
        assert_eq!(read.pinned_at, items[0].pinned_at);
        assert_eq!(read.revision, items[0].revision);
        assert!(matches!(
            s.bridge_read_item(9999),
            Err(BridgeError::NotFound(_))
        ));
    }

    #[test]
    fn bridge_save_item_validates_conflicts_history_and_updates_revision() {
        let mut s = store();
        s.capture("History clip", "App", "", false).unwrap();
        let history_id = s.bridge_list_items(0, None, None).unwrap()[0].id;
        let note_id = s.save_item(None, "Original", "Initial body").unwrap();
        let initial = s.bridge_read_item(note_id).unwrap();

        let too_large = "a".repeat(MAX_CONTENT + 1);
        assert_eq!(
            s.bridge_save_item(note_id, &too_large, &initial.revision, None),
            Err(BridgeError::ContentTooLarge {
                max_bytes: MAX_CONTENT,
                actual_bytes: MAX_CONTENT + 1,
            })
        );
        assert!(matches!(
            s.bridge_save_item(note_id, "   \n\t ", &initial.revision, None),
            Err(BridgeError::InvalidContent(_))
        ));
        assert!(matches!(
            s.bridge_save_item(note_id, "bad\0text", &initial.revision, None),
            Err(BridgeError::InvalidContent(_))
        ));
        assert!(matches!(
            s.bridge_save_item(9999, "valid", &initial.revision, None),
            Err(BridgeError::NotFound(_))
        ));
        let history_rev = s.bridge_read_item(history_id).unwrap().revision;
        assert!(matches!(
            s.bridge_save_item(history_id, "edited", &history_rev, None),
            Err(BridgeError::Forbidden(_))
        ));
        assert_eq!(
            s.bridge_save_item(note_id, "edited", "00000000000000000000000000000000", None),
            Err(BridgeError::Conflict {
                current_revision: initial.revision.clone(),
                title: "Original".to_string(),
                content: "Initial body".to_string(),
                updated_at: initial.updated_at,
            })
        );

        let saved = s
            .bridge_save_item(note_id, "https://example.com", &initial.revision, None)
            .unwrap();
        assert_ne!(saved.revision, initial.revision);
        assert_eq!(saved.revision.len(), 32);
        let updated = s.bridge_read_item(note_id).unwrap();
        assert_eq!(updated.title, "Original");
        assert_eq!(updated.content, "https://example.com");
        assert_eq!(updated.revision, saved.revision);
        assert_eq!(s.get(note_id).unwrap().kind, "link");

        // Stale revision after save must conflict
        assert!(matches!(
            s.bridge_save_item(note_id, "again", &initial.revision, Some("Renamed")),
            Err(BridgeError::Conflict { .. })
        ));
        let saved2 = s
            .bridge_save_item(note_id, "Plain text", &saved.revision, Some("Renamed"))
            .unwrap();
        assert_ne!(saved2.revision, saved.revision);
        assert_eq!(s.bridge_read_item(note_id).unwrap().title, "Renamed");
        assert_eq!(s.get(note_id).unwrap().kind, "text");
    }

    #[test]
    fn bridge_read_item_details_respects_feature_switches_and_counts() {
        let dir = std::env::temp_dir().join(format!(
            "gcn-bridge-details-{}-{}",
            std::process::id(),
            now()
        ));
        fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join("settings.json");

        let mut s = store();
        s.config_path = config_path.clone();
        s.capture(
            "First line\nПривет мир",
            "Firefox",
            "firefox.desktop",
            false,
        )
        .unwrap();
        let id = s.query(&Query::default()).unwrap()[0].id;
        s.create_group("Research").unwrap();
        let folder_id = s.groups().unwrap().last().unwrap().id;
        s.move_item(id, folder_id).unwrap();
        s.save_item(Some(id), "Unicode note", "First line\nПривет мир")
            .unwrap();
        s.set_pinned(id, true).unwrap();
        let cat = s.create_category("Work").unwrap();
        let sub = s.create_subcategory(cat, "API").unwrap();
        s.set_item_classification(
            id,
            &ItemClassification {
                category_id: Some(cat),
                subcategory_id: Some(sub),
                comment: "Check edge cases".into(),
            },
        )
        .unwrap();

        // 1. Both disabled by default
        let d0 = s.bridge_read_item_details(id).unwrap();
        assert_eq!(d0.folder_id, folder_id);
        assert_eq!(d0.folder_name, "Research");
        assert_eq!(d0.title, "Unicode note");
        assert_eq!(d0.kind, "text");
        assert_eq!(d0.origin, "clipboard");
        assert_eq!(d0.source, "Firefox");
        assert_eq!(d0.source_id, "firefox.desktop");
        assert!(d0.pinned_at > 0);
        assert_eq!(d0.char_count, "First line\nПривет мир".chars().count());
        assert_eq!(d0.word_count, 4);
        assert_eq!(d0.category_name, None);
        assert_eq!(d0.subcategory_name, None);
        assert_eq!(d0.comment, None);

        // 2. Classification enabled, comments disabled
        s.settings.classification_enabled = true;
        s.settings.comments_enabled = false;
        let d1 = s.bridge_read_item_details(id).unwrap();
        assert_eq!(d1.category_name.as_deref(), Some("Work"));
        assert_eq!(d1.subcategory_name.as_deref(), Some("API"));
        assert_eq!(d1.comment, None);

        // 3. Classification disabled, comments enabled
        s.settings.classification_enabled = false;
        s.settings.comments_enabled = true;
        let d2 = s.bridge_read_item_details(id).unwrap();
        assert_eq!(d2.category_name, None);
        assert_eq!(d2.subcategory_name, None);
        assert_eq!(d2.comment.as_deref(), Some("Check edge cases"));

        // 4. Both enabled via on-disk settings.json (simulates live toggle in running app)
        s.settings.classification_enabled = false;
        s.settings.comments_enabled = false;
        let disk_settings = Settings {
            classification_enabled: true,
            comments_enabled: true,
            ..Settings::default()
        };
        fs::write(&config_path, serde_json::to_vec(&disk_settings).unwrap()).unwrap();
        let d3 = s.bridge_read_item_details(id).unwrap();
        assert_eq!(d3.category_name.as_deref(), Some("Work"));
        assert_eq!(d3.subcategory_name.as_deref(), Some("API"));
        assert_eq!(d3.comment.as_deref(), Some("Check edge cases"));

        assert!(matches!(
            s.bridge_read_item_details(9999),
            Err(BridgeError::NotFound(_))
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bridge_create_rename_move_search_and_filters() {
        let mut s = store();
        s.capture("History secret clip кириллица", "Terminal", "kitty", false)
            .unwrap();
        let history_id = s.bridge_list_items(0, None, None).unwrap()[0].id;
        s.create_group("Work").unwrap();
        let work_id = s
            .groups()
            .unwrap()
            .into_iter()
            .find(|g| g.id > 1)
            .unwrap()
            .id;

        // Create always goes into Notes (group_id = 1) and validates content/title
        assert!(matches!(
            s.bridge_create_item(Some("Empty"), "   \n "),
            Err(BridgeError::InvalidContent(_))
        ));
        assert!(matches!(
            s.bridge_create_item(Some("bad\0title"), "Body"),
            Err(BridgeError::InvalidContent(_))
        ));
        let created = s
            .bridge_create_item(
                Some("  План релиза  "),
                "Первый абзац.\nЗдесь важное слово Кириллица внутри большого текста.\nКонец.",
            )
            .unwrap();
        assert_eq!(created.folder_id, 1);
        assert_eq!(created.title, "План релиза");
        assert_eq!(created.revision.len(), 32);

        let link_note = s
            .bridge_create_item(Some("Docs"), "https://example.org/docs")
            .unwrap();
        s.set_pinned(created.id, true).unwrap();
        let pinned_item = s.bridge_read_item(created.id).unwrap();
        assert!(pinned_item.pinned_at > 0);

        // Rename item (supports expected_revision & clearing title; blocks History)
        assert!(matches!(
            s.bridge_rename_item(history_id, "Nope", None),
            Err(BridgeError::Forbidden(_))
        ));
        assert!(matches!(
            s.bridge_rename_item(created.id, "Conflict", Some("0000")),
            Err(BridgeError::Conflict { .. })
        ));
        let renamed = s
            .bridge_rename_item(created.id, "  Новый план  ", Some(&pinned_item.revision))
            .unwrap();
        assert_eq!(renamed.title, "Новый план");
        assert_ne!(renamed.revision, pinned_item.revision);
        let cleared = s.bridge_rename_item(link_note.id, "   ", None).unwrap();
        assert_eq!(cleared.title, "");

        // Move item (clears pin on folder switch; blocks History in both directions)
        assert!(matches!(
            s.bridge_move_item(created.id, 0, None),
            Err(BridgeError::Forbidden(_))
        ));
        assert!(matches!(
            s.bridge_move_item(history_id, 1, None),
            Err(BridgeError::Forbidden(_))
        ));
        assert!(matches!(
            s.bridge_move_item(created.id, 9999, None),
            Err(BridgeError::NotFound(_))
        ));
        assert!(matches!(
            s.bridge_move_item(created.id, work_id, Some(&pinned_item.revision)),
            Err(BridgeError::Conflict { .. })
        ));
        let moved = s
            .bridge_move_item(created.id, work_id, Some(&renamed.revision))
            .unwrap();
        assert_eq!(moved.folder_id, work_id);
        assert_eq!(moved.pinned_at, 0);
        assert_ne!(moved.revision, renamed.revision);

        // Search excludes History by default, finds Cyrillic case-insensitively, builds snippet
        let notes_hits = s
            .bridge_search_items(&BridgeSearchParams {
                query: "КИРИЛЛИЦА".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(notes_hits.len(), 1);
        assert_eq!(notes_hits[0].id, created.id);
        assert_eq!(notes_hits[0].folder_name, "Work");
        assert!(notes_hits[0].snippet.contains("Кириллица"));

        let all_hits = s
            .bridge_search_items(&BridgeSearchParams {
                query: "кириллица".into(),
                include_history: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(all_hits.len(), 2);

        let link_hits = s
            .bridge_search_items(&BridgeSearchParams {
                kind: "link".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(link_hits.len(), 1);
        assert_eq!(link_hits[0].id, link_note.id);

        // Filters & classification gating
        let cat = s.create_category("Product").unwrap();
        s.set_item_classification(
            created.id,
            &ItemClassification {
                category_id: Some(cat),
                subcategory_id: None,
                comment: "SecretNote".into(),
            },
        )
        .unwrap();

        let f_off = s.bridge_list_filters().unwrap();
        assert!(!f_off.classification_enabled);
        assert!(f_off.categories.is_empty());
        assert_eq!(f_off.sources, vec!["Terminal".to_string()]);
        assert!(s
            .bridge_search_items(&BridgeSearchParams {
                category_id: Some(cat),
                comment: "secretnote".into(),
                ..Default::default()
            })
            .unwrap()
            .iter()
            .any(|i| i.id == link_note.id));

        s.settings.classification_enabled = true;
        s.settings.comments_enabled = true;
        let f_on = s.bridge_list_filters().unwrap();
        assert!(f_on.classification_enabled);
        assert_eq!(f_on.categories.len(), 1);
        assert_eq!(f_on.categories[0].name, "Product");
        let cat_hits = s
            .bridge_search_items(&BridgeSearchParams {
                category_id: Some(cat),
                comment: "secretnote".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(cat_hits.len(), 1);
        assert_eq!(cat_hits[0].id, created.id);
    }
}
