#!/usr/bin/env bash
# Input bundle, new Pages directory, signed release bundle. Use an isolated keyring.
set -euo pipefail
: "${GNUPGHOME:?Set GNUPGHOME to the release keyring}"
app=io.github.Shinkiisme.Lumus
url=https://shinkiisme.github.io/Lumus/flatpak
runtime=https://dl.flathub.org/repo/flathub.flatpakrepo
key="$(dirname "$0")/../apps/desktop/flatpak/lumus.gpg"
id=$(gpg --batch --with-colons --show-keys "$key" | awk -F: '$1=="fpr" && !found {print $10; found=1}')
test -n "$id"
gpg --batch --list-secret-keys "$id" >/dev/null
mkdir "$2"
touch "$2/.nojekyll"
# Vercel reads its project config from site/ on the pushed branch.
# Publish this with every Pages snapshot so Flatpak pushes skip previews.
mkdir "$2/site"
printf '%s\n' '{"git":{"deploymentEnabled":{"gh-pages":false}}}' >"$2/site/vercel.json"
repo=$2/flatpak
ostree init --repo="$repo" --mode=archive
flatpak build-import-bundle --gpg-sign="$id" "$repo" "$1"
test "$(ostree refs --repo="$repo")" = "app/$app/x86_64/master"
flatpak build-update-repo --title=Lumus --default-branch=master --gpg-sign="$id" --gpg-import="$key" "$repo"
ostree fsck --repo="$repo"
flatpak build-bundle --arch=x86_64 --repo-url="$url" --runtime-repo="$runtime" --gpg-keys="$key" "$repo" "$3" "$app" master
public=$(base64 -w0 "$key")
cat >"$2/Lumus.flatpakrepo" <<EOF
[Flatpak Repo]
Title=Lumus
Url=$url
GPGKey=$public
DefaultBranch=master
EOF
cat >"$2/Lumus.flatpakref" <<EOF
[Flatpak Ref]
Name=$app
Branch=master
Title=Lumus
Url=$url
IsRuntime=false
RuntimeRepo=$runtime
SuggestRemoteName=lumus
GPGKey=$public
EOF
cat >"$2/index.html" <<'EOF'
<!doctype html><html lang="vi"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Lumus · Flatpak</title>
<style>body{font:18px/1.6 system-ui;max-width:44rem;margin:10vh auto;padding:1rem;color:#19324a}a{color:#125ea7}code{overflow-wrap:anywhere}</style>
<h1>Lumus cho Linux</h1>
<p><a href="Lumus.flatpakref">Cài Lumus bằng Flatpak</a> · <a href="https://lumus-app.vercel.app/">Trang chủ</a></p>
<p>Cài bằng Terminal</p><code>flatpak install --user https://shinkiisme.github.io/Lumus/Lumus.flatpakref</code>
<p>Để cập nhật, mở trình quản lý phần mềm hoặc chạy <code>flatpak update --user io.github.Shinkiisme.Lumus</code>.</p>
</html>
EOF
