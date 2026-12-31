#!/bin/sh
# Builds target/macos/Lumus.app and target/Lumus-macOS.dmg from a release build.
# Run on macOS after `cargo build --release`.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
bin=${CARGO_TARGET_DIR:-target}/release
out=target/macos
app=$out/Lumus.app
helper="$app/Contents/Helpers/Lumus Login.app"

rm -rf "$out" target/Lumus-macOS.dmg
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" \
    "$helper/Contents/MacOS" "$helper/Contents/Resources"
sed "s/@VERSION@/$version/g" macos/Info.plist >"$app/Contents/Info.plist"
sed "s/@VERSION@/$version/g" macos/Login.plist >"$helper/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" "$helper/Contents/Info.plist"
cp "$bin/lumus" "$app/Contents/MacOS/Lumus"
cp "$bin/lumus-portal" "$app/Contents/MacOS/lumus-portal"
cp "$bin/lumus-login" "$helper/Contents/MacOS/lumus-login"
cp assets/logo.icns "$app/Contents/Resources/logo.icns"
cp assets/logo.icns "$helper/Contents/Resources/logo.icns"
mkdir -p "$app/Contents/Frameworks"
cp "$bin/libonnxruntime.dylib" "$app/Contents/Frameworks/"
cp ../../LICENSE ../../NOTICE assets/onnx/ONNX-NOTICES.txt "$app/Contents/Resources/"

# Ad-hoc signatures, inside out: Apple silicon does not run unsigned code, and the outer
# signature seals what is inside it.
sign() { codesign --force --sign - --timestamp=none "$@"; }
sign "$app/Contents/Frameworks/libonnxruntime.dylib"
sign "$helper"
sign "$app/Contents/MacOS/lumus-portal"
sign "$app"
codesign --verify --deep --strict "$app"

stage=$out/dmg
mkdir -p "$stage"
ditto "$app" "$stage/Lumus.app"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname Lumus -srcfolder "$stage" -ov -format UDZO \
    target/Lumus-macOS.dmg
echo "target/Lumus-macOS.dmg"
