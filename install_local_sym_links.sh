#!/usr/bin/env bash
# Development install for TweaksPlus.
#
# Builds the project and links the executable and icons from this checkout into
# ~/.local, so a plain `cargo build` is enough to update the installed app.
# The desktop entry is regenerated with an absolute Exec path so it also works
# when ~/.local/bin is not on PATH.
#
# Usage:
#   ./install_local_sym_links.sh            # link target/debug/tweaksplus
#   ./install_local_sym_links.sh --release  # link target/release/tweaksplus
#   PROFILE=release ./install_local_sym_links.sh

set -euo pipefail

APP_ID="com.mkhrussell.TweaksPlus"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

usage() {
    printf 'Usage: %s [--debug|--release]\n' "$0"
}

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

profile="${PROFILE:-debug}"
case "${1:-}" in
    ""|--debug) profile=debug ;;
    --release) profile=release ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
esac
[[ "$profile" == debug || "$profile" == release ]] || die "PROFILE must be debug or release"

binary="$repo_root/target/$profile/tweaksplus"
desktop_source="$repo_root/data/$APP_ID.desktop"
svg_source="$repo_root/data/icons/hicolor/scalable/apps/$APP_ID.svg"
png_source="$repo_root/data/icons/hicolor/512x512/apps/$APP_ID.png"

for source in "$desktop_source" "$svg_source" "$png_source"; do
    [[ -f "$source" ]] || die "missing source file: $source"
done

command -v cargo >/dev/null 2>&1 || die "cargo is required to build TweaksPlus"

# Some systems have rustup installed without a default toolchain selected.
if ! cargo --version >/dev/null 2>&1 && command -v rustup >/dev/null 2>&1; then
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
fi

if [[ "$profile" == release ]]; then
    cargo build --release --manifest-path "$repo_root/Cargo.toml"
else
    cargo build --manifest-path "$repo_root/Cargo.toml"
fi
[[ -x "$binary" ]] || die "build finished but $binary is missing"

local_bin="$HOME/.local/bin"
local_apps="$HOME/.local/share/applications"
local_icons="$HOME/.local/share/icons/hicolor"

install -d "$local_bin" "$local_apps" \
    "$local_icons/scalable/apps" "$local_icons/512x512/apps"

# A symlink keeps the launcher pointing at the most recently built binary.
ln -sfn "$binary" "$local_bin/tweaksplus"

# The desktop file cannot be a symlink: its Exec line needs the absolute path
# to the binary, which is written here from the checked-in template.
awk -v exe="$local_bin/tweaksplus" '
    /^Exec=/ { print "Exec=" exe; next }
    /^TryExec=/ { next }
    { print }
    END { print "TryExec=" exe }
' "$desktop_source" >"$local_apps/$APP_ID.desktop.tmp"
mv -f "$local_apps/$APP_ID.desktop.tmp" "$local_apps/$APP_ID.desktop"

# Symlinked icons follow edits to the source assets without reinstalling.
ln -sfn "$svg_source" "$local_icons/scalable/apps/$APP_ID.svg"
ln -sfn "$png_source" "$local_icons/512x512/apps/$APP_ID.png"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$local_apps" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$local_icons" >/dev/null 2>&1 || true
fi

printf 'Linked TweaksPlus (%s build) into %s/.local\n' "$profile" "$HOME"
printf 'Binary:  %s -> %s\n' "$local_bin/tweaksplus" "$binary"
printf 'Desktop: %s/%s.desktop\n' "$local_apps" "$APP_ID"
printf 'Icons:   %s/{scalable,512x512}/apps/%s.*\n' "$local_icons" "$APP_ID"
printf 'Rebuild with `cargo build` after changes; no reinstall needed.\n'
