#!/bin/sh
# Builds target/macos/CourseFlow.app and target/CourseFlow-macOS.dmg from a release build.
# Run on macOS after `cargo build --release`.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
bin=${CARGO_TARGET_DIR:-target}/release
out=target/macos
app=$out/CourseFlow.app
helper="$app/Contents/Helpers/CourseFlow Login.app"

rm -rf "$out" target/CourseFlow-macOS.dmg
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" \
    "$helper/Contents/MacOS" "$helper/Contents/Resources"
sed "s/@VERSION@/$version/g" macos/Info.plist >"$app/Contents/Info.plist"
sed "s/@VERSION@/$version/g" macos/Login.plist >"$helper/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" "$helper/Contents/Info.plist"
cp "$bin/courseflow-poc" "$app/Contents/MacOS/CourseFlow"
cp "$bin/courseflow-portal" "$app/Contents/MacOS/courseflow-portal"
cp "$bin/courseflow-login" "$helper/Contents/MacOS/courseflow-login"
cp assets/logo.icns "$app/Contents/Resources/logo.icns"
cp assets/logo.icns "$helper/Contents/Resources/logo.icns"
cp ../../LICENSE ../../NOTICE "$app/Contents/Resources/"

# Ad-hoc signatures, inside out: Apple silicon does not run unsigned code, and the outer
# signature seals what is inside it.
sign() { codesign --force --sign - --timestamp=none "$@"; }
sign "$helper"
sign "$app/Contents/MacOS/courseflow-portal"
sign "$app"
codesign --verify --deep --strict "$app"

stage=$out/dmg
mkdir -p "$stage"
ditto "$app" "$stage/CourseFlow.app"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname CourseFlow -srcfolder "$stage" -ov -format UDZO \
    target/CourseFlow-macOS.dmg
echo "target/CourseFlow-macOS.dmg"
