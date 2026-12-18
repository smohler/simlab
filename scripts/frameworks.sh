#!/usr/bin/env bash
# macOS only. Makes a built simlab.app carry the shared libraries its binary loads from outside the
# system (OR-tools and what it loads: abseil, protobuf, re2, highs, scip, ...), so it runs on a Mac
# without them. Run by scripts/desktop.sh after Tauri's bundle step; usage: frameworks.sh <app>.
#
# Every non-system library the binary loads, followed transitively through `otool -L`, is copied
# into Contents/Frameworks under the file name it is loaded by. Each copy's install name becomes
# @rpath/<name>, every reference to another copied library @rpath/<name>, and its rpaths are
# replaced by @loader_path (its siblings). The binary's references go the same way and its rpaths
# are replaced by @executable_path/../Frameworks, so nothing is loaded from the build machine's
# prefix. Tauri's ad hoc signature is broken by those edits, so every copy and then the app are
# signed again, ad hoc and WITHOUT the hardened runtime: under it, library validation refuses any
# library not signed by the app's own team, and an ad hoc signature has no team. Developer ID
# signing, which signs every copy with the app and keeps the runtime, is the release workflow's.
# It finishes by checking that no load command or rpath left names a path outside the bundle and
# the system, and that the signature verifies.
set -euo pipefail

APP=${1:?usage: frameworks.sh <path to simlab.app>}
BIN="$APP/Contents/MacOS/simlab-desktop"
FW="$APP/Contents/Frameworks"

# A path the system provides on every Mac: never copied.
is_system() {
    case "$1" in /usr/lib/* | /System/*) return 0 ;; *) return 1 ;; esac
}

# The rpaths a Mach-O file declares, one per line.
rpaths() {
    otool -l "$1" | awk '$1 == "cmd" && $2 == "LC_RPATH" { r = 1; next } r && $1 == "path" { print $2; r = 0 }'
}

# The libraries a Mach-O file loads, one per line (its own install name left out).
deps() {
    local id
    id=$(otool -D "$1" | sed -n 2p)
    otool -L "$1" | tail -n +2 | awk '{ print $1 }' | grep -vxF -- "${id:-/nonexistent}" || true
}

# A loaded name as a file on this machine: @rpath, @loader_path and @executable_path resolved
# against the loading file's own rpaths and directory, and the binary's.
resolve() {
    local name=$1 from=$2 dir r cand
    dir=$(dirname "$from")
    case "$name" in
        @rpath/*)
            for r in $(rpaths "$from") $(rpaths "$BIN"); do
                r=${r/@loader_path/$dir}
                cand="${r/@executable_path/$(dirname "$BIN")}/${name#@rpath/}"
                [ -e "$cand" ] && { echo "$cand"; return; }
            done
            echo "frameworks.sh: cannot resolve $name loaded by $from" >&2
            return 1
            ;;
        @loader_path/*) echo "$dir/${name#@loader_path/}" ;;
        @executable_path/*) echo "$(dirname "$BIN")/${name#@executable_path/}" ;;
        *) echo "$name" ;;
    esac
}

# Copy every non-system library `$1` loads into Frameworks, then what each of those loads.
collect() {
    local from=$1 name path base
    for name in $(deps "$from"); do
        is_system "$name" && continue
        base=$(basename "$name")
        [ -e "$FW/$base" ] && continue
        path=$(resolve "$name" "$from")
        cp -L "$path" "$FW/$base"
        chmod u+w "$FW/$base"
        collect "$path"
    done
}

# Point a Mach-O file's non-system references at @rpath and replace its rpaths with `$2`.
relink() {
    local file=$1 rpath=$2 name r
    for name in $(deps "$file"); do
        is_system "$name" || install_name_tool -change "$name" "@rpath/$(basename "$name")" "$file" 2>/dev/null
    done
    for r in $(rpaths "$file"); do install_name_tool -delete_rpath "$r" "$file" 2>/dev/null; done
    install_name_tool -add_rpath "$rpath" "$file" 2>/dev/null
}

# Sign ad hoc, quietly unless it fails.
sign() {
    local out
    out=$(codesign --force --sign - "${@:2}" "$1" 2>&1) || { echo "$out" >&2; return 1; }
}

# Fail when a load command or rpath of a file still names a path outside the bundle and the system.
check() {
    local file name
    for file in "$BIN" "$FW"/*.dylib; do
        for name in $(deps "$file") $(rpaths "$file"); do
            case "$name" in @rpath/* | @loader_path* | @executable_path*) continue ;; esac
            is_system "$name" && continue
            echo "frameworks.sh: $file still loads $name" >&2
            return 1
        done
    done
}

main() {
    mkdir -p "$FW"
    collect "$BIN"
    local lib
    for lib in "$FW"/*.dylib; do
        [ -e "$lib" ] || continue
        install_name_tool -id "@rpath/$(basename "$lib")" "$lib" 2>/dev/null
        relink "$lib" @loader_path
        sign "$lib"
    done
    relink "$BIN" @executable_path/../Frameworks
    check
    sign "$APP" --preserve-metadata=entitlements
    codesign --verify --deep --strict "$APP"
    echo "Bundled $(find "$FW" -name '*.dylib' | wc -l | tr -d ' ') libraries in $FW"
}

main
