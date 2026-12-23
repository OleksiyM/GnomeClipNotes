use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const DEFAULT_BRIDGE_BINARY: &str = "gnome-clip-notes";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionMode {
    #[default]
    Local,
    Ssh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewMode {
    #[default]
    Native,
    WebKit,
}

impl PreviewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            PreviewMode::Native => "native",
            PreviewMode::WebKit => "webkit",
        }
    }

    pub fn from_action_value(value: &str) -> Self {
        match value {
            "webkit" => PreviewMode::WebKit,
            _ => PreviewMode::Native,
        }
    }
}

fn default_show_tray_icon() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientConfig {
    pub mode: ConnectionMode,
    pub bridge_path: String,
    pub ssh_host: String,
    pub remote_bridge_path: String,
    pub preview_mode: PreviewMode,
    #[serde(default = "default_show_tray_icon")]
    pub show_tray_icon: bool,
    #[serde(default)]
    pub launch_at_login: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            mode: ConnectionMode::Local,
            bridge_path: DEFAULT_BRIDGE_BINARY.to_string(),
            ssh_host: String::new(),
            remote_bridge_path: DEFAULT_BRIDGE_BINARY.to_string(),
            preview_mode: PreviewMode::Native,
            show_tray_icon: true,
            launch_at_login: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CliOverrides {
    pub mode: Option<ConnectionMode>,
    pub bridge_path: Option<String>,
    pub ssh_host: Option<String>,
    pub remote_bridge_path: Option<String>,
}

impl CliOverrides {
    pub fn has_connection_override(&self) -> bool {
        self.mode.is_some()
            || self.bridge_path.is_some()
            || self.ssh_host.is_some()
            || self.remote_bridge_path.is_some()
    }
}

fn xdg_config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            home.join(".config")
        })
}

pub fn config_path() -> PathBuf {
    xdg_config_home()
        .join("gnome-clip-notes")
        .join("companion.json")
}

pub fn autostart_path() -> PathBuf {
    xdg_config_home()
        .join("autostart")
        .join(format!("{}.desktop", gnome_clip_notes::COMPANION_APP_ID))
}

pub fn autostart_enabled_on_disk() -> bool {
    autostart_path().is_file()
}

fn resolve_autostart_exec() -> Result<PathBuf, String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate current executable: {e}"))?;
    let exe_str = exe.to_string_lossy();
    let candidate = if exe_str.contains("/target/") {
        let installed = std::env::var_os("GNOME_CLIP_NOTES_COMPANION_APP_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("gnome-clip-notes-companion"))
            .filter(|p| p.is_file())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|p| {
                        p.join("Applications/GnomeClipNotesCompanion/gnome-clip-notes-companion")
                    })
                    .filter(|p| p.is_file())
            });
        installed.unwrap_or(exe)
    } else {
        exe
    };
    let candidate_str = candidate
        .to_str()
        .ok_or_else(|| "Executable path is not valid UTF-8".to_string())?;
    if candidate_str.contains(['\n', '\r', '"']) {
        return Err("Executable path contains an unsupported character".to_string());
    }
    Ok(candidate)
}

fn render_autostart_desktop(exec_path: &Path, start_hidden: bool) -> String {
    let app_id = gnome_clip_notes::COMPANION_APP_ID;
    let exec_str = exec_path.to_string_lossy();
    let hidden_flag = if start_hidden { " --hidden" } else { "" };
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=GnomeClipNotes Companion\n\
         Comment=Lightweight local and SSH Markdown notes companion for GnomeClipNotes\n\
         Exec=\"{exec_str}\"{hidden_flag}\n\
         Icon={app_id}\n\
         Terminal=false\n\
         Categories=Utility;GTK;\n\
         StartupWMClass={app_id}\n\
         StartupNotify=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

pub fn sync_autostart(enabled: bool, start_hidden: bool) -> Result<(), String> {
    let path = autostart_path();
    let exec = if enabled {
        Some(resolve_autostart_exec()?)
    } else {
        None
    };
    sync_autostart_at(&path, exec.as_deref(), enabled, start_hidden)
}

fn sync_autostart_at(
    path: &Path,
    exec_path: Option<&Path>,
    enabled: bool,
    start_hidden: bool,
) -> Result<(), String> {
    if !enabled {
        match fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(format!("Cannot remove autostart entry: {err}")),
        }
    }

    let exec =
        exec_path.ok_or_else(|| "Missing executable path for autostart entry".to_string())?;
    let exec_str = exec
        .to_str()
        .ok_or_else(|| "Executable path is not valid UTF-8".to_string())?;
    if exec_str.contains(['\n', '\r', '"']) {
        return Err("Executable path contains an unsupported character".to_string());
    }

    if let Some(parent) = path.parent() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(parent)
            .map_err(|e| format!("Cannot create autostart directory: {e}"))?;
    }
    let tmp = path.with_extension("desktop.tmp");
    let contents = render_autostart_desktop(exec, start_hidden);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("Cannot write temporary autostart entry: {e}"))?;
    file.write_all(contents.as_bytes())
        .map_err(|e| format!("Cannot write autostart entry: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("Cannot sync autostart entry: {e}"))?;
    drop(file);
    fs::rename(&tmp, path).map_err(|e| format!("Cannot replace autostart entry: {e}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(())
}

fn legacy_config_path() -> PathBuf {
    config_path().with_file_name("client.json")
}

impl ClientConfig {
    pub fn load() -> Self {
        let primary = config_path();
        if primary.exists() {
            return Self::load_from(&primary);
        }
        let legacy = legacy_config_path();
        if legacy.exists() {
            return Self::load_from(&legacy);
        }
        Self::default()
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
                .map_err(|e| format!("Cannot create config directory: {e}"))?;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("Cannot serialize client config: {e}"))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("Cannot write temporary client config: {e}"))?;
        file.write_all(&data)
            .map_err(|e| format!("Cannot write client config: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("Cannot sync client config: {e}"))?;
        drop(file);
        fs::rename(&tmp, path).map_err(|e| format!("Cannot replace client config: {e}"))?;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    pub fn with_overrides(&self, overrides: &CliOverrides) -> Self {
        let mut next = self.clone();
        if let Some(mode) = overrides.mode {
            next.mode = mode;
        }
        if let Some(ref bridge_path) = overrides.bridge_path {
            next.bridge_path = bridge_path.clone();
        }
        if let Some(ref ssh_host) = overrides.ssh_host {
            next.ssh_host = ssh_host.clone();
        }
        if let Some(ref remote_bridge_path) = overrides.remote_bridge_path {
            next.remote_bridge_path = remote_bridge_path.clone();
        }
        next
    }

    pub fn connection_summary(&self) -> String {
        match self.mode {
            ConnectionMode::Local => "Local".to_string(),
            ConnectionMode::Ssh => {
                let host = self.ssh_host.trim();
                if host.is_empty() {
                    "SSH".to_string()
                } else {
                    format!("SSH: {host}")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "gcn-client-config-test-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_local_and_native_preview() {
        let cfg = ClientConfig::default();
        assert_eq!(cfg.mode, ConnectionMode::Local);
        assert_eq!(cfg.bridge_path, "gnome-clip-notes");
        assert_eq!(cfg.remote_bridge_path, "gnome-clip-notes");
        assert_eq!(cfg.ssh_host, "");
        assert_eq!(cfg.preview_mode, PreviewMode::Native);
        assert!(cfg.show_tray_icon);
        assert!(!cfg.launch_at_login);
    }

    #[test]
    fn legacy_config_defaults_tray_on_and_autostart_off() {
        let dir = temp_dir("legacy");
        let path = dir.join("companion.json");
        fs::write(
            &path,
            r#"{"mode":"ssh","ssh_host":"user@dell","preview_mode":"webkit"}"#,
        )
        .unwrap();
        let loaded = ClientConfig::load_from(&path);
        assert_eq!(loaded.mode, ConnectionMode::Ssh);
        assert_eq!(loaded.ssh_host, "user@dell");
        assert_eq!(loaded.preview_mode, PreviewMode::WebKit);
        assert!(loaded.show_tray_icon);
        assert!(!loaded.launch_at_login);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrips_config_with_private_permissions() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("gnome-clip-notes").join("client.json");
        let cfg = ClientConfig {
            mode: ConnectionMode::Ssh,
            bridge_path: "/opt/bin/gcn".into(),
            ssh_host: "user@dell".into(),
            remote_bridge_path: "~/Applications/GnomeClipNotes/gnome-clip-notes".into(),
            preview_mode: PreviewMode::WebKit,
            show_tray_icon: false,
            launch_at_login: true,
        };
        cfg.save_to(&path).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        let loaded = ClientConfig::load_from(&path);
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_autostart_creates_updates_and_removes_desktop_file() {
        let dir = temp_dir("autostart");
        let desktop = dir
            .join("autostart")
            .join("io.github.OleksiyM.GnomeClipNotes.Companion.desktop");
        let exec = PathBuf::from(
            "/home/user/Applications/GnomeClipNotesCompanion/gnome-clip-notes-companion",
        );

        sync_autostart_at(&desktop, Some(&exec), true, true).unwrap();
        let hidden_content = fs::read_to_string(&desktop).unwrap();
        assert!(hidden_content.contains(&format!("Exec=\"{}\" --hidden", exec.display())));
        assert!(hidden_content.contains("X-GNOME-Autostart-enabled=true"));
        assert!(hidden_content.contains("Icon=io.github.OleksiyM.GnomeClipNotes.Companion"));
        assert_eq!(
            fs::metadata(&desktop).unwrap().permissions().mode() & 0o777,
            0o600
        );

        sync_autostart_at(&desktop, Some(&exec), true, false).unwrap();
        let visible_content = fs::read_to_string(&desktop).unwrap();
        assert!(visible_content.contains(&format!("Exec=\"{}\"\n", exec.display())));
        assert!(!visible_content.contains("--hidden"));

        sync_autostart_at(&desktop, None, false, false).unwrap();
        assert!(!desktop.exists());
        // Removing again when absent should succeed.
        sync_autostart_at(&desktop, None, false, false).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn applies_cli_overrides_without_mutating_base() {
        let base = ClientConfig::default();
        let overrides = CliOverrides {
            mode: Some(ConnectionMode::Ssh),
            ssh_host: Some("dell".into()),
            bridge_path: None,
            remote_bridge_path: Some("/usr/local/bin/gnome-clip-notes".into()),
        };
        assert!(overrides.has_connection_override());
        let effective = base.with_overrides(&overrides);
        assert_eq!(base.mode, ConnectionMode::Local);
        assert_eq!(effective.mode, ConnectionMode::Ssh);
        assert_eq!(effective.ssh_host, "dell");
        assert_eq!(
            effective.remote_bridge_path,
            "/usr/local/bin/gnome-clip-notes"
        );
        assert_eq!(effective.connection_summary(), "SSH: dell");
    }
}
