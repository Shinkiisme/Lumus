#!/bin/sh
# Build and install CourseFlow for the current user. Run again after `git pull` to update.
set -eu
cd "$(dirname "$0")/apps/desktop"

missing=
for tool in cargo cc pkg-config secret-tool notify-send systemctl; do
    command -v "$tool" >/dev/null || missing="$missing $tool"
done
if command -v pkg-config >/dev/null; then
    for lib in openssl gio-2.0; do
        pkg-config --exists "$lib" || missing="$missing $lib"
    done
fi
if [ -n "$missing" ]; then
    echo "Máy còn thiếu:$missing" >&2
    echo "Arch:   sudo pacman -S --needed base-devel rustup openssl glib2 libsecret libnotify && rustup default stable" >&2
    echo "Fedora: sudo dnf install cargo gcc pkgconf-pkg-config openssl-devel glib2-devel libsecret libnotify" >&2
    echo "Ubuntu: sudo apt install build-essential pkg-config libssl-dev libglib2.0-dev libsecret-tools libnotify-bin" >&2
    echo "        và cài Rust tại https://rustup.rs" >&2
    exit 1
fi
if ! notify-send --help | grep -q -- --action || ! systemd-run --help | grep -q -- --expand-environment; then
    echo "Cần notify-send 0.8 trở lên và systemd 254 trở lên." >&2
    exit 1
fi

# Built here for this machine, so let the software renderer use everything its CPU has.
RUSTFLAGS="${RUSTFLAGS:-} -C target-cpu=native" cargo build --release --locked

data=${XDG_DATA_HOME:-$HOME/.local/share}
units=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
bin=$HOME/.local/bin/courseflow-poc

install -Dm755 "${CARGO_TARGET_DIR:-target}/release/courseflow-poc" "$bin"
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
