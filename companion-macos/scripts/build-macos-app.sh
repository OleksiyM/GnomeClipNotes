#!/usr/bin/env bash
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
pkg_dir=$(cd -- "${script_dir}/.." && pwd)
repo_dir=$(cd -- "${pkg_dir}/.." && pwd)

arch=host
version=''
make_dmg=no
make_zip=no
output_dir="${repo_dir}/dist"

while (($#)); do
    case "$1" in
        --arch)
            [[ $# -ge 2 ]] || { printf 'Missing value for --arch\n' >&2; exit 1; }
            arch=$2; shift 2 ;;
        --version)
            [[ $# -ge 2 ]] || { printf 'Missing value for --version\n' >&2; exit 1; }
            version=$2; shift 2 ;;
        --dmg) make_dmg=yes; shift ;;
        --zip) make_zip=yes; shift ;;
        --output-dir)
            [[ $# -ge 2 ]] || { printf 'Missing value for --output-dir\n' >&2; exit 1; }
            output_dir=$2; shift 2 ;;
        -h|--help)
            printf '%s\n' \
                'Usage: build-macos-app.sh [--arch host|arm64|x86_64] [--version X.Y.Z] [--dmg] [--zip] [--output-dir DIR]' \
                'Builds GnomeClipNotes Companion.app using SwiftPM and optionally packages .dmg and/or .zip.'
            exit 0 ;;
        *) printf 'Unknown option: %s\n' "$1" >&2; exit 1 ;;
    esac
done

case "$arch" in
    host|arm64|x86_64) ;;
    *) printf 'Unsupported architecture: %s (expected host, arm64, or x86_64)\n' "$arch" >&2; exit 1 ;;
esac

if [[ -z "$version" ]]; then
    if [[ -f "${repo_dir}/Cargo.toml" ]]; then
        version=$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)"/\1/p' "${repo_dir}/Cargo.toml" | head -n 1)
    fi
    [[ -n "$version" ]] || version='0.0.0'
fi

build_args=(-c release)
if [[ "$arch" != host ]]; then
    build_args+=(--arch "$arch")
fi

printf 'Building GnomeClipNotesCompanion (%s, version %s)...\n' "$arch" "$version"
(cd "$pkg_dir" && swift build "${build_args[@]}")
bin_dir=$(cd "$pkg_dir" && swift build "${build_args[@]}" --show-bin-path)
binary="${bin_dir}/GnomeClipNotesCompanion"
[[ -x "$binary" ]] || { printf 'Built binary not found: %s\n' "$binary" >&2; exit 1; }

resolved_arch=$arch
if [[ "$resolved_arch" == host ]]; then
    resolved_arch=$(uname -m)
    case "$resolved_arch" in
        arm64|aarch64) resolved_arch=arm64 ;;
        x86_64) resolved_arch=x86_64 ;;
    esac
fi

mkdir -p "$output_dir"
output_dir=$(cd -- "$output_dir" && pwd)

app_name='GnomeClipNotes Companion.app'
work_dir=$(mktemp -d "${TMPDIR:-/tmp}/gcn-macos-bundle.XXXXXXXX")
trap 'rm -rf -- "$work_dir"' EXIT

app_path="${work_dir}/${app_name}"
mkdir -p "${app_path}/Contents/MacOS" "${app_path}/Contents/Resources"
cp "$binary" "${app_path}/Contents/MacOS/GnomeClipNotesCompanion"
chmod 0755 "${app_path}/Contents/MacOS/GnomeClipNotesCompanion"

# Preserve minos 14.0 while stamping the actual build SDK version so macOS 26/27
# enables Liquid Glass window/toolbar styling instead of Sonoma compatibility mode.
if command -v xcrun >/dev/null && command -v vtool >/dev/null; then
    sdk_version=$(xcrun --show-sdk-version 2>/dev/null || true)
    if [[ -n "$sdk_version" ]]; then
        vtool -set-build-version macos 14.0 "$sdk_version" -replace \
            -output "${app_path}/Contents/MacOS/GnomeClipNotesCompanion" \
            "${app_path}/Contents/MacOS/GnomeClipNotesCompanion"
    fi
fi

if command -v swift >/dev/null && command -v iconutil >/dev/null; then
    iconset="${work_dir}/AppIcon.iconset"
    swift "${script_dir}/generate-icon.swift" "$iconset"
    iconutil -c icns "$iconset" -o "${app_path}/Contents/Resources/AppIcon.icns"
fi

cat > "${app_path}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>GnomeClipNotesCompanion</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.OleksiyM.GnomeClipNotes.Companion</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>GnomeClipNotes Companion</string>
    <key>CFBundleDisplayName</key>
    <string>GnomeClipNotes Companion</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${version}</string>
    <key>CFBundleVersion</key>
    <string>${version}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
EOF

if command -v codesign >/dev/null; then
    codesign --force --deep --sign - "$app_path"
fi

# Always copy the ready .app bundle to output_dir.
rm -rf -- "${output_dir}/${app_name}"
cp -R "$app_path" "${output_dir}/${app_name}"
printf 'Created %s\n' "${output_dir}/${app_name}"

asset_base="gnome-clip-notes-companion-${version}-macos-${resolved_arch}"

if [[ "$make_zip" == yes ]]; then
    zip_path="${output_dir}/${asset_base}.zip"
    rm -f -- "$zip_path"
    ditto -c -k --sequesterRsrc --keepParent "$app_path" "$zip_path"
    printf 'Created %s\n' "$zip_path"
fi

if [[ "$make_dmg" == yes ]]; then
    dmg_path="${output_dir}/${asset_base}.dmg"
    dmg_stage="${work_dir}/dmg-stage"
    mkdir -p "$dmg_stage"
    cp -R "$app_path" "${dmg_stage}/${app_name}"
    rm -f -- "$dmg_path"

    dmg_created=no
    if command -v create-dmg >/dev/null; then
        if create-dmg \
            --volname "GnomeClipNotes Companion" \
            --window-size 540 360 \
            --icon-size 96 \
            --icon "${app_name}" 130 180 \
            --app-drop-link 410 180 \
            "$dmg_path" \
            "$dmg_stage"; then
            dmg_created=yes
        else
            printf 'create-dmg failed; falling back to hdiutil.\n' >&2
            rm -f -- "$dmg_path"
        fi
    fi
    if [[ "$dmg_created" != yes ]]; then
        ln -s /Applications "${dmg_stage}/Applications"
        hdiutil create \
            -volname "GnomeClipNotes Companion" \
            -srcfolder "$dmg_stage" \
            -ov \
            -format UDZO \
            "$dmg_path"
    fi
    printf 'Created %s\n' "$dmg_path"
fi
