# GnomeClipNotes Companion for macOS

A lightweight native **SwiftUI + WKWebView** desktop client for browsing, searching,
filtering, creating, and editing your saved notes over SSH (or locally) via the
existing `gnome-clip-notes --bridge` JSONL protocol.

Zero external Swift packages and no full Xcode required — builds with Apple
Command Line Tools alone on macOS 14 or newer (Apple Silicon and Intel).

## Requirements

- **macOS 14 (Sonoma)** or newer (tested target range includes macOS 14, 15, and 27)
- **Apple Command Line Tools** (`xcode-select --install`) for building from source
- Passwordless SSH key access (`BatchMode=yes`) to your Linux hub running
  `gnome-clip-notes` `1.7.0+` with an active SSH server (`sshd`). Interactive
  password login is not supported — on your Mac, set up a key once:

  ```sh
  ssh-keygen -t ed25519
  ssh-copy-id user@host
  ```

## Build, test, and run from source

From inside `companion-macos/`:

```sh
# Run CompanionCore unit tests
swift test

# Run directly from SwiftPM
swift run

# Build .app and .dmg for your Mac architecture
./scripts/build-macos-app.sh --dmg

# Cross-build Intel (.dmg) on Apple Silicon / CI
./scripts/build-macos-app.sh --arch x86_64 --dmg
```

`build-macos-app.sh` writes `GnomeClipNotes Companion.app` and (with `--dmg`)
`gnome-clip-notes-companion-<VERSION>-macos-<ARCH>.dmg` into `../dist/`
(override with `--output-dir DIR`). When `create-dmg` is installed (for example,
via `brew install create-dmg`), it builds a Finder layout with an `/Applications`
drop-link; otherwise it falls back cleanly to `hdiutil`.

## Gatekeeper note and release installer

To install the latest release DMG with SHA-256 verification (and optional GitHub
provenance) plus automatic quarantine cleanup:

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/install-companion-macos.sh | bash
```

To uninstall (add `--purge` to remove settings in `~/Library/Application Support/GnomeClipNotesCompanion`):

```sh
curl -fsSL https://raw.githubusercontent.com/OleksiyM/GnomeClipNotes/main/uninstall-companion-macos.sh | bash
```

Prebuilt release DMGs are ad-hoc signed (not notarized with an Apple Developer ID).
If installing a DMG manually and macOS reports it as damaged or from an
unidentified developer, clear the quarantine attribute after dragging it to
`/Applications`:

```sh
xattr -dr com.apple.quarantine "/Applications/GnomeClipNotes Companion.app"
```

Locally built apps produced by `./scripts/build-macos-app.sh` do not have a
quarantine attribute.

## Menu bar and launch at login

- **Menu bar icon:** enabled by default (`Show icon in menu bar` in **Settings**)
  with quick actions for **Open**, **Create Note**, **Settings…**, **About**,
  and **Quit**. Closing the main window hides both the window and Dock icon while
  keeping the SSH session active; opening a window restores the Dock icon.
- **Launch at login:** managed via a standard per-user LaunchAgent at
  `~/Library/LaunchAgents/io.github.OleksiyM.GnomeClipNotes.Companion.plist`
  (works with ad-hoc signed builds and appears under
  *System Settings → General → Login Items*).

## Configuration and security

- Settings live at `~/Library/Application Support/GnomeClipNotesCompanion/companion.json`
  (`0700` directory, `0600` file).
- SSH mode invokes `/usr/bin/ssh` with `BatchMode=yes`, `ServerAliveInterval=10`,
  `ServerAliveCountMax=2`, and `ConnectTimeout=10`, validates the SSH host, and
  quotes custom remote bridge paths safely.
- **No delete method in `--bridge`:** deleting moves a note to a folder named
  `Trash` (case-insensitive). Items in `Trash` are hidden from the global
  **All Notes** view.
- **Safe Markdown preview:** the built-in zero-dependency GFM renderer escapes raw
  HTML literally, converts images to `[image: alt]` placeholders, restricts links
  to `http://`, `https://`, and `#` fragments, enforces a strict CSP, and disables
  JavaScript inside `WKWebView`.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Cmd+N` | New Note (saved to a folder on first save) |
| `Cmd+S` | Save current note |
| `Cmd+F` | Focus search field |
| `Cmd+Shift+P` | Toggle Editor / Preview |
| `Cmd+R` | Reconnect |
| `Cmd+,` | Connection Settings |
