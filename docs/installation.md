# Installation

## Installation method

**Standard** (`install.sh` / `uninstall.sh`) is the recommended installation and
update path. It installs the application, Full preview helper, and GNOME Shell
extension using standalone Bash scripts with SHA-256 and optional/required
GitHub provenance verification — no Python, no automatic system package changes,
and no platform allowlist.

The earlier Python-based **Guided** installer (`guided-install.sh` /
`install-release.py`) is **legacy** and is no longer recommended for new
installations. It remains documented [below](#legacy-guided-installer-python)
so existing Guided installations can be uninstalled cleanly (without purging
data) before switching to Standard. Standard refuses an existing Guided receipt
rather than leaving its file inventory stale. Neither method automatically logs
you out.

## Requirements and verification

Use GNOME on **Wayland**, with a working systemd user session. Install the full
runtime, including WebKitGTK 6.0, even if you prefer Native preview. The clipboard
service itself does not load WebKit. Rust is not needed for prebuilt archives.

The intended environment is a recent GNOME distribution, such as Fedora or
Ubuntu. Distribution names (including Arch and derivatives) alone do not prove
binary compatibility. Check the runtime, architecture and Shell version below;
Guided accepts only explicitly listed host platforms. The website keeps this
summary version-independent; the table records specific testing evidence.

Source-level minimums are GTK 4.12 and libadwaita 1.5, plus libsoup 3 and
WebKitGTK 6.0. Prebuilt archives also need compatible native libraries/ABI,
including glibc; those minimums alone do not guarantee a binary will run.
The bundled extension currently declares GNOME Shell 46–51; a newer Shell
release needs compatibility review, not merely newer GTK packages.

| System | Evidence / scope |
| --- | --- |
| Fedora 44 x86_64, GNOME 50.4 | Development use, live Standard install/uninstall and update to 1.1.0 verified; extension activation after login confirmed |
| Ubuntu 26.04.1 x86_64 | Maintainer reports working app and Standard installation/update/removal; 1.1.0 logs confirm Guided install/uninstall with `--yes` and provenance verification during install. Interactive confirmation in published 1.1.0 fails; see below |
| Fedora 44 ARM64 | Native 1.1.0 build/tests and public archive provenance verified; desktop validation remains pending |
| Arch, derivatives, older Ubuntu, other distributions | Not verified for the published binary; do not assume compatibility |

Archives are built on Fedora 44. Standard selects by CPU architecture, not
distribution: this makes it usable on compatible systems, **not a universal Linux
binary**. Native library/ABI requirements still apply. Ubuntu 22.04's standard
desktop stack is below the application's GTK 4.12 / libadwaita 1.5 minimums.
Use only archives actually listed in [Releases](https://github.com/OleksiyM/GnomeClipNotes/releases);
1.0.0 has no ARM64 archive.

The 1.1.0 Guided helper explicitly allows Fedora 44 x86_64/ARM64 and Ubuntu
26.04 x86_64 (including 26.04.1, which reports `VERSION_ID=26.04`).
It uses the Fedora build without relabelling it, and chooses dependency packages
for the **host OS**. An allowlist is not proof of desktop testing on every target.

### Runtime packages

Fedora 44 GNOME desktop:

```sh
sudo dnf install gtk4 libadwaita libsoup3 webkitgtk6.0 glib2 glibc-common systemd gnome-shell curl ca-certificates tar gzip coreutils gawk sed
```

Ubuntu 26.04 GNOME desktop:

```sh
sudo apt install libgtk-4-1 libadwaita-1-0 libsoup-3.0-0 libwebkitgtk-6.0-4 libglib2.0-bin libglib2.0-0t64 libc-bin systemd gnome-shell curl ca-certificates tar gzip coreutils gawk sed
```

Guided additionally needs Python 3. GitHub CLI (`gh`) and the Extensions GUI
are optional. Installing `gnome-shell` on another desktop does not by itself
make that desktop supported. Older distributions may require building from source
and a newer desktop stack, not just these package names.

## Standard installation and updates

**Before running:** install dependencies, save and close every note editor, disable
the extension, and quit the app. Closing Library does not stop the background service:

```sh
gnome-extensions disable gnome-clip-notes@oleksiym.github.io
"$HOME/Applications/GnomeClipNotes/gnome-clip-notes" --quit
```

On a first installation there is nothing to stop. `--quit` does not save open
editors: save and close them first. Then run as your normal user, never with sudo:

In builds with the indicator's **Service** submenu, you can instead save/close
editors, choose **Service → Stop**, then disable the extension. The indicator
remaining visible does not mean the service is running; check its submenu status.

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install.sh | bash
```

The same command updates an existing Standard installation. It downloads a stable
release, verifies SHA256, optionally verifies provenance, stages the archive, and
copies binaries, translations and desktop integration. It does not install
dependencies, stop processes, make database backups or provide rollback.
A failure after replacement starts may leave a partial installation: resolve the
reported cause and rerun. Notes and settings are not installation targets.

If `gh` is missing **or lacks the required flags**, Standard explicitly skips
provenance. To require it:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install.sh | bash -s -- --require-provenance
```

Once verification is attempted, a missing bundle or failed verification stops
installation. Select a specific stable release with `--version v1.1.0`.
An unavailable architecture asset fails before application files are replaced.

For inspect-first use, download the script, read it, then run `bash install.sh`.
HTTPS/repository delivery of the bootstrap is trusted; checking archive integrity
does not authenticate the script itself. See [artifact verification](artifact-verification.md).

### Standard uninstall

Save/close editors and quit the service as above, then:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall.sh | bash
```

This is standalone: no clone, Python helper or installation receipt is needed.
It disables the extension and removes known application files; notes, folders,
History, settings and backups remain. Unrelated files in the app directory remain.

`--purge` is deliberately **not** part of the normal command. Explicitly supplying
it also deletes all contents of the app's data/config directories, including
notes, History, folders and backups stored there. There is no extra confirmation
or undo. Keep any backup you need outside those directories.

## Legacy: Guided installer (Python)

> **Legacy / not recommended for new installations.** Use
> [Standard installation](#standard-installation-and-updates) (`install.sh`)
> instead. The Python Guided helper (`guided-install.sh` / `install-release.py`)
> is kept for backward compatibility and for cleanly uninstalling existing
> Guided installations.

### Migrating from Guided to Standard

Uninstall the existing Guided installation (this preserves all notes, folders,
History, settings, and backups), then run `install.sh`:

```sh
python3 "$HOME/Applications/GnomeClipNotes/install-release.py" --uninstall
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install.sh | bash
```

### Legacy Guided reference

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/guided-install.sh | bash
```

Save and close all editors first. Guided verifies the archive, checks runtime
dependencies, proposes missing packages and asks before replacing application
files. All consent precedes mutation. Package installation requires separate
consent and sudo authorization; the application itself is installed per user.
No repositories, compiler toolchains or GitHub CLI are added.

Guided uses exact editor counts and the application's shared/exclusive update lock,
not process-name guessing. It keeps one recoverable previous set of owned program
files, not a database backup or system-package rollback. An incomplete transaction
reports the saved recovery command. Same-version installation is a no-op; implicit
downgrades and private legacy-ID installations are refused.

Guided verifies provenance automatically when gh is present; an installed but
incompatible gh stops installation. Without gh it reports skipped provenance.
`--require-provenance` makes verification mandatory. For unattended use, `--yes`
accepts app changes only; `--install-deps` additionally authorizes missing system
packages and needs pre-authorized noninteractive sudo. See [distribution](distribution.md).

**Published 1.1.0 limitation:** interactive confirmation fails with a misleading
`confirmation requires /dev/tty` message, including for uninstall. `--yes`
bypasses that prompt only if you explicitly accept the operation; it does not
authorize system package changes. Version 1.1.1 fixes terminal confirmation.
Updating the bootstrap alone does not fix
the helper inside an already published archive or installation.

Guided uninstall works offline from the installed helper:

```sh
python3 "$HOME/Applications/GnomeClipNotes/install-release.py" --uninstall
```

The source-checkout wrapper `scripts/uninstall.sh` is **not** a curl-pipe installer.
It requires the repository; normal users should use the installed helper above.
Notes and settings are preserved.

## After installation — enable clipboard capture

1. **Log out and back in** to load new Shell extension code.
2. Open the **Extensions** application and enable **GnomeClipNotes**. If the global
   user-extension switch is off, enable it too.
3. Without the Extensions GUI, run this after signing back in:

   ```sh
   gnome-extensions enable gnome-clip-notes@oleksiym.github.io
   ```

You can return to this guide after login. Opening Library alone does not activate
the Shell extension. Neither installer claims capture is active immediately after
replacement or enables cached extension code in the old session.

## Manual installation from an archive

Download the matching archive, `SHA256SUMS` and optional attestation bundle from
the same release into an otherwise empty directory. For example:

```sh
archive=gnome-clip-notes-1.1.0-x86_64.tar.gz
sha256sum --check --ignore-missing SHA256SUMS
```

The selected archive must report **OK**. Stop if its entry is missing or any check
fails. Verify provenance as described in [artifact verification](artifact-verification.md)
if desired. Then:

```sh
tar -xzf "$archive" --no-same-owner
cd "${archive%.tar.gz}"
python3 scripts/install-release.py --package-dir .
```

This runs the packaged **Guided** helper without a network bootstrap. Its platform
rules belong to that release, not to a newer script from main. Then follow the
logout/login and extension-enable steps above.

## Locations, source builds and shortcuts

Default binaries live in `~/Applications/GnomeClipNotes`; both methods keep
`gnome-clip-notes` XDG data/config paths and the same desktop ID/extension UUID.
Standard accepts `GNOME_CLIP_NOTES_APP_DIR`; Guided accepts `--app-dir PATH`.
Both honor `XDG_DATA_HOME` and `XDG_CONFIG_HOME`; repeat the same overrides for
updates and removal.

A source checkout can run `bash scripts/install.sh` to build an archive and use
the Guided helper. `scripts/build-package.sh` creates local archives; they have
no GitHub provenance attestation.

If Super+V conflicts with GNOME's calendar, the app offers to free just that
binding with consent. Settings → Shortcuts also offers Resolve. Super+M and other
calendar bindings remain. The installer never changes GNOME shortcuts; an accepted
calendar change persists after uninstall.

## Linux desktop companion (optional)

**GnomeClipNotes Companion** (`gnome-clip-notes-companion`) is a standalone
GTK4/libadwaita notes client that connects locally or over SSH to
`gnome-clip-notes --bridge`. It ships in its own release archive
(`gnome-clip-notes-companion-<VERSION>-<ARCH>.tar.gz`) and never touches
`~/Applications/GnomeClipNotes`, the GNOME Shell extension, `data.db`, or main
`settings.json`.

### Runtime dependencies

- **Fedora:** `gtk4`, `libadwaita`, `libsoup3`, `webkitgtk6.0`, `openssh-clients`
- **Ubuntu:** `libgtk-4-1`, `libadwaita-1-0`, `libsoup-3.0-0`, `libwebkitgtk-6.0-4`, `openssh-client`
- **Arch / derivatives (e.g. Omarchy):** `gtk4`, `libadwaita`, `libsoup3`, `webkitgtk-6.0`, `openssh`

WebKitGTK 6.0 is required at runtime even if you later choose Native preview.
On minimal desktops where it is not preinstalled, install your distribution's
WebKitGTK 6.0 package via its package manager before launching the companion.

### SSH setup (remote notes)

SSH mode runs `ssh` in non-interactive `BatchMode=yes` and cannot prompt for a
password:

1. On the Linux host running `gnome-clip-notes`, make sure the SSH server (`sshd`)
   is enabled and reachable.
2. On the client machine, set up key-based authentication and verify passwordless
   login:

```sh
ssh-keygen -t ed25519
ssh-copy-id user@host
```

### Standalone install and update

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install-companion.sh | bash
```

Supported flags:

- `--version vX.Y.Z` — install a specific stable release tag instead of the latest release.
- `--require-provenance` — require `gh attestation verify` with full SLSA provenance flags.
- `-h`, `--help` — show usage.

The binary installs to `~/Applications/GnomeClipNotesCompanion` by default;
override it with `GNOME_CLIP_NOTES_COMPANION_APP_DIR`. The script also honors
`XDG_DATA_HOME` and `XDG_CONFIG_HOME`, installs the desktop launcher and icon
(`io.github.OleksiyM.GnomeClipNotes.Companion`), and refreshes desktop/icon caches
when the tools are available.

### Uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall-companion.sh | bash
```

Pass `--purge` to also remove Companion configuration
(`$XDG_CONFIG_HOME/gnome-clip-notes/companion.json` and legacy `client.json`).
The Companion autostart entry (`$XDG_CONFIG_HOME/autostart/io.github.OleksiyM.GnomeClipNotes.Companion.desktop`)
is always removed during uninstall. Main `settings.json`, `data.db`, notes, and
backups are always preserved.

### System tray icon and launch at login

- **Show tray icon** (on by default in **Settings…**) registers a StatusNotifierItem
  icon with **Open**, **Create Note**, **Settings…**, **About**, and **Quit**
  (supported on desktops with an AppIndicator / StatusNotifierItem host, such as
  Ubuntu 26.04 or Fedora 44 with the AppIndicator extension). Closing the window
  hides it to the tray only while a tray host is active.
- **Launch at login** writes
  `$XDG_CONFIG_HOME/autostart/io.github.OleksiyM.GnomeClipNotes.Companion.desktop`
  (passing `--hidden` when the tray icon is enabled; if no tray host appears
  within a few seconds, the window opens normally so it is never stranded hidden).
- Use `--hidden` to start in the tray or `--toggle` to show/hide a running
  single-instance companion from a shortcut. Launching with explicit `--local` or
  `--ssh` flags stays independent (`NON_UNIQUE`).

### Manual archive installation and launch

Download `gnome-clip-notes-companion-<VERSION>-<ARCH>.tar.gz`, `SHA256SUMS`, and
(optionally) the `.sigstore.json` attestation bundle from
[GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases), verify the
checksum with `sha256sum --check --ignore-missing SHA256SUMS`, extract with
`tar -xzf`, copy `target/release/gnome-clip-notes-companion` to your chosen
directory, and register the desktop entry with
`gnome-clip-notes-companion --install-desktop` (or install
`data/io.github.OleksiyM.GnomeClipNotes.Companion.desktop.in` and `.svg`).

Launch **GnomeClipNotes Companion** from your application menu, or run:

```sh
~/Applications/GnomeClipNotesCompanion/gnome-clip-notes-companion --local
~/Applications/GnomeClipNotesCompanion/gnome-clip-notes-companion --ssh user@host
```

Use `--bridge-path` or `--remote-bridge-path` if `gnome-clip-notes` is not in a
default lookup path.

## macOS companion (optional)

**GnomeClipNotes Companion for macOS** is a standalone native **SwiftUI + WKWebView**
client (zero external Swift dependencies) that connects to your Linux hub over SSH
using the existing `gnome-clip-notes --bridge` JSONL protocol.

### Requirements

- **macOS 14 (Sonoma)** or newer (Apple Silicon `arm64` or Intel `x86_64`).
- Passwordless SSH key access (`BatchMode=yes`) to a Linux machine running
  `gnome-clip-notes` `1.7.0+` with an active SSH server (`sshd`). Interactive
  password prompts are not supported; on your Mac, generate and copy a key if
  you have not already:

  ```sh
  ssh-keygen -t ed25519
  ssh-copy-id user@host
  ```

### One-line install and uninstall

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install-companion-macos.sh | bash
```

The installer detects `arm64` / `x86_64`, verifies `SHA256SUMS` (and optional or
`--require-provenance` GitHub attestation), mounts the DMG, installs
**GnomeClipNotes Companion.app** into `/Applications` (or `~/Applications`,
overridable with `GNOME_CLIP_NOTES_COMPANION_APP_DIR`), and clears
`com.apple.quarantine` on the ad-hoc signed bundle. Supports `--version vX.Y.Z`
and `--require-provenance`.

Uninstall (removes the app bundle and LaunchAgent plist; add `--purge` to also
delete `~/Library/Application Support/GnomeClipNotesCompanion`):

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall-companion-macos.sh | bash
```

### Manual DMG install

1. Download the matching DMG from
   [GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases):
   - Apple Silicon: `gnome-clip-notes-companion-<VERSION>-macos-arm64.dmg`
   - Intel: `gnome-clip-notes-companion-<VERSION>-macos-x86_64.dmg`
2. Optionally verify `SHA256SUMS` (`sha256sum --check --ignore-missing SHA256SUMS`
   or `shasum -a 256 -c`) and its `.sigstore.json` attestation bundle with
   `gh attestation verify`.
3. Open the DMG and drag **GnomeClipNotes Companion.app** into `/Applications`.
4. Release DMGs are ad-hoc signed without Apple Developer ID notarization. If
   macOS Gatekeeper blocks the first launch, clear the quarantine attribute:

   ```sh
   xattr -dr com.apple.quarantine "/Applications/GnomeClipNotes Companion.app"
   ```

### Menu bar, launch at login, and settings

- Configuration is stored at
  `~/Library/Application Support/GnomeClipNotesCompanion/companion.json`
  (`0700` directory, `0600` file).
- **Show icon in menu bar** (on by default) adds a Menu Bar icon with **Open**,
  **Create Note**, **Settings…**, **About**, and **Quit**. Closing the window
  hides both the window and Dock icon while keeping the SSH connection active.
- **Launch at login** writes a standard per-user LaunchAgent at
  `~/Library/LaunchAgents/io.github.OleksiyM.GnomeClipNotes.Companion.plist`
  (managed under *System Settings → General → Login Items*).

### Building from source

No full Xcode is required — Apple Command Line Tools (`xcode-select --install`)
are enough to run `swift test` and build `.app`/`.dmg` bundles for `arm64` or
`x86_64`. See [companion-macos/README.md](../companion-macos/README.md).

## IDE companion extension (optional)

Starting with `1.6.0`, each release also publishes `gnome-clip-notes-ide-<VERSION>.vsix`
alongside its checksum and provenance bundle. This extension connects **Antigravity IDE**,
**VSCodium**, or **VS Code** (`>= 1.85.0`) to your local notes via `gnome-clip-notes --bridge`.

1. Install or update the desktop app (`1.6.0` or newer for browsing and editing;
   `1.6.1+` for hover metadata; `1.7.0+` for `New Note`, `Search Notes`,
   `Rename Note`, and `Move Note to Folder...`) using Standard, Guided, or
   manual archive installation.
2. Download `gnome-clip-notes-ide-<VERSION>.vsix` from
   [GitHub Releases](https://github.com/OleksiyM/GnomeClipNotes/releases) (verify with
   `sha256sum --check --ignore-missing SHA256SUMS` or `gh attestation verify` if desired).
3. Install the `.vsix` via **Extensions → `...` → Install from VSIX...**, or from a terminal:

   ```sh
   antigravity-ide --install-extension gnome-clip-notes-ide-1.8.0.vsix  # Antigravity IDE
   codium --install-extension gnome-clip-notes-ide-1.8.0.vsix   # VSCodium
   code --install-extension gnome-clip-notes-ide-1.8.0.vsix     # VS Code
   ```

4. By default, `gnomeClipNotes.connectionMode` is `"local"` and
   `gnomeClipNotes.bridgePath` (`"gnome-clip-notes"`) checks `PATH` first and
   falls back to `~/Applications/GnomeClipNotes/gnome-clip-notes` and
   `~/.local/bin/gnome-clip-notes`. If your binary is in another location, set
   **`gnomeClipNotes.bridgePath`** in the IDE settings (`~/` is expanded).
   To edit notes from another machine (such as macOS) over SSH without a
   wrapper script, set **`gnomeClipNotes.connectionMode`** to `"ssh"` and
   configure **`gnomeClipNotes.sshHost`** (plus optional
   **`gnomeClipNotes.remoteBridgePath`**).

The companion extension does not require bundling SQLite or D-Bus dependencies and
does not hold `update.lock` between requests, so app updates remain safe while your
IDE is open. See [companion-ide/README.md](../companion-ide/README.md) for commands
and building the `.vsix` from source. For AI agents using the same `--bridge`
protocol (Antigravity, Codex, Claude Code, OpenClaw), see
[companion-skill/README.md](../companion-skill/README.md).
