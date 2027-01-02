#!/bin/sh
# Rewrites cargo-sources.json from Cargo.lock. Run it after every dependency change.
set -eu
cd "$(dirname "$0")"
tools=${FLATPAK_BUILDER_TOOLS:-9d86d336a39b9af38b86f114b6ce5820fe260f91}
env=$(mktemp -d)
trap 'rm -rf "$env"' EXIT
python3 -m venv "$env/venv"
"$env/venv/bin/pip" -q install aiohttp tomlkit PyYAML
curl -fsSL "https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/$tools/cargo/flatpak-cargo-generator.py" -o "$env/gen.py"
"$env/venv/bin/python" "$env/gen.py" ../../../Cargo.lock -o cargo-sources.json
