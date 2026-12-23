use crate::config::DEFAULT_BRIDGE_BINARY;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct PingResult {
    pub version: String,
    pub max_content: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub item_count: i64,
    pub position: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ItemSummary {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub updated_at: i64,
    pub created_at: i64,
    #[serde(default)]
    pub pinned_at: i64,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SearchItem {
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
    #[serde(default)]
    pub pinned_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ItemDetail {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub content: String,
    pub updated_at: i64,
    pub created_at: i64,
    #[serde(default)]
    pub pinned_at: i64,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ItemDetails {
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
    #[serde(default)]
    pub pinned_at: i64,
    pub char_count: usize,
    pub word_count: usize,
    pub category_name: Option<String>,
    pub subcategory_name: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Subcategory {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub children: Vec<Subcategory>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct FiltersResult {
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub classification_enabled: bool,
    #[serde(default)]
    pub comments_enabled: bool,
    #[serde(default)]
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SaveResult {
    pub id: i64,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct RenameResult {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct MoveResult {
    pub id: i64,
    pub folder_id: i64,
    #[serde(default)]
    pub pinned_at: i64,
    pub revision: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FoldersResponse {
    pub folders: Vec<Folder>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchResponse {
    pub items: Vec<SearchItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BridgeErrorInfo {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub details: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictDetails {
    pub current_revision: String,
    pub title: String,
    pub content: String,
    pub updated_at: i64,
}

impl BridgeErrorInfo {
    pub fn disconnected(message: impl Into<String>) -> Self {
        Self {
            code: "DISCONNECTED".to_string(),
            message: message.into(),
            details: Value::Object(Default::default()),
        }
    }

    pub fn protocol(message: impl Into<String>) -> Self {
        Self {
            code: "PROTOCOL_ERROR".to_string(),
            message: message.into(),
            details: Value::Object(Default::default()),
        }
    }

    pub fn conflict(&self) -> Option<ConflictDetails> {
        if self.code != "CONFLICT" {
            return None;
        }
        let obj = self.details.as_object()?;
        Some(ConflictDetails {
            current_revision: obj.get("current_revision")?.as_str()?.to_string(),
            title: obj
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            content: obj
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            updated_at: obj.get("updated_at").and_then(Value::as_i64).unwrap_or(0),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchParams {
    pub query: String,
    pub folder_id: Option<i64>,
    pub kind: String,
    pub source: String,
    pub since: i64,
    pub until: i64,
    pub pinned: Option<bool>,
    pub category_id: Option<i64>,
    pub subcategory_id: Option<i64>,
    pub comment: String,
    pub limit: i64,
    pub offset: i64,
}

impl SearchParams {
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("include_history".to_string(), Value::Bool(false));
        if !self.query.is_empty() {
            map.insert("query".to_string(), Value::String(self.query.clone()));
        }
        if let Some(folder_id) = self.folder_id {
            map.insert("folder_id".to_string(), Value::Number(folder_id.into()));
        }
        if !self.kind.is_empty() {
            map.insert("kind".to_string(), Value::String(self.kind.clone()));
        }
        if !self.source.is_empty() {
            map.insert("source".to_string(), Value::String(self.source.clone()));
        }
        if self.since > 0 {
            map.insert("since".to_string(), Value::Number(self.since.into()));
        }
        if self.until > 0 {
            map.insert("until".to_string(), Value::Number(self.until.into()));
        }
        if let Some(pinned) = self.pinned {
            map.insert("pinned".to_string(), Value::Bool(pinned));
        }
        if let Some(category_id) = self.category_id {
            map.insert("category_id".to_string(), Value::Number(category_id.into()));
        }
        if let Some(subcategory_id) = self.subcategory_id {
            map.insert(
                "subcategory_id".to_string(),
                Value::Number(subcategory_id.into()),
            );
        }
        if !self.comment.is_empty() {
            map.insert("comment".to_string(), Value::String(self.comment.clone()));
        }
        let limit = if self.limit <= 0 { 50 } else { self.limit };
        map.insert("limit".to_string(), json!(limit));
        map.insert("offset".to_string(), json!(self.offset.max(0)));
        Value::Object(map)
    }

    pub fn active_filter_count(&self) -> usize {
        usize::from(!self.kind.is_empty())
            + usize::from(!self.source.is_empty())
            + usize::from(self.since > 0 || self.until > 0)
            + usize::from(self.pinned.is_some())
            + usize::from(self.category_id.is_some() || self.subcategory_id.is_some())
            + usize::from(!self.comment.is_empty())
    }

    pub fn has_active_filters(&self) -> bool {
        self.active_filter_count() > 0
    }
}

pub fn expand_leading_tilde(input: &str, home: &Path) -> PathBuf {
    if input == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = input.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(input)
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    meta.is_file() && (meta.permissions().mode() & 0o111) != 0
}

pub fn resolve_local_bridge_path(raw: &str) -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join(DEFAULT_BRIDGE_BINARY)));
    let path_var = std::env::var_os("PATH")
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    resolve_local_bridge_path_with(
        raw,
        &home,
        sibling.as_deref(),
        &path_var,
        is_executable_file,
    )
}

pub fn resolve_local_bridge_path_with<F>(
    raw: &str,
    home: &Path,
    sibling_candidate: Option<&Path>,
    path_env: &str,
    is_exec: F,
) -> PathBuf
where
    F: Fn(&Path) -> bool,
{
    let trimmed = raw.trim();
    if !trimmed.is_empty() && trimmed != DEFAULT_BRIDGE_BINARY {
        return expand_leading_tilde(trimmed, home);
    }
    if let Some(sibling) = sibling_candidate {
        if is_exec(sibling) {
            return sibling.to_path_buf();
        }
    }
    for dir in std::env::split_paths(path_env) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(DEFAULT_BRIDGE_BINARY);
        if is_exec(&candidate) {
            return candidate;
        }
    }
    for candidate in [
        home.join("Applications/GnomeClipNotes")
            .join(DEFAULT_BRIDGE_BINARY),
        home.join(".local/bin").join(DEFAULT_BRIDGE_BINARY),
    ] {
        if is_exec(&candidate) {
            return candidate;
        }
    }
    PathBuf::from(DEFAULT_BRIDGE_BINARY)
}

pub fn validate_ssh_host(host: &str) -> Result<String, String> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err("SSH host is empty. Configure an SSH host such as user@host.".to_string());
    }
    if trimmed.starts_with('-') || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(
            "Invalid SSH host: cannot start with '-' or contain whitespace or control characters."
                .to_string(),
        );
    }
    Ok(trimmed.to_string())
}

pub fn quote_posix_shell_arg(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn build_remote_bridge_command(remote_path: &str) -> Result<String, String> {
    let raw = remote_path.trim();
    if raw.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err("Invalid remote bridge path: control characters are not allowed.".to_string());
    }

    let dbus_setup =
        "if [ -z \"$DBUS_SESSION_BUS_ADDRESS\" ] && [ -S \"/run/user/$(id -u)/bus\" ]; then \
         export DBUS_SESSION_BUS_ADDRESS=\"unix:path=/run/user/$(id -u)/bus\"; \
         fi";

    if raw.is_empty() || raw == DEFAULT_BRIDGE_BINARY {
        return Ok(format!(
            "{dbus_setup}; \
             if command -v gnome-clip-notes >/dev/null 2>&1; then exec gnome-clip-notes --bridge; \
             elif [ -x \"$HOME/Applications/GnomeClipNotes/gnome-clip-notes\" ]; then exec \"$HOME/Applications/GnomeClipNotes/gnome-clip-notes\" --bridge; \
             elif [ -x \"$HOME/.local/bin/gnome-clip-notes\" ]; then exec \"$HOME/.local/bin/gnome-clip-notes\" --bridge; \
             else echo \"gnome-clip-notes not found on remote host\" >&2; exit 127; fi"
        ));
    }

    if raw == "~" {
        return Err("Invalid remote bridge path: path must point to an executable file.".into());
    }

    let remote_exec = if let Some(rest) = raw.strip_prefix("~/") {
        format!("\"$HOME\"/{}", quote_posix_shell_arg(rest))
    } else {
        quote_posix_shell_arg(raw)
    };
    Ok(format!("{dbus_setup}; exec {remote_exec} --bridge"))
}

pub fn find_trash_folder(folders: &[Folder]) -> Option<&Folder> {
    folders
        .iter()
        .find(|f| f.id >= 2 && f.name.eq_ignore_ascii_case("trash"))
}

pub fn filter_global_trash(
    items: Vec<SearchItem>,
    selected_folder_id: Option<i64>,
) -> Vec<SearchItem> {
    if selected_folder_id.is_some() {
        return items;
    }
    items
        .into_iter()
        .filter(|item| !item.folder_name.eq_ignore_ascii_case("trash"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_local_bridge_prefers_sibling_then_path_then_standard_dirs() {
        let home = Path::new("/home/tester");
        let sibling = Path::new("/build/target/debug/gnome-clip-notes");
        let found = resolve_local_bridge_path_with(
            "gnome-clip-notes",
            home,
            Some(sibling),
            "/usr/bin",
            |p| p == sibling,
        );
        assert_eq!(found, sibling);

        let from_path =
            resolve_local_bridge_path_with("", home, Some(sibling), "/custom/bin:/usr/bin", |p| {
                p == Path::new("/custom/bin/gnome-clip-notes")
            });
        assert_eq!(from_path, PathBuf::from("/custom/bin/gnome-clip-notes"));

        let from_apps = resolve_local_bridge_path_with(
            "gnome-clip-notes",
            home,
            Some(sibling),
            "/usr/bin",
            |p| p == Path::new("/home/tester/Applications/GnomeClipNotes/gnome-clip-notes"),
        );
        assert_eq!(
            from_apps,
            PathBuf::from("/home/tester/Applications/GnomeClipNotes/gnome-clip-notes")
        );

        let explicit =
            resolve_local_bridge_path_with("~/bin/my-gcn", home, Some(sibling), "/usr/bin", |_| {
                false
            });
        assert_eq!(explicit, PathBuf::from("/home/tester/bin/my-gcn"));
    }

    #[test]
    fn validates_ssh_host_and_quotes_remote_command() {
        assert_eq!(validate_ssh_host(" user@dell ").unwrap(), "user@dell");
        assert!(validate_ssh_host("").is_err());
        assert!(validate_ssh_host("-oProxyCommand=bad").is_err());
        assert!(validate_ssh_host("host with space").is_err());
        assert!(validate_ssh_host("host\nline").is_err());

        assert_eq!(quote_posix_shell_arg("a'b"), "'a'\\''b'");

        let default_cmd = build_remote_bridge_command("gnome-clip-notes").unwrap();
        assert!(default_cmd.contains("DBUS_SESSION_BUS_ADDRESS"));
        assert!(default_cmd.contains("exec gnome-clip-notes --bridge"));

        let tilde_cmd = build_remote_bridge_command("~/my dir/gcn'x").unwrap();
        assert!(tilde_cmd.contains("exec \"$HOME\"/'my dir/gcn'\\''x' --bridge"));

        assert!(build_remote_bridge_command("~").is_err());
        assert!(build_remote_bridge_command("bad\npath").is_err());
    }

    #[test]
    fn trash_helpers_hide_trash_only_in_all_notes_scope() {
        let folders = vec![
            Folder {
                id: 1,
                name: "Notes".into(),
                item_count: 2,
                position: 1,
            },
            Folder {
                id: 2,
                name: "trash".into(),
                item_count: 1,
                position: 2,
            },
        ];
        assert_eq!(find_trash_folder(&folders).map(|f| f.id), Some(2));

        let make_item = |id: i64, folder_id: i64, folder_name: &str| SearchItem {
            id,
            folder_id,
            folder_name: folder_name.into(),
            title: format!("Item {id}"),
            snippet: String::new(),
            kind: "text".into(),
            origin: "manual".into(),
            source: String::new(),
            created_at: 1,
            updated_at: 1,
            copied_at: 1,
            pinned_at: 0,
        };
        let items = vec![
            make_item(1, 1, "Notes"),
            make_item(2, 2, "Trash"),
            make_item(3, 3, "Work"),
        ];

        let global = filter_global_trash(items.clone(), None);
        assert_eq!(global.iter().map(|i| i.id).collect::<Vec<_>>(), vec![1, 3]);

        let in_trash = filter_global_trash(items, Some(2));
        assert_eq!(in_trash.len(), 3);
    }

    #[test]
    fn parses_conflict_error_and_search_params() {
        let err: BridgeErrorInfo = serde_json::from_value(json!({
            "code": "CONFLICT",
            "message": "Item revision does not match expected_revision",
            "details": {
                "current_revision": "abcd",
                "title": "Server title",
                "content": "Server body",
                "updated_at": 12345
            }
        }))
        .unwrap();
        let conflict = err.conflict().unwrap();
        assert_eq!(conflict.current_revision, "abcd");
        assert_eq!(conflict.title, "Server title");
        assert_eq!(conflict.content, "Server body");
        assert_eq!(conflict.updated_at, 12345);

        let params = SearchParams {
            query: "rust".into(),
            folder_id: Some(1),
            kind: "link".into(),
            since: 1000,
            until: 2000,
            pinned: Some(true),
            limit: 50,
            offset: 0,
            ..Default::default()
        };
        assert!(params.has_active_filters());
        assert_eq!(params.active_filter_count(), 3);
        let json_params = params.to_json();
        assert_eq!(json_params["include_history"], false);
        assert_eq!(json_params["query"], "rust");
        assert_eq!(json_params["folder_id"], 1);
        assert_eq!(json_params["kind"], "link");
        assert_eq!(json_params["since"], 1000);
        assert_eq!(json_params["until"], 2000);
        assert_eq!(json_params["pinned"], true);

        let date_only = SearchParams {
            since: 1000,
            ..Default::default()
        };
        assert!(date_only.has_active_filters());
        assert_eq!(date_only.active_filter_count(), 1);
        assert_eq!(SearchParams::default().active_filter_count(), 0);
    }
}
