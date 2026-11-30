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

Since 1.1.0, the applications-menu launcher opens Library directly.
Super+V and the panel indicator keep opening the overlay.

Since 1.2.0, Library's **All Items** brings History, Notes and folders into one
searchable view, with each item's collection clearly labelled. Use **Select**
to work with multiple items across search results and pages: **Combine** them
into a new Note, **Copy** their text, **Export** them to Markdown, **Move** them
to Notes or a folder, or **Delete** them with confirmation.

Since 1.3.0, Library offers **categories, subcategories and comments**, independent
of folders. Enable comments and categories separately in **Settings → Comments &
Categories**; both are off by default. Use subcategories as labels or saved
questions, and comments for your answers or context. Filter by category,
subcategory or comment text; Markdown exports preserve these annotations.
Collection and category tags keep each card's context visible at a glance.

Since 1.3.1, clipboard capture provides configurable **clipboard ownership** in
**Settings → General**: keep source application formatting (preserving Telegram
styles, HTML and spreadsheet tables) or immediately take plain-text ownership.
Native Markdown preview also fixes nested list rendering and adds distinct styling
for inline code.

Since 1.3.2, the Shell extension adds support for **GNOME Shell 51**, updating
widget orientation properties to match upstream St API requirements.

Since 1.3.3, editor and library controls receive refined indicators: a clean
bullet (`•`) marks unsaved drafts, native preview avoids autofocusing on open,
and the card info button uses the standard circular symbol (`help-about-symbolic`).
Card grids and page capacity also adapt reliably to long titles and window resizing.

Since 1.4.0, Library supports **folder-scoped note pinning**: pin important notes
inside **Notes** or custom collections/folders (**Collections**) so they stay at the top
(`pinned_at DESC`), while preserving chronological order across **All Items** and
**History**. Pinned cards display a subtle pin indicator, can be filtered in the
**Filters** popover, and prompt for confirmation before moving to another folder where
the pin is cleared.

Since 1.5.0, clipboard capture supports **rich text (HTML) to Markdown conversion**:
copying formatted articles, headings, links, lists, quotes, code blocks and tables
from web browsers or **Google Docs / Sheets** automatically saves clean GitHub-Flavored
Markdown, while preserving literal plain text for bare URLs (`Link`) and code snippets
copied from IDEs (**VS Code**, **JetBrains**). Toggle **Convert rich text to Markdown**
in **Settings → General** under **Rich text capture** (enabled by default).

Since 1.6.0, **GnomeClipNotes** includes a headless JSONL bridge (`gnome-clip-notes --bridge`)
and an optional **IDE companion extension** (`companion-ide/`, distributed as a `.vsix` for
**Antigravity IDE**, **VSCodium**, and **VS Code**). Browse, create, search, rename, and move
notes from your **Notes & Folders** sidebar locally or over SSH, edit them as local `.md` files
in a private RAM session directory (`$XDG_RUNTIME_DIR/gnome-clip-notes-ide/<pid>/`) with IDE
AI agents, save safely with revision conflict detection (`CONFLICT` opens a side-by-side Diff),
and keep your running desktop Library and Shell overlay updated via D-Bus without locking updates.

## Install

Two installation paths, **the same complete app**. Both verify SHA256 and can
check signed provenance.

### Requirements

Use a recent GNOME distribution such as Fedora or Ubuntu, on Wayland, with a
working systemd user session and compatible GTK4, libadwaita, libsoup3 and
WebKitGTK 6 runtime libraries. Arch and derivatives may work, but compatibility
needs verification. See [runtime packages, compatibility evidence and manual
installation](docs/installation.md#requirements-and-verification), or use Guided
for a dependency offer on its listed platforms.

### Standard install — recommended

For users who manage dependencies themselves. Short standalone shell scripts;
no Python, automatic package installation or rollback. **Install dependencies,
save/close editors, disable the extension and quit the app first.** Closing Library
does not stop the service. See the [preparation commands](docs/installation.md#standard-installation-and-updates).

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install.sh | bash
```

Standard reports skipped provenance when gh is missing or too old;
`--require-provenance` makes it mandatory. A failed verification stops installation.
Uninstall, keeping notes and settings:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall.sh | bash
```

### Guided install — help with setup and updates

For users who want a dependency offer, coordinated service shutdown and recovery
of previous program files. Requires Python 3 and a listed platform. Save/close
editors first; installed but incompatible gh must be upgraded or Standard used instead.

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/guided-install.sh | bash
```

Guided uninstall: `python3 "$HOME/Applications/GnomeClipNotes/install-release.py" --uninstall`.
Use the same method for updates; uninstall the previous method without purging data
before switching. [Requirements and method comparison](docs/installation.md).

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

### IDE companion (optional)

To browse and edit saved notes in **Antigravity IDE**, **VSCodium**, or **VS Code**,
download `gnome-clip-notes-ide-<VERSION>.vsix` from
[GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases) (after installing
GnomeClipNotes `1.6.0` or newer) and install it via **Install from VSIX...** or CLI
(`antigravity-ide` / `codium` / `code --install-extension ...`). See
[companion-ide/README.md](companion-ide/README.md) and
[IDE companion installation](docs/installation.md#ide-companion-extension-optional)
for setup, local and SSH connection settings (`gnomeClipNotes.connectionMode`, `bridgePath`,
`sshHost`), and building from source.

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
