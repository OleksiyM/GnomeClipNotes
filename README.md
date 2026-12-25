# GnomeClipNotes

A native clipboard history and Markdown notes app for GNOME on Wayland.
Find copied text without leaving your work, keep useful fragments as notes,
and export them as readable Markdown.

[![GNOME Shell clipboard overlay with search, filters and nine text cards in the dark theme.](site/assets/overlay-dark.png)](site/assets/overlay-dark.png)

*Overlay — search, filter and paste without leaving the current app.*

<table>
<tr>
<td width="55%" valign="top">
<a href="site/assets/library-dark.png"><img src="site/assets/library-dark.png" alt="Native Library with clipboard history, Notes and custom folders."></a>
<p><em>Library — turn clipboard history into persistent notes and folders.</em></p>
</td>
<td width="45%" valign="top">
<a href="site/assets/full-preview.png"><img src="site/assets/full-preview.png" height="360" alt="Full Markdown preview displaying code, a table and links."></a>
<p><em>Full preview — richer Markdown when you need it.</em></p>
</td>
</tr>
</table>

**Clipboard overlay in GNOME Shell, native Library, and Markdown editing — one continuous workflow.**

[Explore the gallery](https://oleksiym.github.io/GnomeClipNotes/#screenshots)

## Keep what matters

**Capture → Curate → Organize → Export → Develop → Reuse.**

- **Capture and find:** press **Super+V** for the overlay. Search and filter by
  type, source app or date; move between cards with arrows and paste with **Enter**.
- **Keep deliberately:** move fragments into Notes or custom folders. History can
  expire automatically; saved collections stay until you remove them.
- **Edit and read:** open the Library with **Super+B**. Use **F4** to edit a
  selected card or **F3** to view it. Choose rich **Full · WebKit** preview or
  lightweight **Native** preview in Settings.
- **Take it further:** export Notes and folders as separate Markdown files.
  Continue developing and reusing your material in your preferred tools.

Plain text and Markdown, stored locally. No account, cloud storage or
synchronization service. Images, files and raw HTML storage remain outside the
current scope. Settings → Shortcuts lists the available bindings and alternatives.

**What's new in 1.8.0:** Two new standalone desktop companion apps connect locally or over
SSH via `gnome-clip-notes --bridge` without touching your main clipboard service or database:
the **Linux desktop companion** (`gnome-clip-notes-companion`, GTK4/libadwaita with Native and
Full WebKit previews, full filters, system tray icon, and Launch at login) and the **macOS
companion** (`companion-macos/`, native SwiftUI + WKWebView for macOS 14+ Apple Silicon &
Intel with Menu Bar icon, Launch at login, and inert GFM Markdown preview), both with
dedicated packages and one-line installers. Also adds the portable **AI agent skill**
(`companion-skill/`) for Antigravity, Codex, Claude Code, and OpenClaw.

<details>
<summary><strong>Earlier release highlights (1.1.0 – 1.7.0)</strong></summary>

- **1.7.0:** Built-in **SSH transport mode** (`gnomeClipNotes.connectionMode = "ssh"` with `sshHost`), **New Note** (deferred local RAM drafts saved to `Notes` on first non-empty save), live **Search Notes**, **Rename Note**, and **Move Note to Folder...** in the IDE companion extension, backed by `create_item`, `rename_item`, `move_item`, `search_items`, `list_filters`, and `list_items` pagination in `gnome-clip-notes --bridge`.

- **1.6.1:** Pin indicators in the IDE **Notes & Folders** tree, lazy hover metadata cards (`read_item_details` with character/word counts and live `settings.json` category/comment gating), resilient `bridgePath` lookup (`~/`, `PATH`, `~/Applications/GnomeClipNotes/`, `~/.local/bin/`), and leaner `.vsix` packaging.
- **1.6.0:** Headless JSONL bridge (`gnome-clip-notes --bridge`) with `NotifyChanged` / `Changed` D-Bus sync and optimistic revision checks, plus the optional TypeScript **IDE companion extension** (`companion-ide/`) projecting notes as `0700`/`0600` RAM `.md` files with dual save triggers and side-by-side `CONFLICT` diffs.
- **1.5.0:** Automatic **rich text (HTML) to Markdown** clipboard conversion (toggleable under **Settings → General → Rich text capture**), preserving bare URLs and IDE code snippets while promoting multi-column HTML tables from browsers and Google Docs / Sheets.
- **1.4.0:** Folder-scoped **note pinning** inside **Notes** and custom folders (`pinned_at DESC`), pin indicators, **Filters** popover support, and unpin confirmation on cross-folder moves.
- **1.3.3:** Refined draft/editor indicators (bullet `•` on unsaved drafts, no autofocus in Native preview, circular info icon) and adaptive card grids/page capacity.
- **1.3.2:** Added **GNOME Shell 51** compatibility.
- **1.3.1:** Configurable **clipboard ownership** in **Settings → General** (preserve formatting vs. plain-text ownership) and improved Native Markdown nested lists and inline code styling.
- **1.3.0:** Folder-independent **categories, subcategories, and comments** (off by default in **Settings → Comments & Categories**), filterable in Library and preserved in Markdown exports.
- **1.2.0:** Unified searchable **All Items** view and **Select** bulk actions across pages (**Combine**, **Copy**, **Export**, **Move**, **Delete**).
- **1.1.0:** Applications-menu launcher opens Library directly while **Super+V** and the panel indicator keep opening the overlay.

</details>

## Install

Standalone shell scripts verify SHA-256 and can check signed GitHub provenance.
Notes and settings are retained during updates.

### Requirements

Use a recent GNOME distribution such as Fedora or Ubuntu, on Wayland, with a
working systemd user session and compatible GTK4, libadwaita, libsoup3 and
WebKitGTK 6 runtime libraries. Arch and derivatives may work, but compatibility
needs verification. See [runtime packages, compatibility evidence and manual
installation](docs/installation.md#requirements-and-verification).

### Standard install

Short standalone shell scripts; no Python, automatic package installation or
rollback. **Install dependencies, save/close editors, disable the extension and
quit the app first.** Closing Library does not stop the service. See the
[preparation commands](docs/installation.md#standard-installation-and-updates).

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install.sh | bash
```

Standard reports skipped provenance when `gh` is missing or too old;
`--require-provenance` makes it mandatory. A failed verification stops installation.
Uninstall, keeping notes and settings:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall.sh | bash
```

> **Legacy Python Guided installer:** `guided-install.sh` / `install-release.py`
> is now legacy and no longer recommended for new installations. If you
> previously installed with Guided, uninstall it first without purging data
> (`python3 "$HOME/Applications/GnomeClipNotes/install-release.py" --uninstall`)
> and switch to `install.sh`. See [Legacy Guided installer](docs/installation.md#legacy-guided-installer-python).

Prefer doing it yourself? Follow the
[manual archive installation and runtime requirements](docs/installation.md#manual-installation-from-an-archive).
No Rust toolchain is needed for a prebuilt archive.

After installation, log out and back in, then enable GnomeClipNotes in Extensions.
The app and matching Shell extension are both needed for clipboard capture.
Notes and settings are retained during managed updates.
See [installation, updates and uninstall](docs/installation.md) and
[artifact verification](docs/artifact-verification.md) for details.

See the [installation guide](docs/installation.md#requirements-and-verification)
for compatibility evidence and archive limits. ARM64 desktop support remains
experimental.

### Linux desktop companion (optional)

For a lightweight native GTK4/libadwaita client to browse, search, filter, create,
and edit saved notes locally or over SSH (via `gnome-clip-notes --bridge`) without
installing the main clipboard service or Shell extension, use the standalone
Companion installer:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install-companion.sh | bash
```

Uninstall (keeping Companion settings; add `--purge` to remove only `companion.json`
and `client.json`, never main app settings or notes):

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall-companion.sh | bash
```

See [Linux desktop companion installation](docs/installation.md#linux-desktop-companion-optional)
for runtime dependencies (make sure **WebKitGTK 6.0** is installed via your
distro's package manager if missing), passwordless SSH key setup (`sshd` on the
host, `ssh-keygen -t ed25519` + `ssh-copy-id user@host` on the client), and
manual archive installation.

### macOS companion (optional)

For a lightweight native **SwiftUI + WKWebView** client on **macOS 14+** (Apple
Silicon and Intel) to browse, search, filter, create, and edit saved notes over
SSH via `gnome-clip-notes --bridge`, install the latest release DMG with:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install-companion-macos.sh | bash
```

The installer verifies SHA-256 (and optional/required GitHub provenance), copies
`GnomeClipNotes Companion.app` into `/Applications` (or `~/Applications` if
unwritable), and clears `com.apple.quarantine` on the ad-hoc signed bundle.
Uninstall (add `--purge` to also remove saved settings):

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall-companion-macos.sh | bash
```

Manual DMG downloads (`gnome-clip-notes-companion-<VERSION>-macos-arm64.dmg` /
`x86_64.dmg`) are on [GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases).
SSH mode uses `BatchMode=yes` and requires an active SSH server (`sshd`) on the
Linux host plus SSH key authentication (`ssh-keygen -t ed25519` + `ssh-copy-id user@host`).
See [macOS companion installation](docs/installation.md#macos-companion-optional)
and [companion-macos/README.md](companion-macos/README.md) for SSH setup and
building from source with Apple Command Line Tools.

### IDE companion (optional)

To browse and edit saved notes in **Antigravity IDE**, **VSCodium**, or **VS Code**,
download `gnome-clip-notes-ide-<VERSION>.vsix` from
[GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases) (after installing
GnomeClipNotes `1.6.0+` for browsing/editing, or `1.7.0+` for creating, searching,
renaming, and moving notes) and install it via **Install from VSIX...** or CLI
(`antigravity-ide` / `codium` / `code --install-extension ...`). See
[companion-ide/README.md](companion-ide/README.md) and
[IDE companion installation](docs/installation.md#ide-companion-extension-optional)
for setup, local and SSH connection settings (`gnomeClipNotes.connectionMode`, `bridgePath`,
`sshHost`), and building from source.

### AI agent skill (optional)

To let AI agents (**Antigravity**, **Codex**, **Claude Code**, **OpenClaw**) search,
read, create, edit, rename, and organize notes via `gnome-clip-notes --bridge`
(locally or over SSH), see [companion-skill/README.md](companion-skill/README.md)
for the portable `SKILL.md` package, setup, and customization instructions.

[Download releases](https://github.com/OleksiyM/GnomeClipNotes/releases) ·
[Website](https://oleksiym.github.io/GnomeClipNotes/)

## Learn more

- [Interface and shortcuts](docs/interface.md) — overlay, Library, selection and editors.
- [Markdown preview](docs/preview.md) — Full versus Native and their limits.
- [Export](docs/export.md) — readable collections and optional, confirmed cleanup.
- [Privacy and limitations](docs/privacy.md) — local storage and capture exclusions.
- [Translations](docs/translations.md) — English in 1.0; adding languages and changing messages.
- [Architecture](docs/architecture.md) and [project map](AGENTS.md) — where things live and why.
- [Documentation index](docs/README.md) · [Changelog](CHANGELOG.md).

**About → Check for Updates** checks for a new release only when requested.
There is no background updater. Export is not a database backup: use
`gnome-clip-notes --backup PATH` for a consistent SQLite snapshot.

## Build from source

The core uses Rust, GTK4/libadwaita and SQLite; the GNOME Shell extension owns
Wayland clipboard and desktop integration. Full preview uses a separate WebKitGTK
editor process.

Install a recent stable Rust toolchain with [rustup](https://rustup.rs/).
Native minimums are GTK 4.12 and libadwaita 1.5; libsoup 3, WebKitGTK 6.0
development files and gettext are also required.

Fedora:

```sh
sudo dnf install gtk4-devel libadwaita-devel libsoup3-devel webkitgtk6.0-devel gettext desktop-file-utils
cargo build --release --locked
```

Ubuntu source-build dependencies:

```sh
sudo apt install libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev libwebkitgtk-6.0-dev gettext desktop-file-utils
cargo build --release --locked
```

For a trusted source checkout on the supported packaging target,
`bash scripts/install.sh` builds the package and runs its installer.
See [distribution](docs/distribution.md) and [manual testing](docs/manual-testing.md);
successful compilation alone does not establish desktop compatibility.

## Development and releases

Want to report a bug, suggest an improvement, or send a patch? See
[Contributing](CONTRIBUTING.md). Please report security vulnerabilities
[privately](SECURITY.md), not in public issues.

Small reviewed changes may go directly to `main`, with CI checks; branches are
optional. Use meaningful commit subjects for generated release notes.
Public releases start at 1.0.0: fixes normally increment patch, features minor.
An approved version tag runs checks, builds and attests the archive, publishes
the Release, and deploys the website. Main pushes do not publish.
See the [release path](AGENTS.md#release-path) and [website instructions](site/README.md).

The public checkout is self-contained. Optional maintainer context lives in
ignored `.private/`; it is not required to build, test or contribute, and must
not enter public commits or website assets.

## License

MIT. See [LICENSE](LICENSE).
