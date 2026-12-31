#!/bin/sh
# Install Lumus for the current user. A release archive ships the program; a clone builds it.
# Anywhere else, including through a pipe, it fetches the latest release first:
#   curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install.sh | sh
# Run again to update.
set -eu

here=$(dirname "$0")
# Piped, $0 is the shell, not this file.
if [ ! -f "$0" ] || { [ ! -f "$here/lumus" ] && [ ! -f "$here/apps/desktop/Cargo.toml" ]; }; then
    if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
        echo "Bản phát hành chỉ chạy trên Linux x86_64. Trên máy Mac dùng install-macos.sh." >&2
        exit 1
    fi
    command -v curl >/dev/null || { echo "Máy còn thiếu: curl" >&2; exit 1; }
    url=${LUMUS_TARBALL:-https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Linux-x86_64.tar.gz}
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    echo "Đang tải Lumus…"
    curl -fL --progress-bar -o "$tmp/lumus.tar.gz" "$url"
    tar -xzf "$tmp/lumus.tar.gz" -C "$tmp"
    sh "$tmp/Lumus-Linux-x86_64/install.sh"
    exit
fi
cd "$here"

if [ -f lumus ]; then
    built=$PWD/lumus
    tools=
    libs=
else
    cd apps/desktop
    built=
    tools="cargo cc pkg-config python3"
    libs="gio-2.0 webkit2gtk-4.1"
fi

missing=
for tool in $tools; do
    command -v "$tool" >/dev/null || missing="$missing $tool"
done
if command -v pkg-config >/dev/null; then
    for lib in $libs; do
        pkg-config --exists "$lib" || missing="$missing $lib"
    done
fi
if [ -n "$missing" ]; then
    echo "Máy còn thiếu:$missing" >&2
    echo "Arch:   sudo pacman -S --needed base-devel rustup glib2 webkit2gtk-4.1 && rustup default stable" >&2
    echo "Fedora: sudo dnf install cargo gcc pkgconf-pkg-config glib2-devel webkit2gtk4.1-devel" >&2
    echo "Ubuntu/Debian: sudo apt install build-essential pkg-config libglib2.0-dev libwebkit2gtk-4.1-dev" >&2
    echo "        và cài Rust tại https://rustup.rs" >&2
    exit 1
fi

if [ -z "$built" ]; then
    # Built here for this machine, so let the software renderer use everything its CPU has.
    RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=native" cargo build --release --locked
    built=${CARGO_TARGET_DIR:-target}/release/lumus
    python3 ../../scripts/command/runtime.py --host --out "$(dirname "$built")"
else
    libs=$(ldd "$built" 2>/dev/null | awk '$2 == "=>" && $3 == "not" {print $1}' | tr '\n' ' ')
    if [ -n "$libs" ]; then
        echo "Máy còn thiếu thư viện: $libs" >&2
        echo "Lumus cần GLib 2. Cài gói glib2 (Arch, Fedora) hoặc libglib2.0-0 (Ubuntu, Debian) rồi chạy lại." >&2
        exit 1
    fi
    if ! "$built" --help >/dev/null; then
        echo "File chạy không hợp với máy này (cần glibc 2.35 trở lên). Hãy build từ mã nguồn: git clone rồi ./install.sh" >&2
        exit 1
    fi
fi

data=${XDG_DATA_HOME:-$HOME/.local/share}
config_home=${XDG_CONFIG_HOME:-$HOME/.config}
units=$config_home/systemd/user
autostart=$config_home/autostart/io.lumus.Reminders.desktop
# Without systemd, reminders run from a loop started at login, and systemctl calls below do nothing.
if systemctl --user show-environment >/dev/null 2>&1; then
    have_systemd=1
else
    have_systemd=0
    systemctl() { :; }
fi
bin=$HOME/.local/bin/lumus

if [ -n "$tools" ]; then
    notices=assets/onnx/ONNX-NOTICES.txt
else
    notices=ONNX-NOTICES.txt
fi
install -Dm644 "$notices" "$data/licenses/lumus/ONNX-NOTICES.txt"
install -Dm755 "$(dirname "$built")/libonnxruntime.so" "$HOME/.local/lib/lumus/libonnxruntime.so"
install -Dm755 "$built" "$bin"
# The Portal window is its own program, so Lumus still starts without WebKitGTK.
install -Dm755 "$(dirname "$built")/lumus-portal" "$(dirname "$bin")/lumus-portal"
install -Dm644 assets/logo.svg "$data/icons/hicolor/scalable/apps/io.lumus.Desktop.svg"
mkdir -p "$data/applications"
cat >"$data/applications/io.lumus.Desktop.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Lumus
Comment=Check Courses HCMUS assignment deadlines
Comment[vi]=Kiểm tra hạn nộp bài trên Courses HCMUS
Exec="$bin"
Icon=io.lumus.Desktop
Terminal=false
Categories=Education;
Keywords=Moodle;HCMUS;Courses;Assignment;Deadline;
EOF

# Retire only files installed by the old per-user package.
if [ -f "$units/courseflow-reminders.service" ] &&
   grep -Fq '/.local/bin/courseflow-poc" --remind' "$units/courseflow-reminders.service"; then
    if [ -f "$units/courseflow-reminders.timer" ]; then
        systemctl --user disable --now courseflow-reminders.timer
    fi
    systemctl --user stop courseflow-reminders.service
    rm -f "$units/courseflow-reminders.timer" "$units/courseflow-reminders.service" \
        "$data/applications/io.courseflow.Desktop.desktop" "$data/applications/io.courseflow.Login.desktop" \
        "$data/icons/hicolor/scalable/apps/io.courseflow.Desktop.svg" "$HOME/.local/bin/courseflow-portal"
    # Older MCP clients may still launch this path.
    ln -sfn lumus "$HOME/.local/bin/courseflow-poc"
fi
if [ ! -e "$units/courseflow-reminders.service" ] &&
   [ -f "$units/courseflow-reminders.timer" ] &&
   grep -Eq '^Description=Check (CourseFlow|Lumus) deadlines every five minutes$' "$units/courseflow-reminders.timer"; then
    systemctl --user disable --now courseflow-reminders.timer
    rm -f "$units/courseflow-reminders.timer"
fi
# Leftovers of the old app: notification waiters running a deleted binary, dead sockets, dead handlers.
pkill -u "$(id -u)" -f "^$HOME/.local/bin/courseflow-poc --popup " || true
if ! pgrep -u "$(id -u)" -f "courseflow-poc" >/dev/null; then
    rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/courseflow.sock" "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/courseflow-mcp.sock"
fi
rm -f "$data/systemd/timers/stamp-courseflow-reminders.timer"
if [ ! -e "$data/applications/io.courseflow.Login.desktop" ]; then
    for list in "${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list" "$data/applications/mimeapps.list"; do
        target=$list
        if [ -L "$list" ]; then
            target=$(readlink -f "$list" 2>/dev/null || true)
        fi
        if [ -n "$target" ] && [ -f "$target" ] && [ -w "$target" ]; then
            sed -i '/^x-scheme-handler\/\(courseflow\|moodlemobile\)=io\.courseflow\.Login\.desktop;\{0,1\}$/d' "$target"
        fi
    done
fi
"$bin" --migrate
pkill -u "$(id -u)" -f "^$bin --remind-loop" || true
if [ "$have_systemd" = 1 ]; then
    rm -f "$autostart"
    install -Dm644 systemd/lumus-reminders.service "$units/lumus-reminders.service"
    install -Dm644 systemd/lumus-reminders.timer "$units/lumus-reminders.timer"
    systemctl --user daemon-reload
    systemctl --user enable --now lumus-reminders.timer
    systemctl --user start --no-block lumus-reminders.service
else
    mkdir -p "$(dirname "$autostart")"
    cat >"$autostart" <<EOF
[Desktop Entry]
Type=Application
Name=Lumus reminders
Comment=Check Courses HCMUS deadlines every five minutes
Exec="$bin" --remind-loop
Terminal=false
NoDisplay=true
X-GNOME-Autostart-enabled=true
EOF
    nohup "$bin" --remind-loop </dev/null >/dev/null 2>&1 &
fi

echo "Đã cài Lumus. Mở Lumus từ menu ứng dụng."

# Optional parts: the app runs without them and says what is missing when they are needed.
if ldd "$(dirname "$bin")/lumus-portal" 2>/dev/null | grep -q "=> not found"; then
    echo
    echo "Chỉ cửa sổ Portal (lấy thời khoá biểu) cần WebKitGTK 4.1, phần còn lại vẫn dùng bình thường. Cài bằng một lệnh:"
    echo "  Arch:   sudo pacman -S --needed webkit2gtk-4.1"
    echo "  Fedora: sudo dnf install webkit2gtk4.1"
    echo "  Ubuntu/Debian: sudo apt install libwebkit2gtk-4.1-0"
fi
if ! command -v pdftotext >/dev/null || ! command -v pdftoppm >/dev/null || ! command -v tesseract >/dev/null; then
    echo
    echo "Tuỳ chọn: để đọc PDF và bản scan đính kèm tin trường, cài Poppler và Tesseract:"
    echo "  Arch:   sudo pacman -S --needed poppler tesseract"
    echo "  Fedora: sudo dnf install poppler-utils tesseract"
    echo "  Ubuntu/Debian: sudo apt install poppler-utils tesseract-ocr"
fi

config=$config_home/lumus
if [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ] && {
    [ ! -f "$config/faculty" ] ||
        { grep -qx cntt "$config/faculty" && [ ! -s "$config/program" ]; }
}; then
    cd "${HOME:-/}" 2>/dev/null || cd /
    nohup "$bin" </dev/null >/dev/null 2>&1 &
fi
