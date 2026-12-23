# Changelog

Release availability and publication dates are recorded in
[GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases).

## 1.8.0 — 2026-12-23

### Linux Desktop Companion

- **Standalone GTK4/libadwaita client (`gnome-clip-notes-companion`):** Browse, search, filter, create, edit, rename, and organize saved notes locally or over SSH via `gnome-clip-notes --bridge` without installing the main clipboard service or GNOME Shell extension.
- **Shared UI extraction (`src/shared_ui.rs`, `src/date_picker.rs`):** Reuses editor workspace, item details dialog, filter popover, date picker, and About dialog styling across the main Library and Companion while keeping the main daemon WebKit-free.
- **Preview & note safety:** Switch between lightweight **Native** and rich **Full (WebKit HTML)** previews; includes unsaved-change guards, `CONFLICT` resolution dialogs, and safe **Move to Trash** (hiding `Trash` from the global **All Notes** view without adding a destructive delete method to `--bridge`).
- **System tray icon & Launch at login:** Added a zero-dependency StatusNotifierItem + DBusMenu tray icon (`Open`, `Create Note`, `Settings…`, `About`, `Quit`) with safe close-to-tray when a tray host is active, single-instance `--hidden` / `--toggle` flags, and per-user XDG autostart (`$XDG_CONFIG_HOME/autostart/io.github.OleksiyM.GnomeClipNotes.Companion.desktop`).
- **Balanced layout:** Dedicated **New Note** button in the content header next to the sidebar toggle, unified **Settings…** dialog, full Filters popover (kind, date range, pinned, source, categories/comments), and footer matching-note count.

### macOS Desktop Companion

- **Native SwiftUI + WKWebView client (`companion-macos/`):** Zero-dependency SwiftPM app for **macOS 14+ (Apple Silicon `arm64` and Intel `x86_64`)** connecting to your Linux hub over SSH via `gnome-clip-notes --bridge`. Compiles with Apple Command Line Tools alone (no full Xcode required).
- **Apple Notes-inspired interface:** Clean `NavigationSplitView`, proportional `SF Pro Text` editor, keyboard Up/Down note navigation, pagination across all notes with accurate folder totals, green/orange/red connection indicator, Filters popover, dirty guards, `CONFLICT` resolution, safe **Move to Trash**, and manual update checks.
- **Inert Markdown preview:** Zero-dependency GFM-to-HTML renderer with strict CSP (`default-src 'none'`, `img-src 'none'`, JS disabled in `WKWebView`), escaped raw HTML, tables, tasklists, code fences, blockquotes, and native light/dark styling.
- **Menu Bar icon & Launch at login:** Shows a Menu Bar item (`Open`, `Create Note`, `Settings…`, `About`, `Quit`), hides the Dock icon when closed to the Menu Bar, and manages a per-user LaunchAgent plist (`~/Library/LaunchAgents/io.github.OleksiyM.GnomeClipNotes.Companion.plist`).
- **Packaging & tests:** Builds `.app` and `.dmg` bundles for `arm64` and `x86_64` while keeping `minos 14.0` and stamping the real build SDK via `vtool` to enable macOS 26/27 Liquid Glass styling; includes 17 Swift Testing unit tests in `CompanionCoreTests`.

### AI Agent Skill

- Added the portable `companion-skill/` (`SKILL.md`) package and setup guide for AI agents (**Antigravity**, **Codex**, **Claude Code**, **OpenClaw**) using `gnome-clip-notes --bridge` locally or over SSH.

### Packaging, Installers & CI

- **Linux Companion packaging & installer:** Added `scripts/package-companion.py` (`gnome-clip-notes-companion-<VERSION>-<ARCH>.tar.gz`), `install-companion.sh`, `uninstall-companion.sh` (removes Companion autostart while keeping main app data/settings), and `tests/test_companion_release.py`.
- **macOS Companion installer:** Added Bash 3.2-compatible `install-companion-macos.sh` / `uninstall-companion-macos.sh` with SHA-256 verification, optional/required GitHub provenance, DMG mounting, `com.apple.quarantine` removal, and `tests/test_companion_macos_release.py`.
- **CI, release workflows, docs & website:** Updated `.github/workflows/build.yml` and `.github/workflows/release.yml` to test, build, and attest all 7 release assets (using a single `macos-26-intel` job for both `arm64` and `x86_64` DMGs), and updated `README.md`, `AGENTS.md`, `docs/`, and the project website.

## 1.7.0 — 2026-11-30

### IDE Companion & Headless Bridge

- **Built-in SSH connection mode (`companion-ide/`):** Added `gnomeClipNotes.connectionMode` (`"local"` | `"ssh"`), `gnomeClipNotes.sshHost`, and optional `gnomeClipNotes.remoteBridgePath` so remote IDEs (such as on macOS) connect directly over `ssh -T` with `sshHost` option-injection validation and automatic `DBUS_SESSION_BUS_ADDRESS` setup on the Linux host without manual wrapper scripts.
- **Create, search, rename, and move notes in the IDE:** Added `New Note` (opening a deferred local RAM draft `draft_<seq>_<slug>.md` that persists to `Notes` via `create_item` only on its first non-empty save), live `Search Notes` QuickPick (`search_items` with Unicode-safe snippets), `Rename Note` (`rename_item`), and `Move Note to Folder...` (`move_item` with unpin confirmation when `pinned_at > 0` and in-memory open-tab revision updates without closing or renaming active RAM files).
- **Extended headless `--bridge` protocol:** Added `create_item`, `rename_item`, `move_item`, `search_items` (reusing the store's case-insensitive substring and metadata filters with `exclude_history` gating), `list_filters`, and optional `limit` / `offset` pagination on `list_items`, while preserving `History` as strictly read-only and notifying running desktop windows via D-Bus `NotifyChanged`.

## 1.6.1 — 2026-11-24

### IDE Companion & Headless Bridge

- **Pin indicators in IDE sidebar:** Exposed `pinned_at` on `list_items` and `read_item` in `gnome-clip-notes --bridge` (`0` when unpinned or in History), displaying a pin icon on pinned notes in **Notes & Folders** while preserving canonical folder pin ordering.
- **Hover metadata, categories, and comments:** Added lightweight `read_item_details` to `--bridge` (computing character and word counts in Rust without transferring up to 1 MiB note bodies, and reloading `settings.json` so `classification_enabled` and `comments_enabled` toggles apply live). Hovering a note lazily resolves an inert Markdown card (`resolveTreeItem`) with folder, pin status, optional category/subcategory and multi-line comment, origin/source, local 24-hour timestamps (`Nov 24, 2026 · 13:28`, omitting duplicate `Edited` / `Last Copied` lines), and length, with a silent fallback for `1.6.0` bridges.
- **Resilient `gnomeClipNotes.bridgePath` lookup:** Trims surrounding whitespace, expands leading `~/`, and when left at the default `"gnome-clip-notes"` checks `PATH` followed by `~/Applications/GnomeClipNotes/gnome-clip-notes` and `~/.local/bin/gnome-clip-notes` (`isFile()` + `X_OK`).
- **Leaner VSIX & CLI docs:** Added `companion-ide/.vscodeignore` to exclude TypeScript sources, tests, sourcemaps, and build configs from the packaged `.vsix`, and updated Antigravity IDE CLI install examples from `agy` to `antigravity-ide --install-extension`.

## 1.6.0 — 2026-11-13

### IDE Companion & Headless Bridge

- Added headless JSONL bridge mode `gnome-clip-notes --bridge` (`src/bridge.rs`) for external IDE integrations:
  - Exposes `ping`, `list_folders`, `list_items`, `read_item`, and `save_item` over line-delimited JSON (`stdin`/`stdout`), keeping all Rust/GLib/SQLite logs strictly on `stderr`.
  - Uses short-lived SQLite transactions without holding an idle `update_lock`, and exits cleanly on stdin EOF, `SIGTERM`, or `SIGINT`.
  - Enforces `MAX_CONTENT` (1 MiB), empty/NUL rejection, read-only protection for History (`FORBIDDEN`), and optimistic revision locking via `item_export_revisions` (`CONFLICT` with current DB state).
  - Adds the `NotifyChanged` D-Bus method on `io.github.OleksiyM.GnomeClipNotes.Service` (without touching `remote_editors`) and subscribes to `Changed` signals so IDE edits and desktop windows/overlay stay synchronized.
- Added the TypeScript IDE companion extension in `companion-ide/` (compatible with Antigravity IDE, VSCodium, and VS Code, packaged as `.vsix`):
  - **Notes & Folders** sidebar tree view and `Refresh Notes`, `Open Note`, and `Clear Notes Cache` commands.
  - Projects opened notes as local `file://` `.md` files inside `$XDG_RUNTIME_DIR/gnome-clip-notes-ide/<pid>/` (`0700`/`0600`) for first-class IDE tooling and AI-agent editing.
  - Dual save triggers (`onDidSaveTextDocument` and debounced `FileSystemWatcher`) with content-hash echo-loop suppression, side-by-side Diff view on `CONFLICT`, draft preservation on `CONTENT_TOO_LARGE` / `INVALID_CONTENT`, and safe cleanup on deactivation and dead-PID startup (preserving files across individual tab closes).
- Added `companion-ide` CI testing/VSIX packaging in `.github/workflows/build.yml` and `.vsix` release publishing with checksums and Sigstore provenance in `.github/workflows/release.yml`.

## 1.5.0 — 2026-11-01

### Clipboard & Rich Text Capture

- Added automatic HTML-to-Markdown conversion on clipboard capture (`htmd`): copying formatted articles, headings, links, lists, blockquotes, code blocks and tables from web browsers or Google Docs / Sheets saves clean GitHub-Flavored Markdown.
- Added **Rich text capture** preference group with the **Convert rich text to Markdown** toggle in **Settings → General** below **Clipboard ownership** (enabled by default). When disabled, capture stores literal plain text.
- Smart semantic detection preserves untouched plain text for code snippets copied from IDEs (VS Code, JetBrains) without escaping Markdown syntax characters (`*`, `[`, `]`), as well as unformatted text copied from Google Docs.
- Preserved `Link` classification and bare URL content when copying standalone URLs.
- Promoted headerless multi-column HTML tables (such as Google Docs and Google Sheets selections) into valid GFM pipe tables, stripped decorative heading permalink symbols (`§`, `¶`, `#`) and non-content elements (`<button>`, `<svg>`, `<img>`), and added UTF-16 BOM decoding support in the Shell extension.

## 1.4.0 — 2026-11-01

### Library & Collections

- Added folder-scoped note pinning: pin important notes inside **Notes** or custom
  collections (**Collections**). Pinned items stay at the top ordered by pin time
  (`pinned_at DESC`), while unpinned items retain standard chronological sorting.
- Shared ordering between Library and the **Super+V** GNOME Shell overlay. Chronological
  ordering is preserved across **All Items** and **History**.
- Card header pin indicator (`view-pin-symbolic`) on pinned cards in Library and the overlay.
- Added Pin toggle action (`Pin` / `Pinned`) in the Library card menu; unpinning is also
  supported directly from **All Items**.
- Added Pinned filter in Library **Filters** popover (`All items`, `Pinned only`, `Unpinned only`).
- Added confirmation dialog when moving pinned items to another folder, clearing their pin state.
- Added `Pinned At` timestamp to *Item Details* (`help-about-symbolic`) when pinned.
- Included pinned timestamp in Markdown exports when exporting with metadata.
- Database schema upgraded to version 4 with automatic migration.

### Bug Fixes & Layout

- Fixed card layout and pagination in Library: clamped heading and source label widths so long titles no longer expand card bounds, cause `FlowBox` to drop columns, or introduce vertical scrollbars (`aa149d7`).

## 1.3.3 — 2026-11-01

### Library & Editor

- Replaced the oversized unsaved-changes circle (`●`) in the note editor title with a smaller bullet (`•`).
- Fixed Native Markdown preview auto-focusing and highlighting the first paragraph in blue when opening an item in View mode (`F3`) or switching to Preview, while keeping preview text selectable with the pointer.
- Replaced the lightbulb icon (`dialog-information-symbolic`) on the Library card *Item Details* button with the circular info icon (`help-about-symbolic`).

## 1.3.2 — 2026-10-15

### Shell Extension

- Added support for GNOME Shell 51: replaced deprecated and removed `vertical`
  property on `St.BoxLayout` with `orientation: Clutter.Orientation.VERTICAL`.
- Declared GNOME Shell 51 in the bundled extension metadata.

## 1.3.1 — 2026-10-05

### Clipboard

- Configurable clipboard ownership in Settings → General. The default
  *Preserve source formatting* leaves clipboard ownership with the source
  application, preventing eager conversion to plain text from stripping
  Telegram formatting entities, HTML in browsers, and spreadsheet tables.
  *Take ownership immediately* retains the legacy behavior for workflows that
  require plain-text clipboard persistence when closing source windows immediately.

### Native Preview

- Fixed a rendering bug where nested list items immediately following a parent
  item were concatenated onto the same block. Each item and sublist level now
  renders as an independent block with proper indentation.
- Styled inline code (`` `code` ``) with monospace typography and a subtle,
  semi-transparent background badge that adapts cleanly to both light and dark themes.

## 1.3.0 — 2026-10-01

### Library

- Optional categories and subcategories, independent of folders. Manage names
  and ordering in Settings; assign or remove a category from a card's menu.
  Subcategories can be labels or saved questions.
- Independent per-item comments with a card shortcut for editing existing
  comments. Comments and categories have separate default-off switches in
  Settings → Comments & Categories; disabling them hides controls, not data.
- Filter by category, subcategory or comment text, including across All Items
  and bulk selection. Search within category dropdowns narrows choices live.
- Collection and category tags share a subtle, noninteractive style. Long names
  use the available card width without widening the grid; full names have tooltips.

### Export and data

- Both collection and selected-item Markdown exports include categories,
  subcategories and comments, even when technical metadata is disabled.
- Removing categories preserves notes and comments; moving items preserves
  their annotations. Combine creates a new unclassified note. History retention
  is unchanged by classification.
- Database schema upgrades automatically to version 3. Earlier app versions
  cannot open the upgraded database; keep a pre-upgrade database backup if a
  downgrade may be needed. Export is not a database backup.

### Known issue

- Previously observed transient Library selection/paging inconsistencies remain
  unresolved. Narrow pages can also require scrolling. This release does not
  claim to fix these observations; cancel selection if its count looks wrong.

## 1.2.0 — 2026-09-27

### Library

- Show collection labels in All Items and per-collection counts before bulk move
  or deletion. Block stale bulk actions during search updates, recover empty
  later pages after mutations, and remove obsolete Library source filters.
- Explicit multi-selection with checkboxes, cross-page Select all and bulk
  Combine, Copy, Export, Move and confirmed Delete. Narrow layouts keep Combine
  visible and move Export/Delete into More Actions.
- All Items provides search and filtering across collections. Combine creates a
  new retained note in chronological order and separately offers to delete originals.

### Known issue

- During exploratory Library use, a temporarily inconsistent selection count
  and underfilled pages were observed. A reliable reproduction is not yet known;
  reopening Library restored normal behavior. If the selected count looks wrong,
  cancel selection before performing a bulk action. These observations remain
  unresolved, not claimed as fixed by the search/paging improvements.

## 1.1.1 — 2026-09-26

### Fixed

- Guided interactive install/uninstall and dependency consent now use
  non-seeking terminal streams, fixing the misleading `/dev/tty` failure.
  Interactive sudo authorization uses an unbuffered terminal descriptor.

### Documentation

- Website command blocks have visible copy controls with hover/press feedback,
  inline success states and local manual-copy instructions when access is denied.
- Version-independent website and README requirements; exact runtime, Shell
  and verified distribution combinations remain in the installation guide.
- Record the maintainer's Ubuntu Standard and noninteractive Guided checks.

## 1.1.0 — 2026-09-25

### Service controls

- Indicator Service submenu with Start, Stop and Restart, status and state-aware
  availability. Stopping or restarting refuses open note editors; the Shell
  indicator remains available. Restart waits for process exit and opens no windows.
- CLI `--quit` respects the same editor guard and reports its result; About and
  stop descriptions in `--help` clarify what the commands do.
- Discard late service replies after owner changes to avoid stale Running status.

### Installation and presentation

- Standalone Standard install/update and uninstall scripts, with readable stage
  messages, optional provenance verification and preserved notes by default.
  Existing transactional setup remains available as Guided.
- Guided compatibility mapping for Ubuntu 26.04 x86_64 using the Fedora 44 build;
  dependency offers use Ubuntu packages. Live verification of the revised path
  remains pending.
- Native ARM64 CI/release build configuration alongside x86_64; ARM desktop
  support remains experimental until tested.
- README screenshots and an eight-image website gallery, plus Standard/Guided
  installation choices and copy buttons.

### Fixed

- Launching from the applications menu opens or presents Library instead of
  toggling the Shell overlay. The desktop file's Exec fallback also opens Library;
  Super+V, the indicator and the no-argument CLI keep their overlay behavior.

## 1.0.0 — 2026-09-24

First public version. Earlier 0.x builds were private development builds,
not public releases.

### Capture and collect

- Plain-text clipboard history with a bottom GNOME Shell panel, search, source,
  type and date filters, and keyboard navigation across pages.
- Notes and custom folders for material worth keeping; quick moves and creation
  of a destination folder directly from a card menu.
- History-only retention, capture pause, ignored applications and sensitive-format
  exclusions. These are safeguards, not a guarantee of detecting every password.

### Write and reuse

- Markdown editing with draft preservation and clear unsaved-change indication.
- Full WebKit and lightweight Native previews, following the desktop theme.
- Human-readable Markdown export of Notes and selected folders, with optional
  metadata and separately confirmed cleanup.
- Local SQLite storage, consistent database backups and no account requirement.

### Desktop integration

- Native GTK4/libadwaita Library, Settings and About; GNOME Shell clipboard and
  shortcut integration on Wayland.
- Configurable Library shortcut: Super+B by default, with Ctrl+Alt+B as an
  alternative. Card deletion uses Delete or F8 with confirmation; overlay arrow
  navigation keeps keyboard focus aligned with the highlighted card.
- Explicit release availability checks, opening downloads in the system browser.
- English UI with System default / English selection and localization groundwork.
- A Fedora 44 x86_64 archive containing the application and matching Shell
  extension, with per-user installation/update tooling.

### Platform and distribution

- Fedora 44 x86_64 build, with the matching Shell extension inside one archive.
- SHA256 checksums and GitHub build-provenance attestations.
- Manual archive installation and one entry point for installation and updates.
- Ubuntu desktop compatibility and ARM64 builds are unverified; neither is a
  prebuilt release target. See [installation requirements](docs/installation.md).
