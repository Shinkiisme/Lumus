#!/bin/sh
# Installs or updates Lumus on a Mac with Apple silicon:
#   curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install-macos.sh | sh
set -eu

if [ "$(uname -s)" != Darwin ]; then
    echo "Script này dành cho macOS. Trên Linux dùng ./install.sh." >&2
    exit 1
fi
if [ "$(uname -m)" != arm64 ]; then
    echo "Lumus cho macOS cần máy Mac chip Apple (M1 trở lên)." >&2
    exit 1
fi

url=${LUMUS_DMG:-https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-macOS.dmg}
tmp=$(mktemp -d)
mnt=$tmp/mnt
trap 'hdiutil detach -quiet "$mnt" 2>/dev/null || true; rm -rf "$tmp"' EXIT

echo "Đang tải Lumus…"
curl -fL --progress-bar -o "$tmp/Lumus.dmg" "$url"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$tmp/Lumus.dmg"
app=Lumus.app
if [ ! -d "$mnt/$app" ] && [ -d "$mnt/CourseFlow.app" ]; then app=CourseFlow.app; fi
[ -d "$mnt/$app" ] || { echo "Tệp tải về không có Lumus.app." >&2; exit 1; }

dest=/Applications
[ -w "$dest" ] || dest=$HOME/Applications
mkdir -p "$dest"

# Close a running copy so the update replaces it whole.
running() { pgrep -qf "/(Lumus|CourseFlow)\.app/Contents/MacOS/(Lumus|CourseFlow)" ; }
if running; then
    if pgrep -qf "/CourseFlow\.app/Contents/MacOS/CourseFlow"; then
        osascript -e 'tell application id "io.courseflow.Desktop" to quit' >/dev/null 2>&1 || true
    fi
    pgrep -qf "/Lumus\.app/Contents/MacOS/Lumus" && osascript -e 'tell application id "io.lumus.Desktop" to quit' >/dev/null 2>&1 || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do running || break; sleep 1; done
    if running; then echo "Hãy đóng ứng dụng trước khi cập nhật." >&2; exit 1; fi
fi

rm -rf "$dest/$app"
ditto "$mnt/$app" "$dest/$app"
if [ "$app" = Lumus.app ] && [ -d "$dest/CourseFlow.app" ] &&
   [ "$(defaults read "$dest/CourseFlow.app/Contents/Info" CFBundleIdentifier 2>/dev/null)" = io.courseflow.Desktop ]; then
    mv "$dest/CourseFlow.app" "$tmp/previous.app"
fi
# curl sets no quarantine flag; this clears one left by a DMG opened from a browser download.
xattr -dr com.apple.quarantine "$dest/$app" 2>/dev/null || true

echo "Đã cài Lumus vào $dest/$app."
open "$dest/$app"
