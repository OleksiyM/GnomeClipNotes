#!/usr/bin/env bash
# Standalone removal for GnomeClipNotes Companion.
# Leaves the main GnomeClipNotes app, Shell extension, data.db and settings.json untouched.
gcn_companion_uninstall() (
    set -euo pipefail
    fail() { printf 'Uninstall failed: %s\n' "$*" >&2; exit 1; }
    app_id=io.github.OleksiyM.GnomeClipNotes.Companion
    app_dir=${GNOME_CLIP_NOTES_COMPANION_APP_DIR:-"$HOME/Applications/GnomeClipNotesCompanion"}
    data_dir=${XDG_DATA_HOME:-"$HOME/.local/share"}
    config_dir=${XDG_CONFIG_HOME:-"$HOME/.config"}
    purge=no
    for arg in "$@"; do
        case "$arg" in
            --purge) purge=yes ;;
            -h|--help)
                printf '%s\n' 'Companion uninstall: bash uninstall-companion.sh [--purge]' \
                    'Removes only GnomeClipNotes Companion and its desktop integration.' \
                    'Companion settings are kept unless --purge is explicitly supplied.' \
                    'With --purge, only companion.json and client.json are removed; main settings.json and notes are always kept.'
                exit 0 ;;
            *) fail "Unknown option: $arg" ;;
        esac
    done
    printf '%s\n' '' '📦 GnomeClipNotes Companion · Uninstall' ''
    [[ $EUID -ne 0 ]] || fail 'Run as your desktop user, not with sudo.'
    for directory in "$app_dir" "$data_dir" "$config_dir"; do
        [[ $directory == /* && $directory != / ]] || fail 'Installation and XDG paths must be absolute, non-root paths.'
    done
    printf '🗑️  Removing companion application and desktop integration…\n'
    rm -f -- "$app_dir/gnome-clip-notes-companion" \
        "$data_dir/applications/$app_id.desktop" \
        "$data_dir/icons/hicolor/scalable/apps/$app_id.svg" \
        "$config_dir/autostart/$app_id.desktop"
    # Leave unrelated files in the installation directory alone.
    rmdir -- "$app_dir" 2>/dev/null || true
    if [[ $purge == yes ]]; then
        printf '%s\n' '⚠️  Removing companion configuration (companion.json and client.json).'
        rm -f -- "$config_dir/gnome-clip-notes/companion.json" \
            "$config_dir/gnome-clip-notes/client.json"
    else
        printf '%s\n' '📝 Companion configuration was kept.'
    fi
    if command -v update-desktop-database >/dev/null; then update-desktop-database "$data_dir/applications" || true; fi
    if command -v gtk-update-icon-cache >/dev/null; then gtk-update-icon-cache -f -t "$data_dir/icons/hicolor" 2>/dev/null || true; fi
    printf '%s\n' '' '✅ GnomeClipNotes Companion uninstalled.'
)
gcn_companion_uninstall "$@"
