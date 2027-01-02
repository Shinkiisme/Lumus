#!/usr/bin/env bash
# Usage: ./release.sh [X.Y.Z]
# Raises the version, checks the build, then tags and pushes so GitHub Actions publishes it.
# Without a version it suggests one from the commits since the last tag.
set -euo pipefail
cd "$(dirname "$0")"

toml=apps/desktop/Cargo.toml
lock=Cargo.lock
iss=apps/desktop/windows/lumus.iss
die() { echo "Lỗi: $*" >&2; exit 1; }

[ -z "$(git status --porcelain --untracked-files=no)" ] || die "còn thay đổi chưa commit."
[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || die "chỉ phát hành từ nhánh main."
git fetch -q origin main --tags
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || die "main chưa khớp origin/main, hãy pull hoặc push trước."

current=$(sed -n 's/^version = "\(.*\)"/\1/p' "$toml" | head -1)
last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
range=${last:+$last..}HEAD
subjects=$(git log "$range" --format=%s)
[ -n "$subjects" ] || die "chưa có commit nào kể từ ${last:-đầu}."

version=${1:-}
if [ -z "$version" ]; then
  IFS=. read -r major minor patch <<<"$current"
  # shortcut: judged from the first word of each subject; confirm the number before it is tagged.
  if ! grep -qvE '^(Fix|Refresh|Tweak|Docs?)\b' <<<"$subjects"; then
    version=$major.$minor.$((patch + 1))
  else
    version=$major.$((minor + 1)).0
  fi
fi
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "số phiên bản phải có dạng X.Y.Z."
[ "$(printf '%s\n%s\n' "$current" "$version" | sort -V | tail -1)" = "$version" ] && [ "$version" != "$current" ] \
  || die "$version không lớn hơn $current."
git rev-parse -q --verify "refs/tags/v$version" >/dev/null && die "tag v$version đã có."

echo "Các commit từ ${last:-đầu}:"
sed 's/^/  - /' <<<"$subjects"
echo "Phiên bản: $current -> $version"
read -rp "Nâng lên $version, kiểm tra, rồi tag v$version và push? [y/N] " answer
[ "$answer" = y ] || die "đã huỷ."

restore() { git checkout -q -- "$toml" "$lock" "$iss"; }
trap 'restore' ERR
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" "$toml"
sed -i "s/^AppVersion=.*/AppVersion=$version/" "$iss"
awk -v v="$version" '
  $0 == "name = \"lumus\"" { hit = 1 }
  hit && /^version = / { $0 = "version = \"" v "\""; hit = 0 }
  { print }' "$lock" >"$lock.new" && mv "$lock.new" "$lock"

(cd apps/shared && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd apps/desktop && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
(cd apps/android/core && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)

git add "$toml" "$lock" "$iss"
git commit -q -m "Release $version"
git tag -a "v$version" -m "Lumus $version"
git push --atomic origin main "v$version"
echo "Đã đẩy v$version. Theo dõi tại https://github.com/Shinkiisme/Lumus/actions"
