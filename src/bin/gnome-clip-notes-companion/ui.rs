use crate::config::{ClientConfig, ConnectionMode, PreviewMode};
use crate::protocol::{
    filter_global_trash, find_trash_folder, validate_ssh_host, FiltersResult, Folder,
    FoldersResponse, ItemDetail, ItemDetails, MoveResult, PingResult, RenameResult, SaveResult,
    SearchItem, SearchParams, SearchResponse,
};
use crate::transport::{BridgeClient, BridgeEvent};
use adw::prelude::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const PAGE_SIZE: i64 = 50;

const CLIENT_CSS: &str = r#"
.gcn-conn-pill {
  border-radius: 999px;
  padding: 2px 10px;
}
.gcn-dot {
  min-width: 8px;
  min-height: 8px;
  border-radius: 999px;
  background: alpha(@view_fg_color, 0.35);
}
.gcn-dot-online {
  background: @success_color;
}
.gcn-dot-connecting {
  background: @warning_color;
}
.gcn-dot-offline {
  background: @error_color;
}
.gcn-note-row {
  padding: 10px 12px;
  border-radius: 8px;
}
.gcn-folder-chip {
  background: alpha(@view_fg_color, 0.08);
  border-radius: 6px;
  padding: 1px 6px;
  font-size: 0.78em;
}
.gcn-sidebar-panel {
  padding: 8px 10px;
}
.gcn-sidebar-footer {
  border-top: 1px solid alpha(@view_fg_color, 0.08);
  padding: 6px 12px;
  font-size: 0.82em;
}
.gcn-sidebar-footer button {
  min-height: 22px;
  padding: 2px 8px;
}
"#;

pub fn register_client_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CLIENT_CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnectionStatus {
    Connecting,
    Online,
    Offline,
}

#[derive(Clone)]
struct ActiveNote {
    id: Option<i64>,
    folder_id: i64,
    folder_name: String,
    saved_title: String,
    saved_content: String,
    revision: String,
}

struct ClientUi {
    app: adw::Application,
    window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    split_view: adw::OverlaySplitView,
    banner: adw::Banner,

    // Tray & lifecycle state
    tray: RefCell<Option<Rc<crate::tray::TrayHandle>>>,
    hold_guard: RefCell<Option<gio::ApplicationHoldGuard>>,
    activation_token: RefCell<Option<String>>,
    hidden_fallback_source: RefCell<Option<glib::SourceId>>,
    quitting: Cell<bool>,

    // Connection state
    config: RefCell<ClientConfig>,
    cli_override: bool,
    client: RefCell<Option<Rc<BridgeClient>>>,
    status: Cell<ConnectionStatus>,
    conn_dot: gtk::Box,
    conn_caption: gtk::Label,
    conn_btn: gtk::Button,

    // Sidebar controls
    folder_dropdown: gtk::DropDown,
    folder_ids: RefCell<Vec<Option<i64>>>,
    folders: RefCell<Vec<Folder>>,
    selected_folder_id: Cell<Option<i64>>,
    suppress_folder_signal: Cell<bool>,

    search_entry: gtk::SearchEntry,
    filter_btn: gtk::MenuButton,
    filters: gnome_clip_notes::shared_ui::FilterPopoverControls,
    applied_date_range: Cell<(i64, i64)>,
    source_values: RefCell<Vec<String>>,
    suppress_filter_signal: Cell<bool>,

    list_stack: gtk::Stack,
    list_box: gtk::ListBox,
    load_more_btn: gtk::Button,
    sidebar_count_lbl: gtk::Label,
    sidebar_clear_btn: gtk::Button,
    empty_page: adw::StatusPage,
    disconnected_page: adw::StatusPage,
    displayed_items: RefCell<Vec<SearchItem>>,
    next_offset: Cell<i64>,
    has_more: Cell<bool>,
    suppress_list_select: Cell<bool>,
    search_generation: Cell<u64>,
    read_generation: Cell<u64>,
    debounce_source: RefCell<Option<glib::SourceId>>,
    refresh_debounce_source: RefCell<Option<glib::SourceId>>,

    // Right pane
    content_stack: gtk::Stack,
    editor_title_widget: adw::WindowTitle,
    workspace: gnome_clip_notes::shared_ui::EditorWorkspace,
    webkit_preview: RefCell<Option<gnome_clip_notes::Preview>>,
    save_btn: gtk::Button,
    copy_btn: gtk::Button,
    note_menu_btn: gtk::MenuButton,
    move_submenu: gio::Menu,
    trash_section: gio::Menu,

    active_note: RefCell<Option<ActiveNote>>,
    dirty: Cell<bool>,
    suppress_buffer_sync: Cell<bool>,
    saving: Cell<bool>,
    allow_close_once: Cell<bool>,
    preview_mode_action: gio::SimpleAction,
    rename_action: gio::SimpleAction,
    details_action: gio::SimpleAction,
    trash_action: gio::SimpleAction,
    move_to_action: gio::SimpleAction,
}

fn format_timestamp(ts: i64) -> String {
    gnome_clip_notes::shared_ui::format_date(ts)
}

fn set_margins(widget: &impl IsA<gtk::Widget>, value: i32) {
    widget.set_margin_top(value);
    widget.set_margin_bottom(value);
    widget.set_margin_start(value);
    widget.set_margin_end(value);
}

fn display_title(raw: &str, kind: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.is_empty() {
        trimmed.to_string()
    } else if kind == "link" {
        "Link".to_string()
    } else {
        "Untitled Note".to_string()
    }
}

fn toast(ui: &ClientUi, text: &str) {
    let msg = adw::Toast::new(text);
    msg.set_timeout(3);
    ui.toast_overlay.add_toast(msg);
}

fn show_error_dialog(ui: &ClientUi, heading: &str, body: &str) {
    let dialog = adw::AlertDialog::builder()
        .heading(heading)
        .body(body)
        .build();
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(Some(&ui.window));
}

fn current_buffer_text(ui: &ClientUi) -> String {
    ui.workspace.current_text()
}

fn update_connection_ui(ui: &ClientUi, status: ConnectionStatus, detail: Option<&str>) {
    ui.status.set(status);
    let summary = ui.config.borrow().connection_summary();
    ui.conn_caption.set_text(&summary);
    ui.conn_dot.remove_css_class("gcn-dot-online");
    ui.conn_dot.remove_css_class("gcn-dot-connecting");
    ui.conn_dot.remove_css_class("gcn-dot-offline");
    match status {
        ConnectionStatus::Online => {
            ui.conn_dot.add_css_class("gcn-dot-online");
            let tooltip = match detail {
                Some(ver) => format!("Connected ({summary} · bridge v{ver})"),
                None => format!("Connected ({summary})"),
            };
            ui.conn_btn.set_tooltip_text(Some(&tooltip));
            ui.banner.set_revealed(false);
        }
        ConnectionStatus::Connecting => {
            ui.conn_dot.add_css_class("gcn-dot-connecting");
            ui.conn_btn
                .set_tooltip_text(Some(&format!("Connecting to {summary}…")));
            ui.banner.set_revealed(false);
        }
        ConnectionStatus::Offline => {
            ui.conn_dot.add_css_class("gcn-dot-offline");
            let message = detail.unwrap_or("Disconnected from bridge");
            ui.conn_btn
                .set_tooltip_text(Some(&format!("Offline: {message}")));
            ui.banner.set_title(&format!("Offline: {message}"));
            ui.banner.set_revealed(true);
            ui.disconnected_page.set_description(Some(message));
            ui.list_stack.set_visible_child_name("disconnected");
        }
    }
    sync_sidebar_footer(ui);
    sync_editor_chrome(ui);
}

fn sync_editor_chrome(ui: &ClientUi) {
    let connected = ui.status.get() == ConnectionStatus::Online;
    let active = ui.active_note.borrow();
    if let Some(note) = active.as_ref() {
        let cur_body = current_buffer_text(ui);
        let is_dirty = cur_body != note.saved_content;
        ui.dirty.set(is_dirty);

        let base_title = if note.id.is_none() {
            "New Note".to_string()
        } else {
            display_title(&note.saved_title, "text")
        };
        let shown_title = if is_dirty {
            format!("• {base_title}")
        } else {
            base_title
        };
        ui.editor_title_widget.set_title(&shown_title);
        ui.editor_title_widget.set_subtitle(&note.folder_name);
        let can_save = is_dirty && connected && !ui.saving.get();
        ui.save_btn.set_sensitive(can_save);
        if can_save {
            ui.save_btn.add_css_class("suggested-action");
        } else {
            ui.save_btn.remove_css_class("suggested-action");
        }
        ui.copy_btn.set_sensitive(true);
        let has_saved_id = note.id.is_some();
        ui.note_menu_btn.set_sensitive(has_saved_id);
        ui.rename_action.set_enabled(has_saved_id && connected);
        ui.details_action.set_enabled(has_saved_id && connected);
        let trash_available = find_trash_folder(&ui.folders.borrow()).is_some()
            && note.id.is_some()
            && connected
            && !note.folder_name.eq_ignore_ascii_case("trash");
        ui.trash_action.set_enabled(trash_available);
        ui.move_to_action.set_enabled(has_saved_id && connected);
        ui.content_stack.set_visible_child_name("editor");
    } else {
        ui.dirty.set(false);
        ui.editor_title_widget.set_title("GnomeClipNotes Companion");
        ui.editor_title_widget.set_subtitle("");
        ui.save_btn.set_sensitive(false);
        ui.save_btn.remove_css_class("suggested-action");
        ui.copy_btn.set_sensitive(false);
        ui.note_menu_btn.set_sensitive(false);
        ui.rename_action.set_enabled(false);
        ui.details_action.set_enabled(false);
        ui.trash_action.set_enabled(false);
        ui.move_to_action.set_enabled(false);
        ui.content_stack.set_visible_child_name("placeholder");
    }
}

fn rebuild_note_menus(ui: &ClientUi) {
    ui.move_submenu.remove_all();
    let folders = ui.folders.borrow();
    let active_folder_id = ui.active_note.borrow().as_ref().map(|n| n.folder_id);
    let mut added = 0usize;
    for folder in folders.iter() {
        if active_folder_id == Some(folder.id) {
            continue;
        }
        let item = gio::MenuItem::new(Some(&folder.name), None);
        item.set_action_and_target_value(Some("win.move-note-to"), Some(&folder.id.to_variant()));
        ui.move_submenu.append_item(&item);
        added += 1;
    }
    if added == 0 {
        let placeholder = gio::MenuItem::new(Some("No other folders"), Some("win.noop-disabled"));
        ui.move_submenu.append_item(&placeholder);
    }

    ui.trash_section.remove_all();
    if find_trash_folder(&folders).is_some() {
        let trash_item = gio::MenuItem::new(Some("Move to Trash"), Some("win.trash-note"));
        ui.trash_section.append_item(&trash_item);
    } else {
        let hint_item = gio::MenuItem::new(
            Some("Create a 'Trash' folder to enable Move to Trash"),
            Some("win.trash-note"),
        );
        ui.trash_section.append_item(&hint_item);
    }
}

fn refresh_preview(ui: &ClientUi) {
    if ui.workspace.stack.visible_child_name().as_deref() != Some("preview") {
        return;
    }
    let markdown = current_buffer_text(ui);
    let factory: Option<gnome_clip_notes::PreviewFactory> = match ui.config.borrow().preview_mode {
        PreviewMode::Native => None,
        PreviewMode::WebKit => Some(Rc::new(crate::web_preview::build)),
    };
    ui.workspace
        .render_preview(&markdown, &ui.window, factory.as_ref(), &ui.webkit_preview);
}

fn build_search_params(ui: &ClientUi, offset: i64) -> SearchParams {
    let query = ui.search_entry.text().trim().to_string();
    let folder_id = ui.selected_folder_id.get();
    let kind = match ui.filters.kinds.selected() {
        1 => "text".to_string(),
        2 => "link".to_string(),
        _ => String::new(),
    };
    let pinned = match ui.filters.pinned_filter.selected() {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    };
    let source = ui
        .filters
        .source
        .selected()
        .checked_sub(1)
        .and_then(|idx| ui.source_values.borrow().get(idx as usize).cloned())
        .unwrap_or_default();
    let class_query = ui.filters.classification_filters.query();
    let category_id = class_query.category_id;
    let subcategory_id = class_query.subcategory_id;
    let comment = class_query.comment.trim().to_string();
    let (since, until) = ui.filters.date_controls.apply_to(&ui.applied_date_range);
    SearchParams {
        query,
        folder_id,
        kind,
        source,
        since,
        until,
        pinned,
        category_id,
        subcategory_id,
        comment,
        limit: PAGE_SIZE,
        offset,
    }
}

fn sync_sidebar_footer(ui: &ClientUi) {
    if ui.status.get() == ConnectionStatus::Offline {
        ui.sidebar_count_lbl.set_text("Offline");
        ui.sidebar_clear_btn.set_visible(false);
        return;
    }
    let count = ui.displayed_items.borrow().len();
    let has_more = ui.has_more.get();
    let filtering = !ui.search_entry.text().trim().is_empty()
        || build_search_params(ui, 0).active_filter_count() > 0;
    let text = if filtering {
        if has_more {
            format!("{count}+ matching notes")
        } else if count == 1 {
            "1 matching note".to_string()
        } else {
            format!("{count} matching notes")
        }
    } else if has_more {
        format!("{count}+ notes")
    } else if count == 1 {
        "1 note".to_string()
    } else {
        format!("{count} notes")
    };
    ui.sidebar_count_lbl.set_text(&text);
    ui.sidebar_clear_btn.set_visible(filtering);
}

fn sync_filter_badge(ui: &ClientUi) {
    let count = build_search_params(ui, 0).active_filter_count();
    if count == 0 {
        ui.filter_btn.set_label("Filters");
        ui.filter_btn.remove_css_class("accent");
    } else {
        ui.filter_btn.set_label(&format!("Filters ({count})"));
        ui.filter_btn.add_css_class("accent");
    }
    ui.filters.clear_filters.set_sensitive(
        count > 0
            || ui.filters.date_controls.dates.selected() != 0
            || !ui.filters.date_controls.from.text().is_empty()
            || !ui.filters.date_controls.until.text().is_empty(),
    );
    sync_sidebar_footer(ui);
}

fn populate_filters_ui(ui: &ClientUi, meta: FiltersResult) {
    let prev = ui.suppress_filter_signal.replace(true);

    // Sources (index 0 is "All apps")
    let prev_source = ui
        .filters
        .source
        .selected()
        .checked_sub(1)
        .and_then(|idx| ui.source_values.borrow().get(idx as usize).cloned());
    let mut names = vec!["All apps".to_string()];
    names.extend(meta.sources.iter().cloned());
    let selected = prev_source
        .as_deref()
        .and_then(|name| meta.sources.iter().position(|s| s == name))
        .map_or(0, |i| i as u32 + 1);
    *ui.source_values.borrow_mut() = meta.sources;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.filters
        .source_names
        .splice(0, ui.filters.source_names.n_items(), &refs);
    ui.filters.source.set_selected(selected);

    // Categories & comments
    let categories: Vec<gnome_clip_notes::Category> = meta
        .categories
        .into_iter()
        .map(|cat| gnome_clip_notes::Category {
            id: cat.id,
            name: cat.name,
            children: cat
                .children
                .into_iter()
                .map(|sub| gnome_clip_notes::Subcategory {
                    id: sub.id,
                    name: sub.name,
                })
                .collect(),
        })
        .collect();
    ui.filters.classification_filters.sync(
        meta.classification_enabled,
        meta.comments_enabled,
        categories,
    );
    ui.suppress_filter_signal.set(prev);

    sync_filter_badge(ui);
}

fn populate_folders_ui(ui: &ClientUi, folders: Vec<Folder>) {
    let prev_suppress = ui.suppress_folder_signal.replace(true);
    let current_selection = ui.selected_folder_id.get();

    let trash_id = find_trash_folder(&folders).map(|f| f.id);
    let total_non_trash: i64 = folders
        .iter()
        .filter(|f| Some(f.id) != trash_id)
        .map(|f| f.item_count)
        .sum();

    let mut names = vec![format!("All Notes ({total_non_trash})")];
    let mut ids: Vec<Option<i64>> = vec![None];
    let mut restore_idx = 0u32;

    for folder in &folders {
        if current_selection == Some(folder.id) {
            restore_idx = ids.len() as u32;
        }
        names.push(format!("{} ({})", folder.name, folder.item_count));
        ids.push(Some(folder.id));
    }

    // If selected folder disappeared, fall back to All Notes.
    if current_selection.is_some() && restore_idx == 0 {
        ui.selected_folder_id.set(None);
    }

    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.folder_dropdown
        .set_model(Some(&gtk::StringList::new(&refs)));
    ui.folder_dropdown.set_selected(restore_idx);
    *ui.folder_ids.borrow_mut() = ids;
    *ui.folders.borrow_mut() = folders;
    ui.suppress_folder_signal.set(prev_suppress);

    rebuild_note_menus(ui);
    sync_editor_chrome(ui);
}

fn build_note_row(item: &SearchItem, show_folder_chip: bool) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    container.add_css_class("gcn-note-row");

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let heading = gtk::Label::new(Some(&display_title(&item.title, &item.kind)));
    heading.set_xalign(0.0);
    heading.set_hexpand(true);
    heading.set_ellipsize(gtk::pango::EllipsizeMode::End);
    heading.add_css_class("heading");
    top.append(&heading);

    if item.pinned_at > 0 && item.folder_id >= 1 {
        let pin = gtk::Image::from_icon_name("view-pin-symbolic");
        pin.set_tooltip_text(Some("Pinned"));
        pin.add_css_class("dim-label");
        top.append(&pin);
    }
    if show_folder_chip {
        let chip = gtk::Label::new(Some(&item.folder_name));
        chip.add_css_class("gcn-folder-chip");
        chip.add_css_class("dim-label");
        top.append(&chip);
    }
    container.append(&top);

    let snippet_clean = item.snippet.replace('\n', " ");
    let preview_text = if snippet_clean.trim().is_empty() {
        format_timestamp(item.updated_at)
    } else {
        snippet_clean
    };
    let subtitle = gtk::Label::new(Some(&preview_text));
    subtitle.set_xalign(0.0);
    subtitle.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subtitle.set_lines(2);
    subtitle.set_wrap(true);
    subtitle.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    subtitle.add_css_class("dim-label");
    subtitle.add_css_class("caption");
    container.append(&subtitle);

    row.set_child(Some(&container));
    row
}

fn render_items_list(ui: &ClientUi, items: &[SearchItem], has_more: bool) {
    let prev = ui.suppress_list_select.replace(true);
    while let Some(child) = ui.list_box.first_child() {
        ui.list_box.remove(&child);
    }
    let show_folder_chip = ui.selected_folder_id.get().is_none();
    let active_id = ui.active_note.borrow().as_ref().and_then(|n| n.id);
    let mut selected_row = None;
    for item in items {
        let row = build_note_row(item, show_folder_chip);
        if active_id == Some(item.id) {
            selected_row = Some(row.clone());
        }
        ui.list_box.append(&row);
    }
    if let Some(row) = selected_row {
        ui.list_box.select_row(Some(&row));
    }
    ui.load_more_btn.set_visible(has_more);
    if ui.status.get() == ConnectionStatus::Offline {
        ui.list_stack.set_visible_child_name("disconnected");
    } else if items.is_empty() {
        let is_filtering = !ui.search_entry.text().trim().is_empty()
            || build_search_params(ui, 0).has_active_filters();
        if is_filtering {
            ui.empty_page.set_title("No matching notes");
            ui.empty_page
                .set_description(Some("Try adjusting your search or filters."));
        } else {
            ui.empty_page.set_title("No notes yet");
            ui.empty_page
                .set_description(Some("Create a new note to get started."));
        }
        ui.list_stack.set_visible_child_name("empty");
    } else {
        ui.list_stack.set_visible_child_name("list");
    }
    ui.suppress_list_select.set(prev);
    sync_sidebar_footer(ui);
}

fn fetch_folders_and_filters(ui: &Rc<ClientUi>) {
    let Some(client) = ui.client.borrow().clone() else {
        return;
    };
    let weak_folders = Rc::downgrade(ui);
    client.call::<FoldersResponse, _>(
        "list_folders",
        json!({ "include_history": false }),
        move |res| {
            let Some(ui) = weak_folders.upgrade() else {
                return;
            };
            match res {
                Ok(resp) => populate_folders_ui(&ui, resp.folders),
                Err(err) if err.code != "DISCONNECTED" => {
                    toast(&ui, &format!("Could not load folders: {}", err.message));
                }
                Err(_) => {}
            }
        },
    );

    let weak_filters = Rc::downgrade(ui);
    client.call::<FiltersResult, _>("list_filters", json!({}), move |res| {
        let Some(ui) = weak_filters.upgrade() else {
            return;
        };
        if let Ok(meta) = res {
            populate_filters_ui(&ui, meta);
        }
    });
}

fn fetch_items(ui: &Rc<ClientUi>, append: bool) {
    let Some(client) = ui.client.borrow().clone() else {
        return;
    };
    sync_filter_badge(ui);
    let offset = if append { ui.next_offset.get() } else { 0 };
    let params = build_search_params(ui, offset);
    let selected_folder = params.folder_id;
    let gen = ui.search_generation.get().wrapping_add(1);
    ui.search_generation.set(gen);

    let weak = Rc::downgrade(ui);
    client.call::<SearchResponse, _>("search_items", params.to_json(), move |res| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        if ui.search_generation.get() != gen {
            return;
        }
        match res {
            Ok(resp) => {
                let raw_len = resp.items.len() as i64;
                let has_more = raw_len >= PAGE_SIZE;
                let next_offset = offset + raw_len;
                let filtered = filter_global_trash(resp.items, selected_folder);
                {
                    let mut list = ui.displayed_items.borrow_mut();
                    if append {
                        list.extend(filtered);
                    } else {
                        *list = filtered;
                    }
                }
                ui.next_offset.set(next_offset);
                ui.has_more.set(has_more);
                let snapshot = ui.displayed_items.borrow();
                render_items_list(&ui, &snapshot, has_more);
            }
            Err(err) if err.code == "DISCONNECTED" => {}
            Err(err) => {
                toast(&ui, &format!("Search failed: {}", err.message));
            }
        }
    });
}

fn load_note_into_editor(ui: &ClientUi, item: ItemDetail, folder_name: String) {
    let prev = ui.suppress_buffer_sync.replace(true);
    ui.workspace.buffer.set_text(&item.content);
    ui.workspace.buffer.set_modified(false);
    ui.workspace.update_status();
    *ui.active_note.borrow_mut() = Some(ActiveNote {
        id: Some(item.id),
        folder_id: item.folder_id,
        folder_name,
        saved_title: item.title,
        saved_content: item.content,
        revision: item.revision,
    });
    ui.suppress_buffer_sync.set(prev);
    ui.dirty.set(false);
    rebuild_note_menus(ui);
    sync_editor_chrome(ui);
    refresh_preview(ui);
}

fn folder_name_for(ui: &ClientUi, folder_id: i64, fallback: &str) -> String {
    ui.folders
        .borrow()
        .iter()
        .find(|f| f.id == folder_id)
        .map(|f| f.name.clone())
        .unwrap_or_else(|| {
            if fallback.is_empty() {
                "Notes".to_string()
            } else {
                fallback.to_string()
            }
        })
}

fn open_note(ui: &Rc<ClientUi>, id: i64, fallback_folder_name: String) {
    let Some(client) = ui.client.borrow().clone() else {
        return;
    };
    let gen = ui.read_generation.get().wrapping_add(1);
    ui.read_generation.set(gen);
    let weak = Rc::downgrade(ui);
    client.call::<ItemDetail, _>("read_item", json!({ "id": id }), move |res| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        if ui.read_generation.get() != gen {
            return;
        }
        match res {
            Ok(detail) => {
                let fname = folder_name_for(&ui, detail.folder_id, &fallback_folder_name);
                load_note_into_editor(&ui, detail, fname);
                if ui.split_view.is_collapsed() {
                    ui.split_view.set_show_sidebar(false);
                }
            }
            Err(err) if err.code == "DISCONNECTED" => {}
            Err(err) => {
                show_error_dialog(&ui, "Could not open note", &err.message);
            }
        }
    });
}

fn start_new_note(ui: &ClientUi) {
    let target_folder = ui.selected_folder_id.get().unwrap_or(1);
    let folder_name = if target_folder > 1 {
        let name = folder_name_for(ui, target_folder, "Notes");
        if name.eq_ignore_ascii_case("trash") {
            "Notes".to_string()
        } else {
            name
        }
    } else {
        "Notes".to_string()
    };
    let draft_folder_id = if folder_name == "Notes" {
        1
    } else {
        target_folder
    };

    let prev = ui.suppress_buffer_sync.replace(true);
    ui.workspace.buffer.set_text("");
    ui.workspace.buffer.set_modified(false);
    ui.workspace.update_status();
    *ui.active_note.borrow_mut() = Some(ActiveNote {
        id: None,
        folder_id: draft_folder_id,
        folder_name,
        saved_title: String::new(),
        saved_content: String::new(),
        revision: String::new(),
    });
    ui.suppress_buffer_sync.set(prev);
    let list_prev = ui.suppress_list_select.replace(true);
    ui.list_box.unselect_all();
    ui.suppress_list_select.set(list_prev);
    ui.workspace.stack.set_visible_child_name("edit");
    rebuild_note_menus(ui);
    sync_editor_chrome(ui);
    if ui.split_view.is_collapsed() {
        ui.split_view.set_show_sidebar(false);
    }
    ui.workspace.text_view.grab_focus();
}

fn reselect_active_row(ui: &ClientUi) {
    let prev = ui.suppress_list_select.replace(true);
    let active_id = ui.active_note.borrow().as_ref().and_then(|n| n.id);
    if let Some(id) = active_id {
        let idx = ui
            .displayed_items
            .borrow()
            .iter()
            .position(|item| item.id == id);
        if let Some(idx) = idx {
            let row = ui.list_box.row_at_index(idx as i32);
            ui.list_box.select_row(row.as_ref());
        } else {
            ui.list_box.unselect_all();
        }
    } else {
        ui.list_box.unselect_all();
    }
    ui.suppress_list_select.set(prev);
}

fn guard_dirty_then(
    ui: &Rc<ClientUi>,
    on_cancel: impl FnOnce() + 'static,
    proceed: impl FnOnce() + 'static,
) {
    if !ui.dirty.get() {
        proceed();
        return;
    }
    let dialog = adw::AlertDialog::builder()
        .heading("Unsaved Changes")
        .body("Save your changes before continuing?")
        .build();
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("discard", "Discard");
    dialog.add_response("save", "Save");
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");

    let proceed_cell = Rc::new(RefCell::new(Some(proceed)));
    let cancel_cell = Rc::new(RefCell::new(Some(on_cancel)));
    let weak = Rc::downgrade(ui);
    dialog.connect_response(None, move |_, response| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        match response {
            "discard" => {
                ui.dirty.set(false);
                if let Some(cb) = proceed_cell.borrow_mut().take() {
                    cb();
                }
            }
            "save" => {
                let proceed_after = Rc::clone(&proceed_cell);
                save_active_note_once(&ui, move || {
                    if let Some(cb) = proceed_after.borrow_mut().take() {
                        cb();
                    }
                });
            }
            _ => {
                if let Some(cb) = cancel_cell.borrow_mut().take() {
                    cb();
                }
            }
        }
    });
    dialog.present(Some(&ui.window));
}

fn show_conflict_dialog(
    ui: &Rc<ClientUi>,
    note_id: i64,
    server_rev: String,
    server_title: String,
    server_content: String,
) {
    let dialog = adw::AlertDialog::builder()
        .heading("Note Changed Elsewhere")
        .body("This note was updated on the bridge while you were editing it. Reload the latest version or keep your edits to overwrite on next save.")
        .build();
    dialog.add_response("keep", "Keep My Edits");
    dialog.add_response("reload", "Reload Latest");
    dialog.set_response_appearance("reload", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("reload"));
    dialog.set_close_response("keep");

    let weak = Rc::downgrade(ui);
    dialog.connect_response(None, move |_, response| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        match response {
            "reload" => {
                let folder_info = ui
                    .active_note
                    .borrow()
                    .as_ref()
                    .map(|n| (n.folder_id, n.folder_name.clone()))
                    .unwrap_or((1, "Notes".to_string()));
                load_note_into_editor(
                    &ui,
                    ItemDetail {
                        id: note_id,
                        folder_id: folder_info.0,
                        title: server_title.clone(),
                        content: server_content.clone(),
                        updated_at: 0,
                        created_at: 0,
                        pinned_at: 0,
                        revision: server_rev.clone(),
                    },
                    folder_info.1,
                );
                toast(&ui, "Reloaded latest version");
            }
            _ => {
                if let Some(note) = ui.active_note.borrow_mut().as_mut() {
                    if note.id == Some(note_id) {
                        note.revision = server_rev.clone();
                    }
                }
                sync_editor_chrome(&ui);
                toast(&ui, "Revision updated — click Save to overwrite");
            }
        }
    });
    dialog.present(Some(&ui.window));
}

fn save_active_note(ui: &Rc<ClientUi>, on_saved: Option<Rc<dyn Fn()>>) {
    match on_saved {
        Some(cb) => save_active_note_once(ui, move || cb()),
        None => save_active_note_once(ui, || {}),
    }
}

type OnSavedCell = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

fn commit_new_note(
    ui: &Rc<ClientUi>,
    title: String,
    content: String,
    target_folder: i64,
    target_folder_name: String,
    on_saved_cell: OnSavedCell,
) {
    let Some(client) = ui.client.borrow().clone() else {
        toast(ui, "Not connected");
        return;
    };
    ui.saving.set(true);
    sync_editor_chrome(ui);
    let weak = Rc::downgrade(ui);
    client.call::<ItemDetail, _>(
        "create_item",
        json!({
            "title": title.trim(),
            "content": content,
        }),
        move |res| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            match res {
                Ok(created) => {
                    if target_folder > 1 {
                        let Some(client) = ui.client.borrow().clone() else {
                            ui.saving.set(false);
                            load_note_into_editor(&ui, created, "Notes".to_string());
                            return;
                        };
                        let weak_move = Rc::downgrade(&ui);
                        let on_saved_move = Rc::clone(&on_saved_cell);
                        client.call::<MoveResult, _>(
                            "move_item",
                            json!({
                                "id": created.id,
                                "folder_id": target_folder,
                                "expected_revision": created.revision,
                            }),
                            move |move_res| {
                                let Some(ui) = weak_move.upgrade() else {
                                    return;
                                };
                                ui.saving.set(false);
                                match move_res {
                                    Ok(moved) => {
                                        let final_item = ItemDetail {
                                            folder_id: moved.folder_id,
                                            revision: moved.revision,
                                            pinned_at: moved.pinned_at,
                                            updated_at: moved.updated_at,
                                            ..created
                                        };
                                        load_note_into_editor(&ui, final_item, target_folder_name);
                                        toast(&ui, "Note created");
                                    }
                                    Err(err) => {
                                        load_note_into_editor(&ui, created, "Notes".to_string());
                                        toast(
                                            &ui,
                                            &format!(
                                                "Created in Notes (move failed: {})",
                                                err.message
                                            ),
                                        );
                                    }
                                }
                                fetch_folders_and_filters(&ui);
                                fetch_items(&ui, false);
                                if let Some(cb) = on_saved_move.borrow_mut().take() {
                                    cb();
                                }
                            },
                        );
                    } else {
                        ui.saving.set(false);
                        load_note_into_editor(&ui, created, "Notes".to_string());
                        toast(&ui, "Note created");
                        fetch_folders_and_filters(&ui);
                        fetch_items(&ui, false);
                        if let Some(cb) = on_saved_cell.borrow_mut().take() {
                            cb();
                        }
                    }
                }
                Err(err) => {
                    ui.saving.set(false);
                    sync_editor_chrome(&ui);
                    show_error_dialog(&ui, "Create Failed", &err.message);
                }
            }
        },
    );
}

fn save_active_note_once(ui: &Rc<ClientUi>, on_saved: impl FnOnce() + 'static) {
    if ui.saving.get() {
        return;
    }
    let Some(snapshot) = ui.active_note.borrow().clone() else {
        return;
    };
    let Some(client) = ui.client.borrow().clone() else {
        toast(ui, "Not connected");
        return;
    };
    let content = current_buffer_text(ui);
    if content.trim().is_empty() {
        show_error_dialog(
            ui,
            "Cannot Save Empty Note",
            "Note content cannot be empty.",
        );
        return;
    }

    let on_saved_cell: OnSavedCell = Rc::new(RefCell::new(Some(Box::new(on_saved))));

    match snapshot.id {
        Some(id) => {
            ui.saving.set(true);
            sync_editor_chrome(ui);
            let weak = Rc::downgrade(ui);
            // Renaming belongs to Rename…; omit title so saving content never overwrites a newer title.
            client.call::<SaveResult, _>(
                "save_item",
                json!({
                    "id": id,
                    "content": content,
                    "expected_revision": snapshot.revision,
                }),
                move |res| {
                    let Some(ui) = weak.upgrade() else {
                        return;
                    };
                    ui.saving.set(false);
                    match res {
                        Ok(saved) => {
                            if let Some(note) = ui.active_note.borrow_mut().as_mut() {
                                if note.id == Some(id) {
                                    note.saved_content = content.clone();
                                    note.revision = saved.revision;
                                }
                            }
                            sync_editor_chrome(&ui);
                            toast(&ui, "Saved");
                            fetch_items(&ui, false);
                            if let Some(cb) = on_saved_cell.borrow_mut().take() {
                                cb();
                            }
                        }
                        Err(err) => {
                            sync_editor_chrome(&ui);
                            if let Some(conflict) = err.conflict() {
                                show_conflict_dialog(
                                    &ui,
                                    id,
                                    conflict.current_revision,
                                    conflict.title,
                                    conflict.content,
                                );
                            } else {
                                show_error_dialog(&ui, "Save Failed", &err.message);
                            }
                        }
                    }
                },
            );
        }
        None => {
            let dialog = adw::AlertDialog::builder()
                .heading("Save Note")
                .body("Name is optional.")
                .build();
            let entry = gtk::Entry::new();
            entry.set_activates_default(true);
            dialog.set_extra_child(Some(&entry));
            dialog.add_response("cancel", "Cancel");
            dialog.add_response("save", "Save");
            dialog.set_default_response(Some("save"));
            dialog.set_close_response("cancel");
            dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
            let target_folder = snapshot.folder_id;
            let target_folder_name = snapshot.folder_name;
            let weak = Rc::downgrade(ui);
            dialog.connect_response(None, move |_, response| {
                if response != "save" {
                    return;
                }
                if let Some(ui) = weak.upgrade() {
                    commit_new_note(
                        &ui,
                        entry.text().to_string(),
                        content.clone(),
                        target_folder,
                        target_folder_name.clone(),
                        Rc::clone(&on_saved_cell),
                    );
                }
            });
            dialog.present(Some(&ui.window));
        }
    }
}

fn show_rename_dialog(ui: &Rc<ClientUi>) {
    let Some(note) = ui.active_note.borrow().clone() else {
        return;
    };
    let Some(note_id) = note.id else {
        return;
    };
    let entry = gtk::Entry::new();
    entry.set_text(&note.saved_title);
    entry.set_activates_default(true);
    let dialog = adw::AlertDialog::builder()
        .heading("Rename Note")
        .extra_child(&entry)
        .build();
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("rename", "Rename");
    dialog.set_default_response(Some("rename"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance("rename", adw::ResponseAppearance::Suggested);

    let weak = Rc::downgrade(ui);
    dialog.connect_response(None, move |_, response| {
        if response != "rename" {
            return;
        }
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let Some(client) = ui.client.borrow().clone() else {
            return;
        };
        let new_title = entry.text().to_string();
        let expected_rev = ui
            .active_note
            .borrow()
            .as_ref()
            .filter(|n| n.id == Some(note_id))
            .map(|n| n.revision.clone());
        let weak_cb = Rc::downgrade(&ui);
        client.call::<RenameResult, _>(
            "rename_item",
            json!({
                "id": note_id,
                "title": new_title,
                "expected_revision": expected_rev,
            }),
            move |res| {
                let Some(ui) = weak_cb.upgrade() else {
                    return;
                };
                match res {
                    Ok(renamed) => {
                        if let Some(note) = ui.active_note.borrow_mut().as_mut() {
                            if note.id == Some(note_id) {
                                note.saved_title = renamed.title;
                                note.revision = renamed.revision;
                            }
                        }
                        sync_editor_chrome(&ui);
                        fetch_items(&ui, false);
                        toast(&ui, "Renamed");
                    }
                    Err(err) => {
                        show_error_dialog(&ui, "Rename Failed", &err.message);
                    }
                }
            },
        );
    });
    dialog.present(Some(&ui.window));
}

fn move_active_note(ui: &Rc<ClientUi>, target_folder_id: i64, is_trash: bool) {
    let Some(note) = ui.active_note.borrow().clone() else {
        return;
    };
    let Some(note_id) = note.id else {
        return;
    };
    let Some(client) = ui.client.borrow().clone() else {
        return;
    };
    let target_name = folder_name_for(ui, target_folder_id, "Notes");
    let weak = Rc::downgrade(ui);
    client.call::<MoveResult, _>(
        "move_item",
        json!({
            "id": note_id,
            "folder_id": target_folder_id,
            "expected_revision": note.revision,
        }),
        move |res| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            match res {
                Ok(moved) => {
                    if let Some(active) = ui.active_note.borrow_mut().as_mut() {
                        if active.id == Some(note_id) {
                            active.folder_id = moved.folder_id;
                            active.folder_name = target_name.clone();
                            active.revision = moved.revision;
                        }
                    }
                    rebuild_note_menus(&ui);
                    sync_editor_chrome(&ui);
                    fetch_folders_and_filters(&ui);
                    fetch_items(&ui, false);
                    if is_trash {
                        toast(&ui, "Moved to Trash");
                    } else {
                        toast(&ui, &format!("Moved to {target_name}"));
                    }
                }
                Err(err) => {
                    show_error_dialog(&ui, "Move Failed", &err.message);
                }
            }
        },
    );
}

fn show_details_dialog(ui: &Rc<ClientUi>) {
    let Some(note_id) = ui.active_note.borrow().as_ref().and_then(|n| n.id) else {
        return;
    };
    let Some(client) = ui.client.borrow().clone() else {
        return;
    };
    let weak = Rc::downgrade(ui);
    client.call::<ItemDetails, _>("read_item_details", json!({ "id": note_id }), move |res| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        match res {
            Ok(details) => {
                let mut extra_rows = vec![(
                    "Folder".to_string(),
                    details.folder_name.clone(),
                    "folder-symbolic",
                )];
                if let Some(cat) = details.category_name {
                    let full = match details.subcategory_name {
                        Some(sub) => format!("{cat} / {sub}"),
                        None => cat,
                    };
                    extra_rows.push(("Category".to_string(), full, "view-list-symbolic"));
                }
                if let Some(comment) = details.comment {
                    extra_rows.push(("Comment".to_string(), comment, "chat-message-new-symbolic"));
                }
                let data = gnome_clip_notes::shared_ui::ItemDetailsData {
                    title: display_title(&details.title, &details.kind),
                    source: details.source,
                    origin: details.origin,
                    created_at: details.created_at,
                    updated_at: details.updated_at,
                    copied_at: details.copied_at,
                    pinned_at: if details.folder_id >= 1 {
                        details.pinned_at
                    } else {
                        0
                    },
                    char_count: details.char_count,
                    word_count: details.word_count,
                    extra_rows,
                };
                let dialog = gnome_clip_notes::shared_ui::build_item_details_dialog(&data);
                dialog.present(Some(&ui.window));
            }
            Err(err) => {
                show_error_dialog(&ui, "Details Unavailable", &err.message);
            }
        }
    });
}

fn schedule_live_refresh(ui: &Rc<ClientUi>) {
    if let Some(prev) = ui.refresh_debounce_source.borrow_mut().take() {
        prev.remove();
    }
    let weak = Rc::downgrade(ui);
    let source_id = glib::timeout_add_local_once(Duration::from_millis(150), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        ui.refresh_debounce_source.borrow_mut().take();
        if ui.status.get() != ConnectionStatus::Online {
            return;
        }
        fetch_folders_and_filters(&ui);
        fetch_items(&ui, false);

        // If an open note is clean, check whether it changed remotely.
        if !ui.dirty.get() {
            let active_snapshot = ui.active_note.borrow().as_ref().and_then(|n| {
                n.id.map(|id| (id, n.revision.clone(), n.folder_name.clone()))
            });
            if let (Some((id, current_rev, folder_name)), Some(client)) =
                (active_snapshot, ui.client.borrow().clone())
            {
                let weak_read = Rc::downgrade(&ui);
                client.call::<ItemDetail, _>("read_item", json!({ "id": id }), move |res| {
                    let Some(ui) = weak_read.upgrade() else {
                        return;
                    };
                    if ui.dirty.get() {
                        return;
                    }
                    if let Ok(detail) = res {
                        let same_id = ui
                            .active_note
                            .borrow()
                            .as_ref()
                            .is_some_and(|n| n.id == Some(id));
                        if same_id && detail.revision != current_rev {
                            let fname = folder_name_for(&ui, detail.folder_id, &folder_name);
                            load_note_into_editor(&ui, detail, fname);
                        }
                    }
                });
            }
        }
    });
    *ui.refresh_debounce_source.borrow_mut() = Some(source_id);
}

fn reconnect(ui: &Rc<ClientUi>) {
    if let Some(prev) = ui.client.borrow_mut().take() {
        prev.close();
    }
    let cfg = ui.config.borrow().clone();
    update_connection_ui(ui, ConnectionStatus::Connecting, None);

    let weak = Rc::downgrade(ui);
    match BridgeClient::connect(
        &cfg,
        Rc::new(move |event| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            match event {
                BridgeEvent::Connected(ping) => {
                    on_connected(&ui, ping);
                }
                BridgeEvent::Changed => {
                    schedule_live_refresh(&ui);
                }
                BridgeEvent::Disconnected(reason) => {
                    update_connection_ui(&ui, ConnectionStatus::Offline, Some(&reason));
                }
            }
        }),
    ) {
        Ok(client) => {
            *ui.client.borrow_mut() = Some(client);
        }
        Err(err) => {
            update_connection_ui(ui, ConnectionStatus::Offline, Some(&err));
        }
    }
}

fn on_connected(ui: &Rc<ClientUi>, ping: PingResult) {
    update_connection_ui(ui, ConnectionStatus::Online, Some(&ping.version));
    fetch_folders_and_filters(ui);
    fetch_items(ui, false);
}

fn show_about_dialog(ui: &ClientUi) {
    let config = gnome_clip_notes::shared_ui::AboutConfig {
        icon_name: gnome_clip_notes::COMPANION_APP_ID.into(),
        app_name: "GnomeClipNotes Companion".into(),
        description:
            "Lightweight Markdown notes companion.\nConnects locally or over SSH to GnomeClipNotes."
                .into(),
    };
    let dialog = gnome_clip_notes::shared_ui::build_about_dialog(&config);
    dialog.present(Some(&ui.window));
}

fn show_settings_dialog(ui: &Rc<ClientUi>) {
    let dialog = adw::Dialog::builder()
        .title("Settings")
        .content_width(460)
        .build();
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    let cancel_btn = gtk::Button::with_label("Cancel");
    let save_btn = gtk::Button::with_label("Save");
    save_btn.add_css_class("suggested-action");
    header.pack_start(&cancel_btn);
    header.pack_end(&save_btn);
    toolbar.add_top_bar(&header);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(560)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    set_margins(&content, 16);

    let conn_group = adw::PreferencesGroup::new();
    conn_group.set_title("Connection");
    let mode_row = adw::ComboRow::new();
    mode_row.set_title("Mode");
    mode_row.set_model(Some(&gtk::StringList::new(&["Local", "SSH"])));

    let ssh_host_row = adw::EntryRow::new();
    ssh_host_row.set_title("SSH Host (e.g. user@dell)");
    let local_path_row = adw::EntryRow::new();
    local_path_row.set_title("Local Binary Path");
    let remote_path_row = adw::EntryRow::new();
    remote_path_row.set_title("Remote Binary Path");

    let cfg = ui.config.borrow().clone();
    mode_row.set_selected(match cfg.mode {
        ConnectionMode::Local => 0,
        ConnectionMode::Ssh => 1,
    });
    ssh_host_row.set_text(&cfg.ssh_host);
    local_path_row.set_text(&cfg.bridge_path);
    remote_path_row.set_text(&cfg.remote_bridge_path);

    let sync_visibility = {
        let ssh_host_row = ssh_host_row.clone();
        let remote_path_row = remote_path_row.clone();
        let local_path_row = local_path_row.clone();
        move |is_ssh: bool| {
            ssh_host_row.set_visible(is_ssh);
            remote_path_row.set_visible(is_ssh);
            local_path_row.set_visible(!is_ssh);
        }
    };
    sync_visibility(cfg.mode == ConnectionMode::Ssh);
    {
        let sync_visibility = sync_visibility.clone();
        mode_row.connect_selected_notify(move |row| {
            sync_visibility(row.selected() == 1);
        });
    }

    conn_group.add(&mode_row);
    conn_group.add(&ssh_host_row);
    conn_group.add(&local_path_row);
    conn_group.add(&remote_path_row);
    content.append(&conn_group);

    let general_group = adw::PreferencesGroup::new();
    general_group.set_title("General");

    let preview_row = adw::ComboRow::new();
    preview_row.set_title("Preview Mode");
    preview_row.set_model(Some(&gtk::StringList::new(&[
        "Lightweight (Native)",
        "Full (WebKit HTML)",
    ])));
    preview_row.set_selected(match cfg.preview_mode {
        PreviewMode::Native => 0,
        PreviewMode::WebKit => 1,
    });

    let tray_row = adw::SwitchRow::new();
    tray_row.set_title("Show tray icon");
    tray_row.set_subtitle("Keep running in the system tray when closing the window");
    tray_row.set_active(cfg.show_tray_icon);

    let autostart_row = adw::SwitchRow::new();
    autostart_row.set_title("Launch at login");
    autostart_row.set_subtitle("Start automatically when you log in to your desktop");
    autostart_row.set_active(cfg.launch_at_login && crate::config::autostart_enabled_on_disk());

    general_group.add(&preview_row);
    general_group.add(&tray_row);
    general_group.add(&autostart_row);
    content.append(&general_group);

    let err_lbl = gtk::Label::new(None);
    err_lbl.set_xalign(0.0);
    err_lbl.set_wrap(true);
    err_lbl.add_css_class("error");
    err_lbl.set_visible(false);
    content.append(&err_lbl);

    if ui.cli_override {
        let hint = gtk::Label::new(Some(
            "Started with CLI connection override; applying changes saves them for future launches.",
        ));
        hint.set_xalign(0.0);
        hint.set_wrap(true);
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        content.append(&hint);
    }

    scroll.set_child(Some(&content));
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));

    let dlg_cancel = dialog.clone();
    cancel_btn.connect_clicked(move |_| {
        dlg_cancel.close();
    });

    let weak = Rc::downgrade(ui);
    let dlg_apply = dialog.clone();
    save_btn.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mode = if mode_row.selected() == 1 {
            ConnectionMode::Ssh
        } else {
            ConnectionMode::Local
        };
        let ssh_host = ssh_host_row.text().trim().to_string();
        if mode == ConnectionMode::Ssh {
            if let Err(msg) = validate_ssh_host(&ssh_host) {
                err_lbl.set_text(&msg);
                err_lbl.set_visible(true);
                return;
            }
        }
        let local_path = local_path_row.text().trim().to_string();
        let remote_path = remote_path_row.text().trim().to_string();
        let preview_mode = if preview_row.selected() == 1 {
            PreviewMode::WebKit
        } else {
            PreviewMode::Native
        };
        let show_tray_icon = tray_row.is_active();
        let launch_at_login = autostart_row.is_active();

        let prev = ui.config.borrow().clone();
        let mut next = prev.clone();
        next.mode = mode;
        next.ssh_host = ssh_host;
        next.bridge_path = if local_path.is_empty() {
            "gnome-clip-notes".to_string()
        } else {
            local_path
        };
        next.remote_bridge_path = if remote_path.is_empty() {
            "gnome-clip-notes".to_string()
        } else {
            remote_path
        };
        next.preview_mode = preview_mode;
        next.show_tray_icon = show_tray_icon;
        next.launch_at_login = launch_at_login;

        let autostart_changed = next.launch_at_login != prev.launch_at_login
            || (next.launch_at_login && next.show_tray_icon != prev.show_tray_icon);
        if autostart_changed {
            if let Err(msg) =
                crate::config::sync_autostart(next.launch_at_login, next.show_tray_icon)
            {
                err_lbl.set_text(&msg);
                err_lbl.set_visible(true);
                return;
            }
        }

        if let Err(msg) = next.save() {
            if autostart_changed {
                let _ = crate::config::sync_autostart(prev.launch_at_login, prev.show_tray_icon);
            }
            err_lbl.set_text(&msg);
            err_lbl.set_visible(true);
            return;
        }

        let connection_changed = next.mode != prev.mode
            || next.ssh_host != prev.ssh_host
            || next.bridge_path != prev.bridge_path
            || next.remote_bridge_path != prev.remote_bridge_path;
        let preview_changed = next.preview_mode != prev.preview_mode;
        let tray_changed = next.show_tray_icon != prev.show_tray_icon;

        *ui.config.borrow_mut() = next;

        if preview_changed {
            let mode_val = ui.config.borrow().preview_mode.as_str();
            ui.preview_mode_action.set_state(&mode_val.to_variant());
            refresh_preview(&ui);
        }
        if tray_changed {
            sync_tray_and_hold(&ui);
        }
        dlg_apply.close();
        if connection_changed {
            reconnect(&ui);
        }
    });

    dialog.present(Some(&ui.window));
}

fn schedule_search(ui: &Rc<ClientUi>) {
    if let Some(prev) = ui.debounce_source.borrow_mut().take() {
        prev.remove();
    }
    let weak = Rc::downgrade(ui);
    let source_id = glib::timeout_add_local_once(Duration::from_millis(200), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        ui.debounce_source.borrow_mut().take();
        fetch_items(&ui, false);
    });
    *ui.debounce_source.borrow_mut() = Some(source_id);
}

fn reset_filters(ui: &Rc<ClientUi>) {
    let prev = ui.suppress_filter_signal.replace(true);
    ui.filters.kinds.set_selected(0);
    ui.filters.date_controls.dates.set_selected(0);
    ui.filters.date_controls.from.set_text("");
    ui.filters.date_controls.until.set_text("");
    ui.filters.date_controls.from_row.set_visible(false);
    ui.filters.date_controls.until_row.set_visible(false);
    ui.filters.date_controls.date_hint.set_visible(false);
    ui.applied_date_range.set((0, 0));
    ui.filters.source.set_selected(0);
    ui.filters.pinned_filter.set_selected(0);
    ui.filters.classification_filters.clear();
    ui.suppress_filter_signal.set(prev);
    sync_filter_badge(ui);
    fetch_items(ui, false);
}

fn show_and_focus_inner(ui: &Rc<ClientUi>, explicit_token: Option<String>) {
    if let Some(src) = ui.hidden_fallback_source.borrow_mut().take() {
        src.remove();
    }
    let token = explicit_token.or_else(|| ui.activation_token.borrow_mut().take());
    if let Some(ref t) = token {
        ui.window.set_startup_id(t);
    }
    ui.window.unminimize();
    ui.window.set_visible(true);
    if let Some(ref t) = token {
        if let Some(surface) = ui.window.surface() {
            if let Ok(toplevel) = surface.downcast::<gtk::gdk::Toplevel>() {
                toplevel.set_startup_id(t);
            }
        }
    }
    ui.window.present();
}

fn cleanup_resources(ui: &ClientUi) {
    if let Some(src) = ui.debounce_source.borrow_mut().take() {
        src.remove();
    }
    if let Some(src) = ui.refresh_debounce_source.borrow_mut().take() {
        src.remove();
    }
    if let Some(src) = ui.hidden_fallback_source.borrow_mut().take() {
        src.remove();
    }
    if let Some(client) = ui.client.borrow_mut().take() {
        client.close();
    }
    ui.tray.borrow_mut().take();
    ui.hold_guard.borrow_mut().take();
}

fn perform_quit(ui: &Rc<ClientUi>) {
    ui.quitting.set(true);
    ui.allow_close_once.set(true);
    cleanup_resources(ui);
    ui.window.close();
    ui.app.quit();
}

fn request_quit(ui: &Rc<ClientUi>) {
    if !ui.dirty.get() {
        perform_quit(ui);
        return;
    }
    show_and_focus_inner(ui, None);
    let weak_after = Rc::downgrade(ui);
    guard_dirty_then(
        ui,
        || {},
        move || {
            if let Some(ui) = weak_after.upgrade() {
                perform_quit(&ui);
            }
        },
    );
}

fn sync_tray_and_hold(ui: &Rc<ClientUi>) {
    let want_tray = ui.config.borrow().show_tray_icon;
    if want_tray {
        if ui.tray.borrow().is_none() {
            let callbacks = crate::tray::TrayCallbacks {
                on_toggle: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            if ui.window.is_visible() {
                                ui.window.set_visible(false);
                            } else {
                                show_and_focus_inner(&ui, None);
                            }
                        }
                    })
                },
                on_open: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            show_and_focus_inner(&ui, None);
                        }
                    })
                },
                on_new_note: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            show_and_focus_inner(&ui, None);
                            let weak_after = Rc::downgrade(&ui);
                            guard_dirty_then(
                                &ui,
                                || {},
                                move || {
                                    if let Some(ui) = weak_after.upgrade() {
                                        start_new_note(&ui);
                                    }
                                },
                            );
                        }
                    })
                },
                on_settings: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            show_and_focus_inner(&ui, None);
                            if ui.window.visible_dialog().is_none() {
                                show_settings_dialog(&ui);
                            }
                        }
                    })
                },
                on_about: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            show_and_focus_inner(&ui, None);
                            if ui.window.visible_dialog().is_none() {
                                show_about_dialog(&ui);
                            }
                        }
                    })
                },
                on_quit: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move || {
                        if let Some(ui) = weak.upgrade() {
                            request_quit(&ui);
                        }
                    })
                },
                on_activation_token: {
                    let weak = Rc::downgrade(ui);
                    Rc::new(move |token| {
                        if let Some(ui) = weak.upgrade() {
                            *ui.activation_token.borrow_mut() = Some(token);
                        }
                    })
                },
            };

            match crate::tray::TrayHandle::spawn(callbacks) {
                Ok(handle) => {
                    *ui.tray.borrow_mut() = Some(handle);
                }
                Err(err) => {
                    eprintln!("[GnomeClipNotes Companion] Tray unavailable: {err}");
                }
            }
        }
        if ui.tray.borrow().is_some() && ui.hold_guard.borrow().is_none() {
            let guard = ui.app.hold();
            *ui.hold_guard.borrow_mut() = Some(guard);
        }
    } else {
        ui.tray.borrow_mut().take();
        ui.hold_guard.borrow_mut().take();
        if !ui.window.is_visible() {
            show_and_focus_inner(ui, None);
        }
    }
}

fn build_main_menu() -> gio::Menu {
    let menu = gio::Menu::new();

    let preview_section = gio::Menu::new();
    preview_section.append(
        Some("Lightweight (Native)"),
        Some("win.preview-mode::native"),
    );
    preview_section.append(Some("Full (WebKit HTML)"), Some("win.preview-mode::webkit"));
    menu.append_section(Some("Preview"), &preview_section);

    let conn_section = gio::Menu::new();
    conn_section.append(Some("Settings…"), Some("win.settings"));
    conn_section.append(Some("Reconnect"), Some("win.reconnect"));
    menu.append_section(Some("Connection"), &conn_section);

    let filter_section = gio::Menu::new();
    filter_section.append(Some("Clear Filters"), Some("win.clear-filters"));
    menu.append_section(None, &filter_section);

    let app_section = gio::Menu::new();
    app_section.append(Some("About GnomeClipNotes Companion"), Some("win.about"));
    app_section.append(Some("Quit"), Some("win.quit"));
    menu.append_section(None, &app_section);

    menu
}

pub struct CompanionController {
    ui: Rc<ClientUi>,
}

impl CompanionController {
    pub fn build(
        app: &adw::Application,
        initial_config: ClientConfig,
        cli_override: bool,
        start_hidden: bool,
    ) -> Self {
        let ui = build_ui(app, initial_config, cli_override);
        sync_tray_and_hold(&ui);
        reconnect(&ui);

        let can_start_hidden =
            start_hidden && ui.config.borrow().show_tray_icon && ui.tray.borrow().is_some();
        if can_start_hidden {
            ui.window.set_visible(false);
            let weak = Rc::downgrade(&ui);
            let src = glib::timeout_add_local_once(Duration::from_secs(3), move || {
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                ui.hidden_fallback_source.borrow_mut().take();
                let watcher_ready = ui
                    .tray
                    .borrow()
                    .as_ref()
                    .is_some_and(|t| t.is_watcher_active());
                if !ui.window.is_visible() && !watcher_ready {
                    show_and_focus_inner(&ui, None);
                }
            });
            *ui.hidden_fallback_source.borrow_mut() = Some(src);
        } else {
            show_and_focus_inner(&ui, None);
        }

        Self { ui }
    }

    pub fn show_and_focus(&self, activation_token: Option<String>) {
        show_and_focus_inner(&self.ui, activation_token);
    }

    pub fn toggle_window(&self, activation_token: Option<String>) {
        if self.ui.window.is_visible() {
            self.ui.window.set_visible(false);
        } else {
            show_and_focus_inner(&self.ui, activation_token);
        }
    }

    pub fn shutdown(&self) {
        cleanup_resources(&self.ui);
    }
}

fn build_ui(
    app: &adw::Application,
    initial_config: ClientConfig,
    cli_override: bool,
) -> Rc<ClientUi> {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("GnomeClipNotes Companion")
        .default_width(1060)
        .default_height(720)
        .width_request(440)
        .height_request(420)
        .build();
    window.set_icon_name(Some(gnome_clip_notes::COMPANION_APP_ID));

    let toast_overlay = adw::ToastOverlay::new();
    let split_view = adw::OverlaySplitView::builder()
        .min_sidebar_width(270.0)
        .max_sidebar_width(380.0)
        .sidebar_width_fraction(0.32)
        .show_sidebar(true)
        .build();
    toast_overlay.set_child(Some(&split_view));
    window.set_content(Some(&toast_overlay));

    // Responsive breakpoint for narrow windows
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        740.0,
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split_view, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(breakpoint);

    // ===== Left Sidebar =====
    let sidebar_view = adw::ToolbarView::new();
    let sidebar_header = adw::HeaderBar::new();

    let refresh_btn = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Refresh (Ctrl+R)"));
    sidebar_header.pack_start(&refresh_btn);

    let conn_btn = gtk::Button::new();
    conn_btn.add_css_class("flat");
    conn_btn.add_css_class("gcn-conn-pill");
    let conn_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let conn_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    conn_dot.set_valign(gtk::Align::Center);
    conn_dot.add_css_class("gcn-dot");
    let conn_caption = gtk::Label::new(Some(&initial_config.connection_summary()));
    conn_caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
    conn_box.append(&conn_dot);
    conn_box.append(&conn_caption);
    conn_btn.set_child(Some(&conn_box));
    sidebar_header.set_title_widget(Some(&conn_btn));

    let main_menu_btn = gtk::MenuButton::new();
    main_menu_btn.set_icon_name("open-menu-symbolic");
    main_menu_btn.set_tooltip_text(Some("Main Menu"));
    main_menu_btn.set_menu_model(Some(&build_main_menu()));
    sidebar_header.pack_end(&main_menu_btn);
    sidebar_view.add_top_bar(&sidebar_header);

    let sidebar_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    sidebar_body.add_css_class("gcn-sidebar-panel");

    let folder_dropdown = gtk::DropDown::from_strings(&["All Notes (0)"]);
    folder_dropdown.set_hexpand(true);
    sidebar_body.append(&folder_dropdown);

    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Search notes… (Ctrl+F)"));
    search_entry.set_hexpand(true);
    let filter_btn = gtk::MenuButton::new();
    filter_btn.set_label("Filters");
    filter_btn.set_tooltip_text(Some("Filters"));
    let filters = gnome_clip_notes::shared_ui::build_filter_popover(&window, "companion-filter");
    filter_btn.set_popover(Some(&filters.popover));
    search_row.append(&search_entry);
    search_row.append(&filter_btn);
    sidebar_body.append(&search_row);

    let list_stack = gtk::Stack::new();
    list_stack.set_vexpand(true);

    let list_box = gtk::ListBox::new();
    list_box.set_selection_mode(gtk::SelectionMode::Single);
    list_box.add_css_class("navigation-sidebar");
    let load_more_btn = gtk::Button::with_label("Load More");
    load_more_btn.set_visible(false);
    set_margins(&load_more_btn, 6);
    let list_container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    list_container.append(&list_box);
    list_container.append(&load_more_btn);
    let list_scroll = gtk::ScrolledWindow::builder()
        .child(&list_container)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    list_stack.add_named(&list_scroll, Some("list"));

    let empty_page = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title("No notes yet")
        .description("Create a new note to get started.")
        .build();
    empty_page.add_css_class("compact");
    list_stack.add_named(&empty_page, Some("empty"));

    let disconnected_retry_btn = gtk::Button::with_label("Reconnect");
    disconnected_retry_btn.add_css_class("pill");
    disconnected_retry_btn.add_css_class("suggested-action");
    disconnected_retry_btn.set_halign(gtk::Align::Center);
    let disconnected_page = adw::StatusPage::builder()
        .icon_name("network-offline-symbolic")
        .title("Disconnected")
        .description("Check connection settings and reconnect.")
        .child(&disconnected_retry_btn)
        .build();
    disconnected_page.add_css_class("compact");
    list_stack.add_named(&disconnected_page, Some("disconnected"));

    sidebar_body.append(&list_stack);
    sidebar_view.set_content(Some(&sidebar_body));

    let sidebar_footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    sidebar_footer.add_css_class("gcn-sidebar-footer");
    let sidebar_count_lbl = gtk::Label::new(Some("0 notes"));
    sidebar_count_lbl.set_xalign(0.0);
    sidebar_count_lbl.set_hexpand(true);
    sidebar_count_lbl.add_css_class("dim-label");
    sidebar_count_lbl.add_css_class("caption");
    let sidebar_clear_btn = gtk::Button::with_label("Clear");
    sidebar_clear_btn.add_css_class("flat");
    sidebar_clear_btn.add_css_class("caption");
    sidebar_clear_btn.set_visible(false);
    sidebar_footer.append(&sidebar_count_lbl);
    sidebar_footer.append(&sidebar_clear_btn);
    sidebar_view.add_bottom_bar(&sidebar_footer);

    split_view.set_sidebar(Some(&sidebar_view));

    // ===== Right Content Pane =====
    let content_view = adw::ToolbarView::new();
    let content_header = adw::HeaderBar::new();

    let sidebar_toggle = gtk::ToggleButton::new();
    sidebar_toggle.set_icon_name("sidebar-show-symbolic");
    sidebar_toggle.set_tooltip_text(Some("Toggle Sidebar (F9)"));
    sidebar_toggle.set_active(split_view.shows_sidebar());
    split_view
        .bind_property("show-sidebar", &sidebar_toggle, "active")
        .bidirectional()
        .sync_create()
        .build();
    content_header.pack_start(&sidebar_toggle);

    let new_btn = gtk::Button::from_icon_name("document-new-symbolic");
    new_btn.set_tooltip_text(Some("New Note (Ctrl+N)"));
    content_header.pack_start(&new_btn);

    let editor_title_widget = adw::WindowTitle::new("GnomeClipNotes Companion", "");
    content_header.set_title_widget(Some(&editor_title_widget));

    let note_menu_btn = gtk::MenuButton::new();
    note_menu_btn.set_icon_name("view-more-symbolic");
    note_menu_btn.set_tooltip_text(Some("Note Actions"));
    let note_menu = gio::Menu::new();
    let note_ops = gio::Menu::new();
    note_ops.append(Some("Rename…"), Some("win.rename-note"));
    let move_submenu = gio::Menu::new();
    note_ops.append_submenu(Some("Move to Folder"), &move_submenu);
    note_ops.append(Some("Details…"), Some("win.note-details"));
    note_menu.append_section(None, &note_ops);
    let trash_section = gio::Menu::new();
    note_menu.append_section(None, &trash_section);
    note_menu_btn.set_menu_model(Some(&note_menu));
    note_menu_btn.set_sensitive(false);

    let save_btn = gtk::Button::new();
    let save_content = adw::ButtonContent::new();
    save_content.set_icon_name("document-save-symbolic");
    save_content.set_label("Save");
    save_btn.set_child(Some(&save_content));
    save_btn.set_tooltip_text(Some("Save Note (Ctrl+S)"));
    save_btn.set_sensitive(false);

    let copy_btn = gtk::Button::from_icon_name("edit-copy-symbolic");
    copy_btn.set_tooltip_text(Some("Copy Note to Clipboard"));
    copy_btn.set_sensitive(false);

    content_header.pack_end(&note_menu_btn);
    content_header.pack_end(&save_btn);
    content_header.pack_end(&copy_btn);
    content_view.add_top_bar(&content_header);

    let banner = adw::Banner::new("Offline");
    banner.set_button_label(Some("Reconnect"));
    banner.set_revealed(false);
    content_view.add_top_bar(&banner);

    let content_stack = gtk::Stack::new();
    content_stack.set_vexpand(true);

    let placeholder_page = adw::StatusPage::builder()
        .icon_name("document-edit-symbolic")
        .title("Select a Note")
        .description("Choose a note from the list or press Ctrl+N to create one.")
        .build();
    content_stack.add_named(&placeholder_page, Some("placeholder"));

    let editor_outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    editor_outer.add_css_class("view");
    let workspace = gnome_clip_notes::shared_ui::build_editor_workspace();
    editor_outer.append(&workspace.switcher);
    workspace.container.set_vexpand(true);
    editor_outer.append(&workspace.container);

    content_stack.add_named(&editor_outer, Some("editor"));
    content_view.set_content(Some(&content_stack));
    split_view.set_content(Some(&content_view));

    // ===== Actions =====
    let preview_mode_action = gio::SimpleAction::new_stateful(
        "preview-mode",
        Some(glib::VariantTy::STRING),
        &initial_config.preview_mode.as_str().to_variant(),
    );
    let settings_action = gio::SimpleAction::new("settings", None);
    let reconnect_action = gio::SimpleAction::new("reconnect", None);
    let clear_filters_action = gio::SimpleAction::new("clear-filters", None);
    let about_action = gio::SimpleAction::new("about", None);
    let quit_action = gio::SimpleAction::new("quit", None);
    let rename_action = gio::SimpleAction::new("rename-note", None);
    let details_action = gio::SimpleAction::new("note-details", None);
    let trash_action = gio::SimpleAction::new("trash-note", None);
    let move_to_action = gio::SimpleAction::new("move-note-to", Some(glib::VariantTy::INT64));
    let noop_action = gio::SimpleAction::new("noop-disabled", None);
    noop_action.set_enabled(false);

    for act in [
        &preview_mode_action,
        &settings_action,
        &reconnect_action,
        &clear_filters_action,
        &about_action,
        &quit_action,
        &rename_action,
        &details_action,
        &trash_action,
        &move_to_action,
        &noop_action,
    ] {
        window.add_action(act);
    }

    let ui = Rc::new(ClientUi {
        app: app.clone(),
        window: window.clone(),
        toast_overlay,
        split_view,
        banner,
        tray: RefCell::new(None),
        hold_guard: RefCell::new(None),
        activation_token: RefCell::new(None),
        hidden_fallback_source: RefCell::new(None),
        quitting: Cell::new(false),
        config: RefCell::new(initial_config),
        cli_override,
        client: RefCell::new(None),
        status: Cell::new(ConnectionStatus::Connecting),
        conn_dot,
        conn_caption,
        conn_btn,
        folder_dropdown,
        folder_ids: RefCell::new(vec![None]),
        folders: RefCell::new(Vec::new()),
        selected_folder_id: Cell::new(None),
        suppress_folder_signal: Cell::new(false),
        search_entry,
        filter_btn,
        filters,
        applied_date_range: Cell::new((0, 0)),
        source_values: RefCell::new(Vec::new()),
        suppress_filter_signal: Cell::new(false),
        list_stack,
        list_box,
        load_more_btn,
        sidebar_count_lbl,
        sidebar_clear_btn,
        empty_page,
        disconnected_page,
        displayed_items: RefCell::new(Vec::new()),
        next_offset: Cell::new(0),
        has_more: Cell::new(false),
        suppress_list_select: Cell::new(false),
        search_generation: Cell::new(0),
        read_generation: Cell::new(0),
        debounce_source: RefCell::new(None),
        refresh_debounce_source: RefCell::new(None),
        content_stack,
        editor_title_widget,
        workspace,
        webkit_preview: RefCell::new(None),
        save_btn,
        copy_btn,
        note_menu_btn,
        move_submenu,
        trash_section,
        active_note: RefCell::new(None),
        dirty: Cell::new(false),
        suppress_buffer_sync: Cell::new(false),
        saving: Cell::new(false),
        allow_close_once: Cell::new(false),
        preview_mode_action,
        rename_action,
        details_action,
        trash_action,
        move_to_action,
    });

    // ===== Wire Signals =====
    {
        let weak = Rc::downgrade(&ui);
        ui.preview_mode_action
            .connect_activate(move |action, param| {
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                let Some(value) = param.and_then(|v| v.str()) else {
                    return;
                };
                let mode = PreviewMode::from_action_value(value);
                action.set_state(&mode.as_str().to_variant());
                ui.config.borrow_mut().preview_mode = mode;
                if let Err(err) = ui.config.borrow().save() {
                    toast(&ui, &format!("Could not save preference: {err}"));
                }
                refresh_preview(&ui);
            });
    }

    {
        let weak = Rc::downgrade(&ui);
        settings_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                show_settings_dialog(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.conn_btn.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                show_settings_dialog(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        reconnect_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                reconnect(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.banner.connect_button_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                reconnect(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        disconnected_retry_btn.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                reconnect(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        clear_filters_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                reset_filters(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        about_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                show_about_dialog(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        quit_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                request_quit(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.sidebar_clear_btn.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.search_entry.set_text("");
                reset_filters(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.clear_filters.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                reset_filters(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.rename_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                show_rename_dialog(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.details_action.connect_activate(move |_, _| {
            if let Some(ui) = weak.upgrade() {
                show_details_dialog(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.move_to_action.connect_activate(move |_, param| {
            let (Some(ui), Some(folder_id)) = (weak.upgrade(), param.and_then(|v| v.get::<i64>()))
            else {
                return;
            };
            move_active_note(&ui, folder_id, false);
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.trash_action.connect_activate(move |_, _| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let trash_id = find_trash_folder(&ui.folders.borrow()).map(|f| f.id);
            if let Some(trash_id) = trash_id {
                move_active_note(&ui, trash_id, true);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        new_btn.connect_clicked(move |_| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let weak_after = Rc::downgrade(&ui);
            guard_dirty_then(
                &ui,
                || {},
                move || {
                    if let Some(ui) = weak_after.upgrade() {
                        start_new_note(&ui);
                    }
                },
            );
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        refresh_btn.connect_clicked(move |_| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if ui.status.get() == ConnectionStatus::Online {
                fetch_folders_and_filters(&ui);
                fetch_items(&ui, false);
            } else {
                reconnect(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.folder_dropdown.connect_selected_notify(move |dd| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if ui.suppress_folder_signal.get() {
                return;
            }
            let fid = ui
                .folder_ids
                .borrow()
                .get(dd.selected() as usize)
                .copied()
                .flatten();
            ui.selected_folder_id.set(fid);
            fetch_items(&ui, false);
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.search_entry.connect_search_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                schedule_search(&ui);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.filters.kinds.connect_selected_notify(move |_| {
            if let Some(ui) = weak.upgrade() {
                if !ui.suppress_filter_signal.get() {
                    fetch_items(&ui, false);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters
            .date_controls
            .dates
            .connect_selected_notify(move |dd| {
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                let custom = dd.selected() == 5;
                ui.filters.date_controls.from_row.set_visible(custom);
                ui.filters.date_controls.until_row.set_visible(custom);
                if !ui.suppress_filter_signal.get() {
                    let _ = ui.filters.date_controls.apply_to(&ui.applied_date_range);
                    fetch_items(&ui, false);
                }
            });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.date_controls.from.connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                if ui.filters.date_controls.dates.selected() == 5
                    && !ui.suppress_filter_signal.get()
                {
                    schedule_search(&ui);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.date_controls.until.connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                if ui.filters.date_controls.dates.selected() == 5
                    && !ui.suppress_filter_signal.get()
                {
                    schedule_search(&ui);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.source.connect_selected_notify(move |_| {
            if let Some(ui) = weak.upgrade() {
                if !ui.suppress_filter_signal.get() {
                    fetch_items(&ui, false);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.pinned_filter.connect_selected_notify(move |_| {
            if let Some(ui) = weak.upgrade() {
                if !ui.suppress_filter_signal.get() {
                    fetch_items(&ui, false);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.filters.classification_filters.connect_changed(move || {
            if let Some(ui) = weak.upgrade() {
                if !ui.suppress_filter_signal.get() {
                    schedule_search(&ui);
                }
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.load_more_btn.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                fetch_items(&ui, true);
            }
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.list_box.connect_row_selected(move |_, row| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if ui.suppress_list_select.get() {
                return;
            }
            let Some(row) = row else {
                return;
            };
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let item = ui.displayed_items.borrow().get(idx as usize).cloned();
            let Some(item) = item else {
                return;
            };
            if ui.active_note.borrow().as_ref().and_then(|n| n.id) == Some(item.id) {
                return;
            }
            let weak_open = Rc::downgrade(&ui);
            let weak_cancel = Rc::downgrade(&ui);
            guard_dirty_then(
                &ui,
                move || {
                    if let Some(ui) = weak_cancel.upgrade() {
                        reselect_active_row(&ui);
                    }
                },
                move || {
                    if let Some(ui) = weak_open.upgrade() {
                        open_note(&ui, item.id, item.folder_name.clone());
                    }
                },
            );
        });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.workspace.buffer.connect_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                if !ui.suppress_buffer_sync.get() {
                    sync_editor_chrome(&ui);
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.workspace
            .stack
            .connect_visible_child_name_notify(move |_| {
                if let Some(ui) = weak.upgrade() {
                    refresh_preview(&ui);
                }
            });
    }

    {
        let weak = Rc::downgrade(&ui);
        ui.save_btn.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                save_active_note(&ui, None);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.copy_btn.connect_clicked(move |_| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let text = current_buffer_text(&ui);
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(&text);
                toast(&ui, "Copied to clipboard");
            }
        });
    }

    // Window-level shortcuts
    let win_keys = gtk::EventControllerKey::new();
    win_keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let weak = Rc::downgrade(&ui);
        win_keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(ui) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let ctrl = mods.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            if ctrl && key == gtk::gdk::Key::q {
                request_quit(&ui);
                return glib::Propagation::Stop;
            }
            if ctrl && key == gtk::gdk::Key::s {
                if ui.save_btn.is_sensitive() {
                    save_active_note(&ui, None);
                }
                return glib::Propagation::Stop;
            }
            if ctrl && key == gtk::gdk::Key::n {
                let weak_after = Rc::downgrade(&ui);
                guard_dirty_then(
                    &ui,
                    || {},
                    move || {
                        if let Some(ui) = weak_after.upgrade() {
                            start_new_note(&ui);
                        }
                    },
                );
                return glib::Propagation::Stop;
            }
            if ctrl && (key == gtk::gdk::Key::f || key == gtk::gdk::Key::k) {
                if !ui.split_view.shows_sidebar() {
                    ui.split_view.set_show_sidebar(true);
                }
                ui.search_entry.grab_focus();
                return glib::Propagation::Stop;
            }
            if ctrl && key == gtk::gdk::Key::r {
                if ui.status.get() == ConnectionStatus::Online {
                    fetch_folders_and_filters(&ui);
                    fetch_items(&ui, false);
                } else {
                    reconnect(&ui);
                }
                return glib::Propagation::Stop;
            }
            if key == gtk::gdk::Key::F2 && ui.rename_action.is_enabled() {
                show_rename_dialog(&ui);
                return glib::Propagation::Stop;
            }
            if key == gtk::gdk::Key::F9 {
                ui.split_view
                    .set_show_sidebar(!ui.split_view.shows_sidebar());
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(win_keys);

    // Close guard + safe close-to-tray + clean bridge shutdown
    {
        let weak = Rc::downgrade(&ui);
        window.connect_close_request(move |win| {
            let Some(ui) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if ui.quitting.get() || ui.allow_close_once.get() {
                cleanup_resources(&ui);
                return glib::Propagation::Proceed;
            }
            let can_hide = ui.config.borrow().show_tray_icon
                && ui
                    .tray
                    .borrow()
                    .as_ref()
                    .is_some_and(|t| t.is_watcher_active());
            if can_hide {
                win.set_visible(false);
                return glib::Propagation::Stop;
            }
            if !ui.dirty.get() {
                cleanup_resources(&ui);
                return glib::Propagation::Proceed;
            }
            let weak_after = Rc::downgrade(&ui);
            let win_clone = win.clone();
            guard_dirty_then(
                &ui,
                || {},
                move || {
                    if let Some(ui) = weak_after.upgrade() {
                        ui.allow_close_once.set(true);
                        win_clone.close();
                    }
                },
            );
            glib::Propagation::Stop
        });
    }

    {
        let owner = RefCell::new(Some(Rc::clone(&ui)));
        window.connect_destroy(move |_| {
            if let Some(ui) = owner.borrow_mut().take() {
                cleanup_resources(&ui);
            }
        });
    }

    ui
}
