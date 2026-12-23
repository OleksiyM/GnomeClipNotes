use crate::i18n::{ntrf, tr, trf};
use adw::prelude::*;
use std::{cell::RefCell, rc::Rc};

pub fn format_date(time: i64) -> String {
    if time <= 0 {
        return "—".to_string();
    }
    glib::DateTime::from_unix_local(time)
        .and_then(|d| d.format("%b %e, %Y · %H:%M"))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "—".to_string())
}

pub fn format_content_length_counts(chars: usize, words: usize) -> String {
    // Independent quantities need independent plural selection. These are two
    // complete statistics, not pieces of a grammatical sentence.
    let characters = ntrf("{count} character", "{count} characters", chars as u64, &[]);
    let words = ntrf("{count} word", "{count} words", words as u64, &[]);
    trf(
        "{characters} · {words}",
        &[("characters", &characters), ("words", &words)],
    )
}

pub fn format_content_length(content: &str) -> String {
    format_content_length_counts(content.chars().count(), content.split_whitespace().count())
}

pub fn continuation(line: &str) -> (String, usize) {
    let indent: String = line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let rest = &line[indent.len()..];
    for marker in ["- [ ] ", "- [x] ", "- ", "* ", "+ "] {
        if let Some(body) = rest.strip_prefix(marker) {
            return if body.trim().is_empty() {
                (String::new(), line.chars().count())
            } else {
                (
                    format!(
                        "{indent}{}",
                        if marker.starts_with("- [") {
                            "- [ ] "
                        } else {
                            marker
                        }
                    ),
                    0,
                )
            };
        }
    }
    if let Some((number, body)) = rest.split_once(". ") {
        if let Ok(n) = number.parse::<u64>() {
            return if body.trim().is_empty() {
                (String::new(), line.chars().count())
            } else {
                (format!("{indent}{}. ", n.saturating_add(1)), 0)
            };
        }
    }
    (indent, 0)
}

pub struct ItemDetailsData {
    pub title: String,
    pub source: String,
    pub origin: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub copied_at: i64,
    pub pinned_at: i64,
    pub char_count: usize,
    pub word_count: usize,
    pub extra_rows: Vec<(String, String, &'static str)>,
}

fn add_property_row(group: &adw::PreferencesGroup, title: &str, value: &str, icon_name: &str) {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(value)
        .subtitle_selectable(true)
        .subtitle_lines(0)
        .build();
    row.add_css_class("property");
    row.set_use_markup(false);
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.add_css_class("dim-label");
    row.add_prefix(&icon);
    group.add(&row);
}

pub fn build_item_details_dialog(data: &ItemDetailsData) -> adw::Dialog {
    let group = adw::PreferencesGroup::new();
    group.set_valign(gtk::Align::Start);
    group.set_widget_name("item-details-properties");

    let source_value = if data.source.is_empty() {
        tr("Unknown")
    } else {
        data.source.clone()
    };
    let (origin_value, origin_icon) = if data.origin == "manual" {
        (tr("Note"), "document-edit-symbolic")
    } else {
        (tr("Clipboard"), "edit-paste-symbolic")
    };

    add_property_row(&group, &tr("Source"), &source_value, "computer-symbolic");
    add_property_row(&group, &tr("Origin"), &origin_value, origin_icon);
    add_property_row(
        &group,
        &tr("Created"),
        &format_date(data.created_at),
        "document-open-recent-symbolic",
    );
    add_property_row(
        &group,
        &tr("Edited"),
        &format_date(data.updated_at),
        "document-open-recent-symbolic",
    );
    add_property_row(
        &group,
        &tr("Last Copied"),
        &format_date(data.copied_at),
        "document-open-recent-symbolic",
    );
    if data.pinned_at > 0 {
        add_property_row(
            &group,
            &tr("Pinned At"),
            &format_date(data.pinned_at),
            "view-pin-symbolic",
        );
    }
    add_property_row(
        &group,
        &tr("Length"),
        &format_content_length_counts(data.char_count, data.word_count),
        "format-justify-left-symbolic",
    );

    let content_widget: gtk::Widget = if data.extra_rows.is_empty() {
        group.set_margin_top(20);
        group.set_margin_bottom(20);
        group.set_margin_start(20);
        group.set_margin_end(20);
        group.upcast()
    } else {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 16);
        body.set_margin_top(20);
        body.set_margin_bottom(20);
        body.set_margin_start(20);
        body.set_margin_end(20);
        body.append(&group);

        let extra_group = adw::PreferencesGroup::new();
        extra_group.set_valign(gtk::Align::Start);
        for (title, value, icon_name) in &data.extra_rows {
            add_property_row(&extra_group, title, value, icon_name);
        }
        body.append(&extra_group);
        body.upcast()
    };

    let clamp = adw::Clamp::builder()
        .maximum_size(460)
        .tightening_threshold(360)
        .child(&content_widget)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(
        &tr("Item Details"),
        &data.title,
    )));
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(620)
            .build(),
    ));

    let dialog = adw::Dialog::builder()
        .title(tr("Item Details"))
        .content_width(460)
        .child(&toolbar)
        .build();
    dialog.set_widget_name("item-details");
    dialog
}

pub struct FilterPopoverControls {
    pub popover: gtk::Popover,
    pub kinds: gtk::DropDown,
    pub date_controls: crate::date_picker::DateFilterControls,
    pub source_names: gtk::StringList,
    pub source: gtk::DropDown,
    pub pinned_filter: gtk::DropDown,
    pub classification_filters: Rc<crate::classification_filters::Filters>,
    pub clear_filters: gtk::Button,
}

pub fn build_filter_popover(
    window: &adw::ApplicationWindow,
    prefix: &str,
) -> FilterPopoverControls {
    let popover = gtk::Popover::new();
    popover.set_widget_name(&format!("{prefix}-popover"));
    // On Wayland the outer popover can lose outside-click dismissal after a
    // nested GtkDropDown closes. GTK may redirect a main-surface event to the
    // popover itself, so handle it on both widgets. Popup-surface events still
    // belong to GTK; the dismissing click must not activate content underneath.
    for owner in [
        window.clone().upcast::<gtk::Widget>(),
        popover.clone().upcast::<gtk::Widget>(),
    ] {
        let outside_click = gtk::EventControllerLegacy::new();
        outside_click.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let window = window.downgrade();
            let popover = popover.downgrade();
            outside_click.connect_event(move |_, event| {
                if !matches!(
                    event.event_type(),
                    gtk::gdk::EventType::ButtonPress | gtk::gdk::EventType::TouchBegin
                ) {
                    return glib::Propagation::Proceed;
                }
                if let (Some(window), Some(popover)) = (window.upgrade(), popover.upgrade()) {
                    if popover.is_visible() && event.surface() == window.surface() {
                        popover.popdown();
                        return glib::Propagation::Stop;
                    }
                }
                glib::Propagation::Proceed
            });
        }
        owner.add_controller(outside_click);
    }

    let filters = gtk::Box::new(gtk::Orientation::Vertical, 12);
    filters.set_width_request(280);
    filters.set_margin_top(12);
    filters.set_margin_bottom(12);
    filters.set_margin_start(12);
    filters.set_margin_end(12);

    let filter_title = gtk::Label::new(Some(&tr("Filter Items")));
    filter_title.add_css_class("heading");
    filter_title.set_xalign(0.0);
    filters.append(&filter_title);

    let kinds = gtk::DropDown::from_strings(&[&tr("All types"), &tr("Text"), &tr("Links")]);
    kinds.set_widget_name(&format!("{prefix}-kind"));
    filters.append(&kinds);

    let date_controls = crate::date_picker::DateFilterControls::new(prefix);
    filters.append(&date_controls.dates);
    filters.append(&date_controls.from_row);
    filters.append(&date_controls.until_row);
    filters.append(&date_controls.date_hint);

    let source_names = gtk::StringList::new(&[&tr("All apps")]);
    let source = gtk::DropDown::builder()
        .model(&source_names)
        .enable_search(true)
        .build();
    source.set_widget_name(&format!("{prefix}-source"));
    filters.append(&source);

    let pinned_filter =
        gtk::DropDown::from_strings(&[&tr("All items"), &tr("Pinned only"), &tr("Unpinned only")]);
    pinned_filter.set_widget_name(&format!("{prefix}-pinned"));
    filters.append(&pinned_filter);

    let classification_filters = crate::classification_filters::Filters::new();
    filters.append(&classification_filters.widget);

    let clear_filters = gtk::Button::with_label(&tr("Clear filters"));
    let clear_name = if prefix == "library-filter" {
        "library-clear-filters".to_string()
    } else {
        format!("{prefix}-clear")
    };
    clear_filters.set_widget_name(&clear_name);
    clear_filters.add_css_class("flat");
    filters.append(&clear_filters);

    let filter_scroll = gtk::ScrolledWindow::builder()
        .child(&filters)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_width(true)
        .max_content_height(480)
        .propagate_natural_height(true)
        .build();
    popover.set_child(Some(&filter_scroll));

    FilterPopoverControls {
        popover,
        kinds,
        date_controls,
        source_names,
        source,
        pinned_filter,
        classification_filters,
        clear_filters,
    }
}

pub struct AboutConfig {
    pub icon_name: String,
    pub app_name: String,
    pub description: String,
}

pub fn build_about_dialog(config: &AboutConfig) -> adw::Dialog {
    build_about_dialog_with_check(config, crate::release_check::check)
}

pub fn build_about_dialog_with_check<F, Fut>(config: &AboutConfig, check_release: F) -> adw::Dialog
where
    F: Fn() -> Fut + 'static,
    Fut: std::future::Future<Output = crate::release_check::Outcome> + 'static,
{
    let dialog = adw::Dialog::builder()
        .title(tr("About"))
        .content_width(460)
        .content_height(620)
        .build();
    dialog.set_widget_name("about-dialog");
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    content.set_margin_top(20);
    content.set_margin_bottom(20);
    content.set_margin_start(20);
    content.set_margin_end(20);
    let identity = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let icon = gtk::Image::from_icon_name(&config.icon_name);
    icon.set_pixel_size(48);
    identity.append(&icon);
    let name = gtk::Label::new(Some(&config.app_name));
    name.add_css_class("title-1");
    name.set_wrap(true);
    name.set_justify(gtk::Justification::Center);
    identity.append(&name);
    let version = gtk::Label::new(Some(&trf(
        "Version {version}",
        &[("version", env!("CARGO_PKG_VERSION"))],
    )));
    version.add_css_class("dim-label");
    identity.append(&version);
    let status = gtk::Label::builder()
        .wrap(true)
        .justify(gtk::Justification::Center)
        .visible(false)
        .build();
    status.set_widget_name("update-status");
    identity.append(&status);
    let description = gtk::Label::new(Some(&config.description));
    description.set_wrap(true);
    description.set_justify(gtk::Justification::Center);
    description.add_css_class("dim-label");
    identity.append(&description);
    content.append(&identity);
    let actions = gtk::Box::new(gtk::Orientation::Vertical, 8);
    actions.set_halign(gtk::Align::Center);
    let check = gtk::Button::with_label(&tr("Check for Updates"));
    check.add_css_class("pill");
    check.set_tooltip_text(Some(&tr("Checks GitHub for a public release only when requested. Notes and clipboard contents are never sent.")));
    let release = gtk::Button::with_label(&tr("View Release"));
    check.set_widget_name("check-for-updates");
    release.set_widget_name("view-release");
    release.add_css_class("suggested-action");
    release.set_visible(false);
    actions.append(&check);
    actions.append(&release);
    content.append(&actions);
    let toast_overlay = adw::ToastOverlay::new();
    let links = adw::PreferencesGroup::new();
    for (title, uri) in [
        (tr("Website"), crate::release_check::WEBSITE),
        ("GitHub".into(), crate::release_check::REPOSITORY),
        ("X".into(), "https://x.com/oleksiyML"),
    ] {
        let row = adw::ActionRow::builder()
            .title(title)
            .activatable(true)
            .build();
        row.add_suffix(&gtk::Image::from_icon_name("adw-external-link-symbolic"));
        let weak_dialog = dialog.downgrade();
        let weak_toast = toast_overlay.downgrade();
        row.connect_activated(move |_| {
            if let (Some(dialog), Some(toast)) = (weak_dialog.upgrade(), weak_toast.upgrade()) {
                open_about_link(&dialog, &toast, uri);
            }
        });
        links.add(&row);
    }
    content.append(&links);
    let legal_group = adw::PreferencesGroup::new();
    let legal = adw::ActionRow::builder()
        .title(tr("Legal"))
        .subtitle("MIT License")
        .activatable(true)
        .build();
    legal.set_widget_name("about-legal");
    legal.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let weak_dialog = dialog.downgrade();
    legal.connect_activated(move |_| {
        if let Some(parent) = weak_dialog.upgrade() {
            let license = adw::Dialog::builder()
                .title(tr("Legal"))
                .content_width(520)
                .content_height(480)
                .build();
            license.set_widget_name("about-license");
            let text = gtk::Label::new(Some(include_str!("../LICENSE")));
            text.set_wrap(true);
            text.set_selectable(true);
            text.set_xalign(0.0);
            text.set_margin_top(24);
            text.set_margin_bottom(24);
            text.set_margin_start(24);
            text.set_margin_end(24);
            let toolbar = adw::ToolbarView::new();
            toolbar.add_top_bar(&adw::HeaderBar::new());
            toolbar.set_content(Some(
                &gtk::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .child(&text)
                    .build(),
            ));
            license.set_child(Some(&toolbar));
            license.present(Some(&parent));
        }
    });
    legal_group.add(&legal);
    content.append(&legal_group);
    toolbar.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&content)
            .build(),
    ));
    toast_overlay.set_child(Some(&toolbar));
    dialog.set_child(Some(&toast_overlay));
    let destination = Rc::new(RefCell::new(None::<String>));
    let destination_open = destination.clone();
    let weak_dialog = dialog.downgrade();
    let weak_toast = toast_overlay.downgrade();
    release.connect_clicked(move |_| {
        let Some(uri) = destination_open.borrow().clone() else {
            return;
        };
        if let (Some(dialog), Some(toast)) = (weak_dialog.upgrade(), weak_toast.upgrade()) {
            open_about_link(&dialog, &toast, &uri);
        }
    });
    let job = Rc::new(RefCell::new(None::<glib::JoinHandle<()>>));
    let job_click = job.clone();
    check.connect_clicked(move |btn| {
        btn.set_sensitive(false);
        release.set_visible(false);
        destination.replace(None);
        status.set_visible(true);
        status.set_label(&tr("Checking for updates…"));
        let (btn, release, status, destination) = (
            btn.clone(),
            release.clone(),
            status.clone(),
            destination.clone(),
        );
        let request = check_release();
        job_click.replace(Some(glib::spawn_future_local(async move {
            use crate::release_check::Outcome;
            let text = match request.await {
                Outcome::Current => tr("Up to date"),
                Outcome::NewerBuild => tr("This build is newer than the latest public release."),
                Outcome::Available(version) => {
                    destination.replace(crate::release_check::release_url(&version));
                    release.set_visible(true);
                    trf("Update available: {version}", &[("version", &version)])
                }
                Outcome::NoRelease => {
                    tr("No public release found. The repository may not be available yet.")
                }
                Outcome::RateLimited => {
                    tr("GitHub refused or limited this request. Try again later.")
                }
                Outcome::Invalid => tr("GitHub returned unexpected release information."),
                Outcome::Failed => {
                    tr("Could not check for updates. Check your connection and try again.")
                }
                Outcome::Timeout => tr("The update check timed out. Try again later."),
            };
            status.set_label(&text);
            btn.set_sensitive(true);
        })));
    });
    dialog.connect_closed(move |_| {
        if let Some(job) = job.borrow_mut().take() {
            job.abort();
        }
    });
    dialog
}

fn open_about_link(dialog: &adw::Dialog, toast: &adw::ToastOverlay, uri: &str) {
    let parent = dialog
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok());
    let weak_toast = toast.downgrade();
    gtk::UriLauncher::new(uri).launch(parent.as_ref(), None::<&gio::Cancellable>, move |result| {
        if result.is_err() {
            if let Some(overlay) = weak_toast.upgrade() {
                overlay.add_toast(adw::Toast::new(&tr(
                    "Could not open the link in your browser.",
                )));
            }
        }
    });
}

pub struct EditorWorkspace {
    pub container: gtk::Box,
    pub switcher: gtk::StackSwitcher,
    pub stack: gtk::Stack,
    pub buffer: gtk::TextBuffer,
    pub text_view: gtk::TextView,
    pub preview_host: gtk::Box,
    pub status_label: gtk::Label,
}

impl EditorWorkspace {
    pub fn current_text(&self) -> String {
        self.buffer
            .text(&self.buffer.start_iter(), &self.buffer.end_iter(), false)
            .to_string()
    }

    pub fn update_status(&self) {
        let text = self.current_text();
        self.status_label.set_text(&format_content_length(&text));
    }

    pub fn render_preview(
        &self,
        markdown: &str,
        window: &adw::ApplicationWindow,
        factory: Option<&crate::PreviewFactory>,
        webkit_slot: &RefCell<Option<crate::Preview>>,
    ) {
        if let Some(factory) = factory {
            if webkit_slot.borrow().is_none() {
                while let Some(child) = self.preview_host.first_child() {
                    self.preview_host.remove(&child);
                }
                let preview = factory(window);
                self.preview_host.append(&preview.widget);
                *webkit_slot.borrow_mut() = Some(preview);
            }
            if let Some(preview) = webkit_slot.borrow().as_ref() {
                (preview.set_content)(markdown);
            }
        } else {
            if webkit_slot.borrow().is_some() {
                *webkit_slot.borrow_mut() = None;
            }
            while let Some(child) = self.preview_host.first_child() {
                self.preview_host.remove(&child);
            }
            let preview = crate::preview_native::build(markdown);
            let scroll = gtk::ScrolledWindow::builder()
                .child(&preview)
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .build();
            self.preview_host.append(&scroll);
        }
    }
}

pub fn build_editor_workspace() -> EditorWorkspace {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.add_css_class("view");

    let paper = gtk::Box::new(gtk::Orientation::Vertical, 0);
    paper.add_css_class("editor-paper");
    paper.set_margin_top(14);
    paper.set_margin_bottom(14);
    paper.set_margin_start(14);
    paper.set_margin_end(14);
    paper.set_overflow(gtk::Overflow::Hidden);

    let stack = gtk::Stack::new();
    stack.set_widget_name("editor-pages");
    stack.set_vexpand(true);

    let switcher = gtk::StackSwitcher::builder()
        .stack(&stack)
        .halign(gtk::Align::Center)
        .build();
    switcher.set_widget_name("editor-modes");
    switcher.set_margin_top(6);
    switcher.set_margin_bottom(6);
    switcher.set_margin_start(6);
    switcher.set_margin_end(6);

    let buffer = gtk::TextBuffer::new(None);
    buffer.set_enable_undo(true);
    buffer.set_max_undo_levels(200);

    let text_view = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .top_margin(26)
        .bottom_margin(28)
        .left_margin(28)
        .right_margin(28)
        .pixels_above_lines(2)
        .pixels_below_lines(2)
        .pixels_inside_wrap(2)
        .monospace(true)
        .build();
    text_view.add_css_class("editor-text");

    let list_keys = gtk::EventControllerKey::new();
    {
        let buffer = buffer.clone();
        list_keys.connect_key_pressed(move |_, key, _, mods| {
            if key == gtk::gdk::Key::Return
                && !mods.intersects(
                    gtk::gdk::ModifierType::CONTROL_MASK
                        | gtk::gdk::ModifierType::SHIFT_MASK
                        | gtk::gdk::ModifierType::ALT_MASK,
                )
                && buffer.selection_bounds().is_none()
            {
                let mut cursor = buffer.iter_at_offset(buffer.cursor_position());
                let mut start = cursor;
                start.set_line_offset(0);
                let line = buffer.text(&start, &cursor, false);
                let (prefix, remove) = continuation(&line);
                if !prefix.is_empty() || remove > 0 {
                    buffer.begin_user_action();
                    if remove > 0 {
                        buffer.delete(&mut start, &mut cursor);
                    } else {
                        buffer.insert(&mut cursor, &format!("\n{prefix}"));
                    }
                    buffer.end_user_action();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
    }
    text_view.add_controller(list_keys);

    let scroll = gtk::ScrolledWindow::builder()
        .child(&text_view)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    stack.add_titled(&scroll, Some("edit"), &tr("Editor"));

    let preview_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    preview_host.set_vexpand(true);
    stack.add_titled(&preview_host, Some("preview"), &tr("Preview"));

    paper.append(&stack);

    let status_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    status_bar.add_css_class("editor-status-bar");
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let status_label = gtk::Label::new(Some(&format_content_length("")));
    status_label.add_css_class("dim-label");
    status_label.add_css_class("caption");
    status_bar.append(&spacer);
    status_bar.append(&status_label);
    paper.append(&status_bar);

    {
        let status_label = status_label.downgrade();
        buffer.connect_changed(move |buf| {
            if let Some(lbl) = status_label.upgrade() {
                let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                lbl.set_text(&format_content_length(&text));
            }
        });
    }

    let clamp = adw::Clamp::builder()
        .maximum_size(820)
        .tightening_threshold(560)
        .child(&paper)
        .build();
    clamp.set_vexpand(true);
    container.append(&clamp);

    EditorWorkspace {
        container,
        switcher,
        stack,
        buffer,
        text_view,
        preview_host,
        status_label,
    }
}
