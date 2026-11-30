# Interface design

The bottom clipboard panel is the quick capture/reuse interface; Library is the
application window for browsing and organizing collections. Launching from the
applications menu (D-Bus activation, or the desktop file's `--library` fallback)
opens or presents Library. Super+V, the indicator and the no-argument CLI retain
the overlay behavior. The background `--daemon` entry point opens neither. The `--bridge` flag runs
the headless JSONL bridge over stdin/stdout without opening any window.
Keep desktop startup notification enabled: launcher activation presents a GTK
window, not just a Shell actor. Route through `State::activate("show", 0)` to
preserve update exclusion and shortcut-conflict consent.

The Shell-owned Open Library shortcut defaults to Super+B. Settings → Shortcuts
offers Ctrl+Alt+B as an alternative and Disabled; it brings forward the existing
library window rather than creating duplicates. Other desktop bindings are not
changed to reserve either combination.

## GNOME Shell panel

- The indicator's Service submenu keeps Start, Stop, Restart, a separator and
  status in a fixed order. Start is enabled only when stopped; Stop/Restart only
  when running. All three are disabled during an operation. Status follows the
  actual D-Bus owner; late replies from an old owner cannot restore Running.
  Stop/Restart refuse while any note editor is open, including unsaved Native
  notes and pending Full launches. The indicator remains after stopping; capture
  stops, but an explicit Open Library/Clipboard action can start the service again.
  Restart waits for the exact D-Bus owner's process to exit, not a fixed sleep,
  and starts only the background service, without reopening windows. This does
  not reload GNOME Shell extension code or replace logout/login after an update.
- Use Shell's native surface and button styles, rather than imitating GTK.
- Arrow navigation transfers keyboard focus to the selected card. Delete and F8
  request deletion of that card with confirmation. Delete in a focused nonempty
  search edits text; an empty search does not swallow the card command.
- Keep search, filters, collections, and page navigation together above cards;
  there is no bottom footer. Search takes remaining space, with a usable minimum.
- Give collections symbolic icons. Move excess folders to More based on their
  measured widths. Keep History and Notes visible; on narrower panels move the
  collection strip onto a second row rather than squeeze the search field.
- Show up to nine cards; use fewer on narrower monitors so text stays readable.
- Give each card a source icon and name, multiline preview, type, and shortcut.
- Use dropdown menus for choices, rather than cycling through hidden values.
- The application-source filter lists sources of existing items across all
  collections, not an accumulated application registry. Refresh replaces that
  snapshot; deleting the last item of the selected source resets to All apps.
  The source list scrolls within the space above the panel, with a top margin
  and a fixed All apps row below it. Keyboard focus scrolls its item into view.
- Shell menus use `PopupMenu` rows and separators, including the tray and its
  pause submenu. Filters and the folder overflow mark the current choice.
  Keep native geometry; adapt state/separator colors when the overlay theme
  differs from the Shell theme.
- Retain keyboard and pointer input tests, including nested context-menu grabs.
- Icon-only panel buttons keep accessible names and show delayed Shell-style
  labels on hover or keyboard focus. Labels do not take focus or affect layout;
  dismiss them on activation, menu opening, owner destruction and panel close.
- Custom dates expand inside the date menu, without launching Library. From/To
  use explicit YYYY-MM-DD local dates, both endpoints included. Valid ranges
  apply live; incomplete/invalid input keeps the last applied range. Enter in
  From moves to To; Enter in a valid To closes the menu, never pastes a card.
  Choices and draft date text survive menu dismissal for the extension's lifetime.
  Opening the preset list alone must not reactivate an older custom range.
- Both Library and overlay date fields provide a calendar button and Today.
  Opening shows the entered date, or today for empty/invalid input, without
  filling the field. Browsing months is provisional; only an explicit day or
  Today writes the corresponding field. Cancel leaves manual input intact.
  Library uses GtkCalendar; the overlay reuses Shell's Calendar without an
  event source. Its small adapter lives in `extension/datePicker.js`, with
  regression coverage for Shell's distinction between browsing and day clicks.

## Application windows

- Settings → Comments & Categories has independent, default-off switches for
  comments and categories, with comments first. Either can be used on its own.
  It adds no overlay controls. User-defined categories are independent of folders;
  a note has at most one category, optionally a subcategory and a free-text comment.
  Subcategories can be ordinary labels or saved questions. Nothing is inferred or
  assigned automatically. Settings uses expandable category rows, with Add,
  Rename, Move up/down and Delete actions; disabling either keeps its saved data.
- Library's Category menu offers No category, direct parent choices, and child
  submenus whose first entry selects only the parent. With comments enabled, a
  child opens an optional comment dialog; Cancel makes no assignment. Otherwise
  the child is assigned directly. Comment… opens the comment independently of
  categories. Empty is valid; clearing text removes the comment. An existing
  comment shows a small edit-comment icon next to Edit/Paste, even with a category.
  Category/child is a noninteractive tag with regular text, a symbolic icon,
  subtle neutral background and extra separation from the preview. It fits its
  content, bounded by the card width, with no hover/pressed styling. The technical
  source remains a small, dim caption. Long labels ellipsize with full tooltip.
- No category removes an item's assignment but keeps its comment. Deleting a
  dictionary category clears assignments and its children; deleting a child keeps
  parent assignments. Both confirmations show affected-item counts and preserve
  notes/comments. Folder moves preserve classification; Combine starts a new,
  unclassified note. Classifying History does not exempt it from retention.
- Library Filters adds All categories / No category / named category and a
  dependent subcategory when categories are enabled; Comment contains… follows
  the independent comments switch. These apply immediately,
  use literal case-insensitive comment search and participate in Select all.
  The category/subcategory dropdown search narrows its own choices live by a
  case-insensitive substring; selecting a result applies the Library filter.
  Main search still covers title/body only. Deleted dictionary choices reset;
  disabling either feature clears only its filters and affected selections immediately.
  Filters scroll when needed; Clear filters preserves the main search text.
- Library's All Items collection searches/filters across History, Notes and
  folders; other collections keep their scoped search. Select enters an explicit
  multi-selection mode with card checkboxes and a bottom action bar. Clicking a
  card or pressing Space toggles it instead of opening it. Cancel/Escape exits.
  Checked IDs survive page changes and refreshes; changing search, filters or
  collection clears them. Select all covers every matching page, not just visible
  cards; new arrivals are not automatically selected. No selection is persisted.
  Editing search clears the selection immediately and blocks bulk actions until
  results refresh, including keyboard actions during the search delay.
- All Items cards show their current collection (History, Notes or folder) with
  a symbolic icon in the same neutral, noninteractive tag style as categories,
  separately from the source application. Both tags fit short names and use the
  available card width for long ones, without a character-count cap or widening
  the grid (`src/card_metadata.rs` handles this allocation). Search does not hide
  these labels or regroup results: chronological ordering and paging are unchanged.
  Bulk Delete, Combine's original-item deletion and the existing Move chooser
  show selected counts by collection, using the same item snapshot as the action.
- Combine, Copy, Export, Move and Delete act only on checked items. Combine stays
  visible on narrow windows; Export/Delete move to More Actions. Successful
  actions exit selection mode; cancelled or failed actions leave the selection.
  Single-item shortcuts do not edit/delete a different focused item in this mode;
  Ctrl+A, Ctrl+C, Space and Delete operate on selection while the grid has focus.
- Combine and Copy preserve saved bodies verbatim, joined with a Markdown rule
  (`\n\n---\n\n`), in creation-time order (ID breaks ties). Combine requires at
  least two items and creates an unnamed Note in their common custom folder, or
  Notes for mixed collections/History. Originals stay unless the subsequent
  Keep/Delete confirmation is accepted. Changed or editor-open originals prevent
  the whole deletion; the new Note remains. No automatic editing of open buffers.
  Combine/Copy retain the 1 MiB text limit; selection export can handle larger text.
- Card menus in Library and the overlay use the same move destinations:
  Move to Notes, then Move to folder with up to ten custom folders in collection
  order. More Folders… appears only above ten and opens the existing chooser;
  New Folder… always appears below the separator (no separator for an empty list).
  Creating a destination and moving the item is one database transaction: a
  failed move must not leave an empty folder behind. Cancelling changes nothing.
  Library uses native nested popovers, so long folder/category/question names
  do not force the root card menu to inherit the widest submenu's width.
- Pinning belongs to retained collections (`Notes` and custom folders, never
  `History`). Within a folder, both Library and the Shell overlay place pinned
  items first (`pinned_at DESC`), followed by unpinned items (`copied_at DESC,
  id DESC`). `All Items` keeps chronological ordering across collections. Pinned
  cards display a read-only `view-pin-symbolic` indicator in the card header
  (to the left of `Item Details` in Library, and in the top source row of the
  overlay). Pinning and unpinning happen in Library through the card's `…` menu
  (`Pin` / `Pinned` with a checkmark in folders; `Pinned` to unpin in `All Items`;
  hidden in `History`). Moving a pinned note to another folder clears its pin
  after confirmation. `Item Details` shows `Pinned At` only when pinned.
- The library uses `AdwOverlaySplitView`, `AdwToolbarView`, and a breakpoint.
  Its sidebar becomes an overlay on narrow windows.
- Library cards have bounded, whitespace-normalized previews; full text remains
  available in the editor. Card heading, source, and preview widths are clamped
  (`src/card_metadata.rs`) so long titles never expand card bounds, force
  `GtkFlowBox` to drop columns unexpectedly, or leak vertical scrollbars onto the
  fitted page. Page capacity is measured from the viewport and card size, so
  Previous/Next page through fitting rows in History, Notes, and folders.
  Fetch one extra result to detect the final page without opening an empty one.
  If a mutation empties a later page, return to the first page. Library's source
  filter reconciles against existing sources on refresh, preserves a still-valid
  selection by name and resets to All apps if its last item disappears.
- Header bars contain a few relevant actions. Preferences and About live in
  the main menu, not as competing top-level buttons.
- Main and card-action menus use `GMenu`/`GtkPopoverMenu`, not flat buttons in
  a box. Separate navigation, organization, and deletion into menu sections.
  Main-menu shortcut hints follow the actual extension settings live; these
  remain Shell-owned bindings rather than competing GTK accelerators.
  The filter form stays a plain popover; text fields and editor text retain
  their built-in GTK context menus and editing shortcuts.
- Library filters apply immediately, without Apply/Cancel. Outside click and
  Escape dismiss the popover without reverting choices, including after a
  nested dropdown closes. Consume the dismissing click inside the library so
  it does not activate a card underneath. `Filters (N)` counts active type,
  date and source filters; Clear filters resets these but keeps search text.
  Incomplete or invalid custom dates show an inline hint and retain the last
  valid date range; other filters and search remain live during date entry.
- The editor uses a subtly tinted, outlined document surface, system-relative
  text sizing, preview, and a save action. Its only title is in the header:
  `New Note`, the saved name, or `Note` when saved without a name.
- Use `AdwWindowTitle` at the native header size, including the dirty marker;
  do not apply large content-heading styles to the editor's window title.
- A leading `•` and Save sensitivity share the same comparison against saved
  content, including undo back to that content. Saving leaves the editor open.
  First save asks for an optional name in an initially empty field; later saves
  never ask. Rename remains a library action. There is no bottom status strip.
- Editor and Preview are explicit text-labelled pages controlled by a native
  `GtkStackSwitcher` below the header. Keep the theme's normal selected-tab
  styling and sizing; do not recolor it with the app accent or replace it with
  an icon-only toggle. This works with the existing libadwaita 1.5 minimum.
- Unsaved edits still require an explicit discard confirmation when closing;
  automatic draft recovery is not implemented by this editor change.
- Settings uses an `AdwDialog` with `AdwNavigationSplitView`: a sidebar on wide
  layouts, a section list and native back navigation on narrow layouts. General,
  History, Privacy, Shortcuts, Folders, Categories and Data keep native `AdwPreferencesPage`,
  `AdwSwitchRow` and `AdwComboRow` content, with a bounded reading width.
  General houses Clipboard ownership and Rich text capture (`Convert rich text to Markdown`),
  allowing users to choose whether formatted HTML from web pages is saved as Markdown or literal plain text.
  The selected section survives list refreshes (ignored apps and folders).
- History retention uses a restrained-width scale with a separate selected
  period, Apply button and currently applied period. Dragging never saves or
  deletes data. Existing shorter-period confirmation remains mandatory.
- Shortcuts separates configurable Shell bindings from contextual, read-only
  reference rows. No local library accelerators or preview-save binding are
  invented: Ctrl+S is documented specifically while typing in the editor.
- Confirmations use `AdwAlertDialog`. About uses a small `AdwDialog` with native
  rows: identity, installed version and explicit update check, Website/GitHub/X,
  then Legal. Update results stay in About; opening it never starts a request.
  Legal shows the bundled MIT license. Links use the system browser; a launch
  failure stays a toast rather than another blocking dialog.
- Item Details uses native `.property` rows: values are primary, selectable
  text, with quieter field names. Its height comes from the content, not a fixed
  empty reserve. Long values wrap; scrolling remains available in small windows.
- Colors come from the platform. Test both light and dark appearances, along
  with narrow layouts; avoid fixed-size promotional typography.

## Headless bridge & IDE companion (`companion-ide/`)

- **CLI & D-Bus:** `gnome-clip-notes --bridge` reads JSONL requests from stdin
  and writes JSONL responses and events to stdout. After a successful
  `save_item`, `create_item`, `rename_item`, or `move_item`, the bridge calls
  the `NotifyChanged` D-Bus method on `io.github.OleksiyM.GnomeClipNotes.Service`
  (if a session bus is available, without auto-starting the service) so the daemon
  emits `Changed`; incoming `Changed` signals are forwarded to stdout as
  `{"type":"event","event":"changed","timestamp":...}`.
- **JSONL methods:**
  - `ping`: returns `version` and `max_content` (`1048576` bytes).
  - `list_folders`: returns non-History collections (`include_history` optional,
    defaults to `false`) with `id`, `name`, `item_count`, and `position`.
  - `list_items`: returns item summaries (`id`, `folder_id`, `title`,
    `updated_at`, `created_at`, `pinned_at`, `revision`) for `folder_id` with
    optional `limit` and `offset` pagination, preserving folder pinning and
    chronological order (`pinned_at` is `0` when unpinned or in History).
  - `read_item`: returns full item details including `content`, `pinned_at`,
    and `revision`.
  - `read_item_details`: returns lightweight metadata (`folder_name`, `kind`,
    `origin`, `source`, `source_id`, timestamps, `pinned_at`, `char_count`,
    `word_count`) plus optional `category_name`, `subcategory_name`, and
    `comment` gated by `classification_enabled` and `comments_enabled` in
    `Settings`.
  - `save_item`: validates `id`, `content`, `expected_revision`, and optional
    `title`; returns updated `id`, `revision`, and `updated_at`. Editing History
    (`group_id == 0`) is rejected with `FORBIDDEN`.
  - `create_item`: validates `content` and optional `title`; creates a new manual
    note in `Notes` (`folder_id = 1`) and returns the created `BridgeItem`.
  - `rename_item`: validates `id`, `title`, and optional `expected_revision`;
    updates the note title (History rejected with `FORBIDDEN`) and returns
    `id`, `folder_id`, `title`, `revision`, and `updated_at`.
  - `move_item`: validates `id`, destination `folder_id` (`>= 1`, moving to or
    from `History` rejected with `FORBIDDEN`), and optional `expected_revision`;
    resets `pinned_at` when changing folders and returns `id`, `folder_id`,
    `pinned_at`, `revision`, and `updated_at`.
  - `search_items`: queries items using the store's case-insensitive substring
    and metadata filters (`query`, `folder_id`, `include_history` defaulting to
    `false`, `kind`, `source`, `since`, `until`, `category_id`, `subcategory_id`,
    `comment`, `pinned`, `limit`, `offset`), returning summaries with compact
    `snippet` previews and `folder_name` while gating annotation fields on
    `classification_enabled` and `comments_enabled`.
  - `list_filters`: returns distinct `sources` plus `classification_enabled`,
    `comments_enabled`, and `categories` (empty when classification is off).
- **Error codes:** `INVALID_REQUEST`, `NOT_FOUND`, `CONFLICT` (includes
  `current_revision`, `title`, `content`, and `updated_at`), `CONTENT_TOO_LARGE`
  (above 1 MiB), `INVALID_CONTENT` (whitespace-only, NUL bytes, or oversized
  title), `FORBIDDEN`, and `INTERNAL_ERROR`.
- **IDE workflow (`companion-ide/`):**
  - Connects either locally (`gnomeClipNotes.connectionMode = "local"`) or over
    SSH (`"ssh"` with `gnomeClipNotes.sshHost` and optional
    `gnomeClipNotes.remoteBridgePath`, auto-configuring `DBUS_SESSION_BUS_ADDRESS`
    on the Linux host).
  - The `Notes & Folders` sidebar tree displays collections and notes from the
    bridge (marking pinned notes with a pin icon), resolves lazy hover
    tooltips (`resolveTreeItem`) with item metadata, categories, and comments,
    and refreshes on `changed` events or `GnomeClipNotes: Refresh Notes`.
  - Header actions provide `New Note` (opens a local RAM draft `draft_<seq>_<slug>.md`
    that persists via `create_item` only on its first non-empty save) and live
    `Search Notes` (`QuickPick` backed by `search_items`); note context actions
    provide `Rename Note` and `Move Note to Folder...` (prompting confirmation
    before unpinning when `pinned_at > 0`), updating open-tab revisions in memory
    without closing or renaming active RAM files.
  - Opening a note projects it to `$XDG_RUNTIME_DIR/gnome-clip-notes-ide/<pid>/`
    and monitors both editor saves (`onDidSaveTextDocument`) and direct disk
    writes (`FileSystemWatcher`, debounced by `gnomeClipNotes.debounceMs`) with
    content-hash echo-loop suppression.
  - `CONFLICT` opens a side-by-side diff between the database version and the
    local RAM file without overwriting local edits; `CONTENT_TOO_LARGE` and
    `INVALID_CONTENT` preserve the RAM file and alert the user.
  - Closing an editor tab keeps the RAM file intact; `GnomeClipNotes: Clear
    Notes Cache`, extension deactivation, and dead-PID orphan cleanup on startup
    remove session files cleanly.

## Design references

- [GNOME Human Interface Guidelines](https://developer.gnome.org/hig/)
- [Typography](https://developer.gnome.org/hig/guidelines/typography.html)
- [Header bars](https://developer.gnome.org/hig/patterns/containers/header-bars.html)
- [GtkStackSwitcher](https://docs.gtk.org/gtk4/class.StackSwitcher.html)
- [Menus](https://developer.gnome.org/hig/patterns/controls/menus.html)
- [GtkPopoverMenu](https://docs.gtk.org/gtk4/class.PopoverMenu.html)
- [UI styling](https://developer.gnome.org/hig/guidelines/ui-styling.html)
- [Libadwaita widget gallery](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/widget-gallery.html)
- [Adaptive layouts](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/adaptive-layouts.html)
- [Adaptive dialog migration](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/migrating-to-adaptive-dialogs.html)

The current bindings expose modern APIs while the native minimum remains
libadwaita 1.5 / GTK 4.12. Using a recent Rust crate does not require using
unreleased native widgets.
