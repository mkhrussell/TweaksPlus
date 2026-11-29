#!/usr/bin/env bash
# Remove the development install created by install_local_sym_links.sh.
#
# Only the exact symlinks and the generated desktop entry are removed;
# unrelated files in ~/.local are left alone.

set -euo pipefail

APP_ID="com.mkhrussell.TweaksPlus"

die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

usage() {
    printf 'Usage: %s\n' "$0"
}

case "${1:-}" in
    "") ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
esac

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

local_bin="$HOME/.local/bin"
local_apps="$HOME/.local/share/applications"
local_icons="$HOME/.local/share/icons/hicolor"
desktop_path="$local_apps/$APP_ID.desktop"

removed=0
skipped=0

# Removes a symlink only when it points at one of the expected build outputs.
remove_link() {
    local path="$1"
    shift

    if [[ ! -e "$path" && ! -L "$path" ]]; then
        printf 'not present: %s\n' "$path"
        return
    fi
    if [[ ! -L "$path" ]]; then
        printf 'skipped (not a symlink): %s\n' "$path"
        skipped=$((skipped + 1))
        return
    fi

    local target expected match=false
    target="$(readlink "$path")"
    for expected in "$@"; do
        if [[ "$target" == "$expected" ]]; then
            match=true
            break
        fi
    done
    if [[ "$match" != true ]]; then
        printf 'skipped (unexpected target %s): %s\n' "$target" "$path"
        skipped=$((skipped + 1))
        return
    fi

    rm -- "$path"
    printf 'removed: %s\n' "$path"
    removed=$((removed + 1))
}

remove_link "$local_bin/tweaksplus" \
    "$repo_root/target/debug/tweaksplus" \
    "$repo_root/target/release/tweaksplus"

remove_link "$local_icons/scalable/apps/$APP_ID.svg" \
    "$repo_root/data/icons/hicolor/scalable/apps/$APP_ID.svg"

remove_link "$local_icons/512x512/apps/$APP_ID.png" \
    "$repo_root/data/icons/hicolor/512x512/apps/$APP_ID.png"

# The desktop entry is a generated regular file. Remove it only if it still
# matches exactly what install_local_sym_links.sh writes.
if [[ -f "$desktop_path" ]]; then
    if cmp -s <(awk -v exe="$local_bin/tweaksplus" '
        /^Exec=/ { print "Exec=" exe; next }
        /^TryExec=/ { next }
        { print }
        END { print "TryExec=" exe }
    ' "$repo_root/data/$APP_ID.desktop") "$desktop_path"; then
        rm -- "$desktop_path"
        printf 'removed: %s\n' "$desktop_path"
        removed=$((removed + 1))
    else
        printf 'skipped (content changed): %s\n' "$desktop_path"
        skipped=$((skipped + 1))
    fi
else
    printf 'not present: %s\n' "$desktop_path"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$local_apps" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$local_icons" >/dev/null 2>&1 || true
fi

# Only remove directories that are now empty; other user data is untouched.
for dir in \
    "$local_icons/scalable/apps" \
    "$local_icons/512x512/apps" \
    "$local_icons/scalable" \
    "$local_icons/512x512" \
    "$local_icons" \
    "$local_apps" \
    "$local_bin"
do
    [[ -d "$dir" ]] && rmdir "$dir" 2>/dev/null || true
done

printf 'Uninstall complete: %d removed, %d skipped\n' "$removed" "$skipped"
