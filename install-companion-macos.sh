#!/usr/bin/env bash
# Standalone install/update script for GnomeClipNotes Companion on macOS.
# Compatible with macOS built-in Bash 3.2.
# Keep the entry point inside a function so curl | bash reads it before execution.
gcn_companion_macos_install() (
    set -euo pipefail
    fail() { printf 'Install failed: %s\n' "$*" >&2; exit 1; }
    trap 'printf "Installation did not complete. See the error above; fix it and rerun.\n" >&2' ERR

    repo=OleksiyM/GnomeClipNotes
    app_name='GnomeClipNotes Companion.app'
    custom_app_dir=${GNOME_CLIP_NOTES_COMPANION_APP_DIR:-}
    tag=''
    require_provenance=no
    while (($#)); do
        case "$1" in
            --version)
                [[ $# -ge 2 ]] || fail '--version needs a tag such as v1.7.0'
                tag=$2; shift 2 ;;
            --require-provenance) require_provenance=yes; shift ;;
            -h|--help)
                printf '%s\n' 'macOS Companion install/update: bash install-companion-macos.sh [--version v1.7.0] [--require-provenance]' \
                    'Downloads the matching DMG, verifies SHA-256 (and optional/required GitHub provenance),' \
                    'installs GnomeClipNotes Companion.app to /Applications (or ~/Applications if unwritable),' \
                    'and clears com.apple.quarantine on the ad-hoc signed bundle.' \
                    'Override the target directory with GNOME_CLIP_NOTES_COMPANION_APP_DIR.'
                exit 0 ;;
            *) fail "Unknown option: $1" ;;
        esac
    done

    [[ $EUID -ne 0 ]] || fail 'Run as your desktop user, not with sudo.'
    [[ "$(uname -s)" == Darwin ]] || fail 'This installer is for macOS only.'

    for tool in curl awk mktemp uname hdiutil rm mv mkdir cp; do
        command -v "$tool" >/dev/null || fail "Missing required tool: $tool"
    done
    if command -v shasum >/dev/null; then
        hash_mode=shasum
    elif command -v sha256sum >/dev/null; then
        hash_mode=sha256sum
    else
        fail 'Missing shasum or sha256sum.'
    fi

    case "$(uname -m)" in
        arm64|aarch64) arch=arm64 ;;
        x86_64) arch=x86_64 ;;
        *) fail 'Only arm64 (Apple Silicon) and x86_64 (Intel) DMGs are supported.' ;;
    esac

    if [[ -n "$custom_app_dir" ]]; then
        [[ $custom_app_dir == /* && $custom_app_dir != / ]] || fail 'GNOME_CLIP_NOTES_COMPANION_APP_DIR must be an absolute, non-root path.'
        app_dir=$custom_app_dir
    elif [[ -d /Applications && -w /Applications ]]; then
        app_dir=/Applications
    else
        app_dir="$HOME/Applications"
    fi

    download=(curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --connect-timeout 15 --max-time 300)
    if [[ -z "$tag" ]]; then
        latest=$("${download[@]}" --head --output /dev/null --write-out '%{url_effective}' "https://github.com/$repo/releases/latest")
        [[ $latest == "https://github.com/$repo/releases/tag/"* ]] || fail 'No stable release found.'
        tag=${latest##*/}
    fi
    [[ $tag =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || fail 'Expected a stable tag such as v1.7.0.'

    archive="gnome-clip-notes-companion-${tag#v}-macos-${arch}.dmg"
    url="https://github.com/$repo/releases/download/$tag"
    temporary=$(mktemp -d "${TMPDIR:-/tmp}/gnome-clip-notes-companion-macos.XXXXXXXX")
    mount_point="$temporary/mount"
    mounted=no
    cleanup() {
        if [[ $mounted == yes ]]; then
            hdiutil detach "$mount_point" -quiet >/dev/null 2>&1 || hdiutil detach "$mount_point" -force -quiet >/dev/null 2>&1 || true
        fi
        rm -rf -- "$temporary"
    }
    trap cleanup EXIT

    printf '\n📦 GnomeClipNotes Companion for macOS %s · %s\n\n⬇️  Downloading DMG…\n' "$tag" "$arch"
    "${download[@]}" --output "$temporary/$archive" "$url/$archive"
    "${download[@]}" --output "$temporary/SHA256SUMS" "$url/SHA256SUMS"

    printf '\n🔒 Verifying SHA-256…\n'
    hash=$(awk -v name="$archive" '$2 == name || $2 == "*" name { print $1 }' "$temporary/SHA256SUMS")
    [[ $hash =~ ^[0-9a-fA-F]{64}$ ]] || fail 'Missing or duplicate archive checksum.'
    if [[ $hash_mode == shasum ]]; then
        (cd "$temporary" && printf '%s  %s\n' "$hash" "$archive" | shasum -a 256 -c - >/dev/null 2>&1) || fail 'SHA-256 mismatch. Nothing installed.'
    else
        (cd "$temporary" && printf '%s  %s\n' "$hash" "$archive" | sha256sum --check --status -) || fail 'SHA-256 mismatch. Nothing installed.'
    fi
    printf '✅ SHA-256 verified.\n'

    # Probe capabilities, not gh's version string. Old gh is optional too.
    verify=no
    if command -v gh >/dev/null && help=$(gh attestation verify --help 2>/dev/null); then
        verify=yes
        for option in --bundle --repo --signer-workflow --source-ref --cert-oidc-issuer --deny-self-hosted-runners --predicate-type; do
            [[ $help == *"$option"* ]] || verify=no
        done
    fi
    if [[ $verify == yes ]]; then
        printf '\n🛡️  Verifying release provenance…\n'
        "${download[@]}" --output "$temporary/$archive.sigstore.json" "$url/$archive.sigstore.json"
        gh attestation verify "$temporary/$archive" \
            --bundle "$temporary/$archive.sigstore.json" --repo "$repo" \
            --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/$tag" \
            --cert-oidc-issuer https://token.actions.githubusercontent.com \
            --deny-self-hosted-runners --predicate-type https://slsa.dev/provenance/v1
        printf '✅ Provenance verified.\n'
    elif [[ $require_provenance == yes ]]; then
        fail '--require-provenance needs gh with the required attestation flags. Install or update gh from a trusted source.'
    else
        printf '%s\n' '' 'ℹ️  Provenance skipped: gh is missing or too old. SHA-256 integrity passed.' \
            'For signed verification, install/update gh and rerun with --require-provenance.'
    fi

    printf '\n💿 Mounting DMG and installing to %s…\n' "$app_dir"
    mkdir -p "$mount_point"
    hdiutil attach -nobrowse -readonly -mountpoint "$mount_point" "$temporary/$archive" >/dev/null
    mounted=yes
    [[ -d "$mount_point/$app_name" ]] || fail "DMG does not contain $app_name. Nothing installed."

    mkdir -p "$app_dir"
    dest_app="$app_dir/$app_name"
    staged_app="$app_dir/.$app_name.staging.$$"
    rm -rf -- "$staged_app"
    if command -v ditto >/dev/null; then
        ditto "$mount_point/$app_name" "$staged_app"
    else
        cp -R "$mount_point/$app_name" "$staged_app"
    fi
    rm -rf -- "$dest_app"
    mv -- "$staged_app" "$dest_app"

    hdiutil detach "$mount_point" -quiet >/dev/null 2>&1 || hdiutil detach "$mount_point" -force -quiet >/dev/null 2>&1 || true
    mounted=no

    # Release DMGs are ad-hoc signed (not notarized with an Apple Developer ID).
    # Clear Gatekeeper quarantine after integrity/provenance checks above pass.
    if command -v xattr >/dev/null; then
        xattr -dr com.apple.quarantine "$dest_app" 2>/dev/null || true
    fi

    printf '%s\n' '' '✅ Installed successfully.' \
        'ℹ️  This release is ad-hoc signed (not Apple notarized); com.apple.quarantine was cleared after verification.' \
        "💡 Launch with: open \"$dest_app\""
)
gcn_companion_macos_install "$@"
