#[path = "../../preview_html.rs"]
mod document;
#[path = "../../preview_webkit.rs"]
mod web_preview;

mod config;
mod protocol;
mod transport;
mod tray;
mod ui;

use adw::prelude::*;
use config::{CliOverrides, ClientConfig, ConnectionMode};
use std::cell::RefCell;
use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::PathBuf;
use std::rc::Rc;

const DESKTOP_TEMPLATE: &str =
    include_str!("../../../data/io.github.OleksiyM.GnomeClipNotes.Companion.desktop.in");
const ICON_SVG: &str =
    include_str!("../../../data/io.github.OleksiyM.GnomeClipNotes.Companion.svg");

fn print_usage() {
    println!(
        "Usage: gnome-clip-notes-companion [OPTIONS]\n\n\
         A lightweight GTK4/libadwaita companion for GnomeClipNotes (--bridge).\n\n\
         Options:\n\
           --local                      Connect to a local gnome-clip-notes --bridge\n\
           --ssh <HOST>                 Connect over SSH to <HOST>\n\
           --bridge-path <PATH>         Local gnome-clip-notes executable path\n\
           --remote-bridge-path <PATH>  Remote gnome-clip-notes executable path\n\
           --hidden                     Start silently in the system tray when available\n\
           --toggle                     Toggle window visibility\n\
           --install-desktop            Install desktop entry and icon into XDG_DATA_HOME\n\
           -h, --help                   Show this help message"
    );
}

fn data_home() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            home.join(".local/share")
        })
}

fn install_desktop_assets() -> Result<(), String> {
    let exe = env::current_exe()
        .map_err(|e| format!("Cannot locate current executable: {e}"))?
        .canonicalize()
        .unwrap_or_else(|_| env::current_exe().unwrap());
    let base = data_home();
    let apps_dir = base.join("applications");
    let icons_dir = base.join("icons/hicolor/scalable/apps");
    for dir in [&apps_dir, &icons_dir] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(dir)
            .map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    }

    let app_id = gnome_clip_notes::COMPANION_APP_ID;
    let icon_path = icons_dir.join(format!("{app_id}.svg"));
    fs::write(&icon_path, ICON_SVG)
        .map_err(|e| format!("Cannot write icon {}: {e}", icon_path.display()))?;
    let _ = fs::set_permissions(&icon_path, fs::Permissions::from_mode(0o644));

    let desktop_path = apps_dir.join(format!("{app_id}.desktop"));
    let escaped_exe = exe.to_string_lossy().replace('"', "\\\"");
    let desktop_content = DESKTOP_TEMPLATE.replace("@BINARY@", &escaped_exe);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&desktop_path)
        .map_err(|e| format!("Cannot write desktop file {}: {e}", desktop_path.display()))?;
    file.write_all(desktop_content.as_bytes())
        .map_err(|e| format!("Cannot write desktop file {}: {e}", desktop_path.display()))?;
    let _ = fs::set_permissions(&desktop_path, fs::Permissions::from_mode(0o644));

    println!("Installed desktop entry: {}", desktop_path.display());
    println!("Installed icon: {}", icon_path.display());
    Ok(())
}

enum ParsedCli {
    Run {
        overrides: CliOverrides,
        hidden: bool,
        toggle: bool,
    },
    ExitSuccess,
}

fn parse_args() -> Result<ParsedCli, String> {
    let mut overrides = CliOverrides::default();
    let mut hidden = false;
    let mut toggle = false;
    let mut install_desktop = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(ParsedCli::ExitSuccess);
            }
            "--install-desktop" => {
                install_desktop = true;
            }
            "--hidden" => {
                hidden = true;
            }
            "--toggle" => {
                toggle = true;
            }
            "--local" => {
                overrides.mode = Some(ConnectionMode::Local);
            }
            "--ssh" => {
                let host = args
                    .next()
                    .ok_or_else(|| "Missing host argument for --ssh".to_string())?;
                overrides.mode = Some(ConnectionMode::Ssh);
                overrides.ssh_host = Some(host);
            }
            "--bridge-path" => {
                let path = args
                    .next()
                    .ok_or_else(|| "Missing path argument for --bridge-path".to_string())?;
                overrides.bridge_path = Some(path);
            }
            "--remote-bridge-path" => {
                let path = args
                    .next()
                    .ok_or_else(|| "Missing path argument for --remote-bridge-path".to_string())?;
                overrides.remote_bridge_path = Some(path);
            }
            other => {
                return Err(format!(
                    "Unknown option: {other}\nRun with --help for usage."
                ));
            }
        }
    }
    if install_desktop {
        install_desktop_assets()?;
        return Ok(ParsedCli::ExitSuccess);
    }
    Ok(ParsedCli::Run {
        overrides,
        hidden,
        toggle,
    })
}

fn main() -> glib::ExitCode {
    let (overrides, initial_hidden, initial_toggle) = match parse_args() {
        Ok(ParsedCli::Run {
            overrides,
            hidden,
            toggle,
        }) => (overrides, hidden, toggle),
        Ok(ParsedCli::ExitSuccess) => return glib::ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            return glib::ExitCode::FAILURE;
        }
    };

    glib::set_prgname(Some(gnome_clip_notes::COMPANION_APP_ID));
    let mut flags = gio::ApplicationFlags::HANDLES_COMMAND_LINE;
    if overrides.has_connection_override() {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let app = adw::Application::builder()
        .application_id(gnome_clip_notes::COMPANION_APP_ID)
        .flags(flags)
        .build();

    app.connect_startup(|_| {
        gnome_clip_notes::register_ui_resources();
        gtk::Window::set_default_icon_name(gnome_clip_notes::COMPANION_APP_ID);
        ui::register_client_css();
    });

    let controller_slot: Rc<RefCell<Option<ui::CompanionController>>> = Rc::new(RefCell::new(None));
    let slot_cmd = controller_slot.clone();
    let initial_overrides = overrides.clone();

    app.connect_command_line(move |app, cmd| {
        let mut hidden = false;
        let mut toggle = false;
        for arg in cmd.arguments().into_iter().skip(1) {
            match arg.to_string_lossy().as_ref() {
                "--hidden" => hidden = true,
                "--toggle" => toggle = true,
                _ => {}
            }
        }

        let startup_id = cmd
            .platform_data()
            .and_then(|v| v.get::<HashMap<String, glib::Variant>>())
            .and_then(|map| {
                map.get("desktop-startup-id")
                    .and_then(|v| v.str().map(str::to_string))
            });

        let already_created = slot_cmd.borrow().is_some();
        if !already_created {
            let persisted = ClientConfig::load();
            let has_override = initial_overrides.has_connection_override();
            let effective = persisted.with_overrides(&initial_overrides);
            let start_hidden = (hidden || initial_hidden) && !(toggle || initial_toggle);
            let ctrl = ui::CompanionController::build(app, effective, has_override, start_hidden);
            if let Some(token) = startup_id {
                if !start_hidden {
                    ctrl.show_and_focus(Some(token));
                }
            }
            *slot_cmd.borrow_mut() = Some(ctrl);
        } else if let Some(ctrl) = slot_cmd.borrow().as_ref() {
            if toggle {
                ctrl.toggle_window(startup_id);
            } else if !hidden {
                ctrl.show_and_focus(startup_id);
            }
        }

        glib::ExitCode::SUCCESS
    });

    let slot_shutdown = controller_slot.clone();
    app.connect_shutdown(move |_| {
        if let Some(ctrl) = slot_shutdown.borrow_mut().take() {
            ctrl.shutdown();
        }
    });

    app.run()
}
