#!/bin/sh
# Installs or updates CourseFlow on a Mac with Apple silicon:
#   curl -fsSL https://raw.githubusercontent.com/Shinkiisme/courseflow/main/install-macos.sh | sh
set -eu

if [ "$(uname -s)" != Darwin ]; then
    echo "Script này dành cho macOS. Trên Linux dùng ./install.sh." >&2
    exit 1
fi
if [ "$(uname -m)" != arm64 ]; then
    echo "CourseFlow cho macOS cần máy Mac chip Apple (M1 trở lên)." >&2
    exit 1
fi

url=${COURSEFLOW_DMG:-https://github.com/Shinkiisme/courseflow/releases/latest/download/CourseFlow-macOS.dmg}
tmp=$(mktemp -d)
mnt=$tmp/mnt
trap 'hdiutil detach -quiet "$mnt" 2>/dev/null || true; rm -rf "$tmp"' EXIT

echo "Đang tải CourseFlow…"
curl -fL --progress-bar -o "$tmp/CourseFlow.dmg" "$url"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$tmp/CourseFlow.dmg"
[ -d "$mnt/CourseFlow.app" ] || { echo "Tệp tải về không có CourseFlow.app." >&2; exit 1; }

dest=/Applications
[ -w "$dest" ] || dest=$HOME/Applications
mkdir -p "$dest"

# Close a running copy so the update replaces it whole.
running() { pgrep -qf "/CourseFlow.app/Contents/MacOS/CourseFlow" ; }
if running; then
    osascript -e 'tell application id "io.courseflow.Desktop" to quit' >/dev/null 2>&1 || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do running || break; sleep 1; done
fi

rm -rf "$dest/CourseFlow.app"
ditto "$mnt/CourseFlow.app" "$dest/CourseFlow.app"
# curl sets no quarantine flag; this clears one left by a DMG opened from a browser download.
xattr -dr com.apple.quarantine "$dest/CourseFlow.app" 2>/dev/null || true

echo "Đã cài CourseFlow vào $dest/CourseFlow.app."
open "$dest/CourseFlow.app"
