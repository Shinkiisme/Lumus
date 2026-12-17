#!/bin/sh
# Simulate a loaded timer and service whose unit files were already removed.
set -eu
root=$(mktemp -d)
export HOME="$root" XDG_CONFIG_HOME="$root/config" XDG_DATA_HOME="$root/data" PATH="$root:$PATH"
wants="$XDG_CONFIG_HOME/systemd/user/timers.target.wants"
mkdir -p "$wants"
ln -s ../courseflow-reminders.timer "$wants/courseflow-reminders.timer"
touch "$root/courseflow-reminders.timer" "$root/courseflow-reminders.service" "$root/lumus-reminders.timer"
cat >"$root/systemctl" <<'EOF'
#!/bin/sh
case "$2" in
    show-environment) exit 0 ;;
    show) if test -f "$HOME/$6"; then echo activating; else echo inactive; fi ;;
    stop) test -f "$HOME/$3" || exit 5; test -z "$REFUSE" || exit 1; mv "$HOME/$3" "$HOME/$3.stopped" ;;
    *) exit 1 ;;
esac
EOF
chmod +x "$root/systemctl"
if REFUSE=1 "$1" --migrate; then
    echo 'Did not report a timer that failed to stop' >&2
    exit 1
fi
"$1" --migrate
"$1" --migrate
test -f "$root/courseflow-reminders.timer.stopped"
test -f "$root/courseflow-reminders.service.stopped"
test -f "$root/lumus-reminders.timer"
test ! -L "$wants/courseflow-reminders.timer"
