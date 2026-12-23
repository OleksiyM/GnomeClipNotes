#!/usr/bin/env bash
# Standalone removal for GnomeClipNotes Companion on macOS.
# Compatible with macOS built-in Bash 3.2.
gcn_companion_macos_uninstall() (
    set -euo pipefail
    fail() { printf 'Uninstall failed: %s\n' "$*" >&2; exit 1; }

    app_name='GnomeClipNotes Companion.app'
    plist_path="$HOME/Library/LaunchAgents/io.github.OleksiyM.GnomeClipNotes.Companion.plist"
    config_dir="$HOME/Library/Application Support/GnomeClipNotesCompanion"
    custom_app_dir=${GNOME_CLIP_NOTES_COMPANION_APP_DIR:-}
    purge=no

    for arg in "$@"; do
        case "$arg" in
            --purge) purge=yes ;;
            -h|--help)
                printf '%s\n' 'macOS Companion uninstall: bash uninstall-companion-macos.sh [--purge]' \
                    'Removes GnomeClipNotes Companion.app and its per-user LaunchAgent plist.' \
                    'Configuration in ~/Library/Application Support/GnomeClipNotesCompanion is kept unless --purge is supplied.'
                exit 0 ;;
            *) fail "Unknown option: $arg" ;;
        esac
    done

    printf '%s\n' '' '📦 GnomeClipNotes Companion for macOS · Uninstall' ''
    [[ $EUID -ne 0 ]] || fail 'Run as your desktop user, not with sudo.'

    if [[ -n "$custom_app_dir" ]]; then
        [[ $custom_app_dir == /* && $custom_app_dir != / ]] || fail 'GNOME_CLIP_NOTES_COMPANION_APP_DIR must be an absolute, non-root path.'
        if [[ -e "$custom_app_dir/$app_name" ]]; then
            printf '🗑️  Removing %s…\n' "$custom_app_dir/$app_name"
            rm -rf -- "$custom_app_dir/$app_name"
        fi
    else
        for candidate in "/Applications/$app_name" "$HOME/Applications/$app_name"; do
            if [[ -e "$candidate" && -w "$(dirname "$candidate")" ]]; then
                printf '🗑️  Removing %s…\n' "$candidate"
                rm -rf -- "$candidate"
            fi
        done
    fi

    if [[ -e "$plist_path" ]]; then
        printf '🗑️  Removing LaunchAgent %s…\n' "$plist_path"
        rm -f -- "$plist_path"
    fi

    if [[ $purge == yes ]]; then
        printf '%s\n' '⚠️  Removing Companion settings in ~/Library/Application Support/GnomeClipNotesCompanion.'
        rm -rf -- "$config_dir"
    else
        printf '%s\n' '📝 Companion settings were kept.'
    fi

    printf '%s\n' '' '✅ GnomeClipNotes Companion uninstalled.'
)
gcn_companion_macos_uninstall "$@"
