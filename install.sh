#!/bin/sh
# Install CourseFlow for the current user. A release archive ships the program; a clone builds it.
# Run again to update.
set -eu
cd "$(dirname "$0")"

if [ -f courseflow-poc ]; then
    built=$PWD/courseflow-poc
    tools="secret-tool notify-send systemctl"
    libs=
else
    cd apps/desktop
    built=
    tools="cargo cc pkg-config secret-tool notify-send systemctl"
    libs="openssl gio-2.0 webkit2gtk-4.1"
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
    if [ -n "$built" ]; then
        echo "Arch:   sudo pacman -S --needed libsecret libnotify" >&2
        echo "Fedora: sudo dnf install libsecret libnotify" >&2
        echo "Ubuntu: sudo apt install libsecret-tools libnotify-bin" >&2
        exit 1
    fi
    echo "Arch:   sudo pacman -S --needed base-devel rustup openssl glib2 webkit2gtk-4.1 libsecret libnotify && rustup default stable" >&2
    echo "Fedora: sudo dnf install cargo gcc pkgconf-pkg-config openssl-devel glib2-devel webkit2gtk4.1-devel libsecret libnotify" >&2
    echo "Ubuntu: sudo apt install build-essential pkg-config libssl-dev libglib2.0-dev libwebkit2gtk-4.1-dev libsecret-tools libnotify-bin" >&2
    echo "        và cài Rust tại https://rustup.rs" >&2
    exit 1
fi
if ! notify-send --help | grep -q -- --action || ! systemd-run --help | grep -q -- --expand-environment; then
    echo "Cần notify-send 0.8 trở lên và systemd 254 trở lên." >&2
    exit 1
fi

if [ -z "$built" ]; then
    # Built here for this machine, so let the software renderer use everything its CPU has.
    RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=native" cargo build --release --locked
    built=${CARGO_TARGET_DIR:-target}/release/courseflow-poc
elif ! "$built" --help >/dev/null; then
    echo "File chạy không hợp với máy này. Hãy build từ mã nguồn: git clone rồi ./install.sh" >&2
    exit 1
fi

data=${XDG_DATA_HOME:-$HOME/.local/share}
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
bin=$HOME/.local/bin/courseflow-poc

install -Dm755 "$built" "$bin"
# The Portal window is its own program, so CourseFlow still starts without WebKitGTK.
install -Dm755 "$(dirname "$built")/courseflow-portal" "$(dirname "$bin")/courseflow-portal"
install -Dm644 assets/logo.svg "$data/icons/hicolor/scalable/apps/io.courseflow.Desktop.svg"
mkdir -p "$data/applications"
cat >"$data/applications/io.courseflow.Desktop.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=CourseFlow
Comment=Check Courses HCMUS assignment deadlines
Comment[vi]=Kiểm tra hạn nộp bài trên Courses HCMUS
Exec="$bin"
Icon=io.courseflow.Desktop
Terminal=false
Categories=Education;
Keywords=Moodle;HCMUS;Courses;Assignment;Deadline;
EOF

install -Dm644 systemd/courseflow-reminders.service "$units/courseflow-reminders.service"
install -Dm644 systemd/courseflow-reminders.timer "$units/courseflow-reminders.timer"
systemctl --user daemon-reload
systemctl --user enable --now courseflow-reminders.timer
systemctl --user start --no-block courseflow-reminders.service

echo "Đã cài xong. Mở CourseFlow từ menu ứng dụng."

signed_in() {
    secret-tool lookup application io.courseflow.Login site "https://$1" >/dev/null
}
config=${XDG_CONFIG_HOME:-$HOME/.config}/courseflow
if [ ! -f "$config/faculty" ] ||
   { grep -qx cntt "$config/faculty" && [ ! -s "$config/program" ]; } ||
   { ! signed_in courses.fit.hcmus.edu.vn && ! signed_in courses.hcmus.edu.vn &&
     ! signed_in courses.ctda.hcmus.edu.vn; }; then
    nohup "$bin" </dev/null >/dev/null 2>&1 &
fi
