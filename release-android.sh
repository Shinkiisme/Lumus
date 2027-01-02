#!/usr/bin/env bash
# Usage: ./release-android.sh [X.Y.Z]
# Raises versionName/versionCode if needed, checks the build, then tags android-vX.Y.Z and pushes so GitHub Actions signs and publishes it.
# Without a version it releases the current version if no android-v* tag exists yet, or suggests the next one from commits since the last tag.
set -euo pipefail
cd "$(dirname "$0")"

gradle=apps/android/app/build.gradle.kts
die() { echo "Lỗi: $*" >&2; exit 1; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || die "còn thay đổi chưa commit."
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || die "chỉ phát hành từ nhánh main."
git fetch -q origin main --tags
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "main chưa khớp origin/main, hãy pull hoặc push trước."

current=$(sed -n 's/^[[:space:]]*versionName = "\(.*\)"/\1/p' "$gradle" | head -1)
current_code=$(sed -n 's/^[[:space:]]*versionCode = \([0-9][0-9]*\)/\1/p' "$gradle" | head -1)
[ -n "$current" ] && [ -n "$current_code" ] || die "không đọc được versionName/versionCode từ $gradle."

last=$(git describe --tags --abbrev=0 --match 'android-v*' 2>/dev/null || true)
range=${last:+$last..}HEAD
subjects=$(git log "$range" --format=%s)
[ -n "$subjects" ] || die "chưa có commit nào kể từ ${last:-đầu}."

version=${1:-}
if [ -z "$version" ]; then
  if [ -z "$last" ] && ! git rev-parse -q --verify "refs/tags/android-v$current" >/dev/null; then
    version=$current
  else
    IFS=. read -r major minor patch <<<"$current"
    # shortcut: judged from the first word of each subject; confirm the number before it is tagged.
    if ! grep -qvE '^(Fix|Refresh|Tweak|Docs?)\b' <<<"$subjects"; then
      version=$major.$minor.$((patch + 1))
    else
      version=$major.$((minor + 1)).0
    fi
  fi
fi

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "số phiên bản phải có dạng X.Y.Z."
git rev-parse -q --verify "refs/tags/android-v$version" >/dev/null && die "tag android-v$version đã có."

bump=0
next_code=$current_code
if [ "$version" != "$current" ]; then
  [ "$(printf '%s\n%s\n' "$current" "$version" | sort -V | tail -1)" = "$version" ] \
    || die "$version không lớn hơn $current."
  next_code=$((current_code + 1))
  bump=1
elif [ -n "$last" ]; then
  die "$version phải lớn hơn $current (đã có tag $last)."
fi

echo "Các commit từ ${last:-đầu}:"
sed 's/^/  - /' <<<"$subjects"
if [ "$bump" -eq 1 ]; then
  echo "Phiên bản Android: $current ($current_code) -> $version ($next_code)"
  read -rp "Nâng lên $version (versionCode $next_code), kiểm tra, rồi tag android-v$version và push? [y/N] " answer
else
  echo "Phiên bản Android: $version (versionCode $current_code)"
  read -rp "Kiểm tra rồi tag android-v$version và push? [y/N] " answer
fi
[ "$answer" = y ] || die "đã huỷ."

restore() {
  if [ "$bump" -eq 1 ]; then
    git checkout -q -- "$gradle"
  fi
}
trap 'restore' ERR

if [ "$bump" -eq 1 ]; then
  sed -i -E "s/^([[:space:]]*versionCode = )[0-9]+/\1$next_code/; s/^([[:space:]]*versionName = \")[^\"]+(\")/\1$version\2/" "$gradle"
fi

(cd apps/shared && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd apps/android/core && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
if [ -z "${JAVA_HOME:-}" ] && [ -d /opt/android-studio/jbr ]; then
  export JAVA_HOME=/opt/android-studio/jbr
fi
(cd apps/android && ./gradlew :app:testDebugUnitTest)

if [ "$bump" -eq 1 ]; then
  git add "$gradle"
  git commit -q -m "Release Android $version"
fi
git tag -a "android-v$version" -m "Lumus Android $version"
git push --atomic origin main "android-v$version"
echo "Đã đẩy android-v$version. Theo dõi tại https://github.com/Shinkiisme/Lumus/actions"
