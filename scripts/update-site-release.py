#!/usr/bin/env python3
"""Updates static download links and version badges for published Lumus releases."""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

VER_RE = re.compile(r"^\d+\.\d+\.\d+$")
DESKTOP_LINK_RE = re.compile(
    r'(<a href="https://github\.com/Shinkiisme/Lumus/releases/tag/v)(\d+\.\d+\.\d+)(">v)(\d+\.\d+\.\d+)(</a>)'
)
ANDROID_APK_RE = re.compile(
    r"(https://github\.com/Shinkiisme/Lumus/releases/download/android-v)(\d+\.\d+\.\d+)(/lumus-android-)(\d+\.\d+\.\d+)(-arm64-v8a\.apk)"
)
ANDROID_TAG_RE = re.compile(
    r"(https://github\.com/Shinkiisme/Lumus/releases/tag/android-v)(\d+\.\d+\.\d+)"
)
ANDROID_BADGE_RE = re.compile(
    r'(Android 8\.0 trở lên · APK arm64 · <a href="https://github\.com/Shinkiisme/Lumus/releases/tag/android-v\d+\.\d+\.\d+">)v(\d+\.\d+\.\d+)(</a>)'
)
DOC_ANDROID_APK_RE = re.compile(
    r"(lumus-android-)(\d+\.\d+\.\d+)(-(?:arm64-v8a|x86_64)\.apk)"
)
DOC_ANDROID_LABEL_RE = re.compile(r"(\[android-v)(\d+\.\d+\.\d+)(\])")


def parse_ver(value: str) -> tuple[int, int, int]:
    major, minor, patch = value.split(".")
    return int(major), int(minor), int(patch)


def write_if_changed(path: Path, old: str, new: str) -> bool:
    if new == old:
        return False
    path.write_text(new, encoding="utf-8")
    return True


def update_desktop(root: Path, version: str) -> None:
    index_path = root / "site" / "index.html"
    text = index_path.read_text(encoding="utf-8")
    matches = list(DESKTOP_LINK_RE.finditer(text))
    if len(matches) < 4:
        raise SystemExit(
            f"Expected at least 4 desktop release links in {index_path}, found {len(matches)}."
        )
    current = max((parse_ver(m.group(2)) for m in matches), default=(0, 0, 0))
    if parse_ver(version) < current:
        cur_str = ".".join(map(str, current))
        print(f"Skipping desktop downgrade: {cur_str} -> {version}")
        return
    updated = DESKTOP_LINK_RE.sub(rf"\g<1>{version}\g<3>{version}\g<5>", text)
    changed = write_if_changed(index_path, text, updated)
    print(f"Desktop {version}: {'updated' if changed else 'already up to date'} ({index_path})")


def update_android(root: Path, version: str) -> None:
    index_path = root / "site" / "index.html"
    text = index_path.read_text(encoding="utf-8")
    apk_matches = list(ANDROID_APK_RE.finditer(text))
    tag_matches = list(ANDROID_TAG_RE.finditer(text))
    badge_matches = list(ANDROID_BADGE_RE.finditer(text))
    if len(apk_matches) < 1:
        raise SystemExit(f"Expected Android APK link in {index_path}, found 0.")
    if len(tag_matches) < 2:
        raise SystemExit(
            f"Expected at least 2 Android tag links in {index_path}, found {len(tag_matches)}."
        )
    if len(badge_matches) < 1:
        raise SystemExit(f"Expected Android version badge in {index_path}, found 0.")

    current = max(
        (parse_ver(m.group(2)) for m in [*apk_matches, *tag_matches, *badge_matches]),
        default=(0, 0, 0),
    )
    if parse_ver(version) < current:
        cur_str = ".".join(map(str, current))
        print(f"Skipping Android downgrade: {cur_str} -> {version}")
        return

    updated = ANDROID_APK_RE.sub(rf"\g<1>{version}\g<3>{version}\g<5>", text)
    updated = ANDROID_TAG_RE.sub(rf"\g<1>{version}", updated)
    updated = ANDROID_BADGE_RE.sub(rf"\g<1>v{version}\g<3>", updated)
    changed = write_if_changed(index_path, text, updated)
    print(f"Android {version}: {'updated' if changed else 'already up to date'} ({index_path})")

    for rel in ("README.md", "PRODUCT.md"):
        doc_path = root / rel
        if not doc_path.is_file():
            continue
        doc = doc_path.read_text(encoding="utf-8")
        doc_updated = ANDROID_APK_RE.sub(rf"\g<1>{version}\g<3>{version}\g<5>", doc)
        doc_updated = ANDROID_TAG_RE.sub(rf"\g<1>{version}", doc_updated)
        doc_updated = DOC_ANDROID_APK_RE.sub(rf"\g<1>{version}\g<3>", doc_updated)
        doc_updated = DOC_ANDROID_LABEL_RE.sub(rf"\g<1>{version}\g<3>", doc_updated)
        if write_if_changed(doc_path, doc, doc_updated):
            print(f"Android {version}: updated ({doc_path})")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=("desktop", "android"))
    parser.add_argument("version", help="Release version in X.Y.Z format")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args()

    if not VER_RE.match(args.version):
        raise SystemExit(f"Invalid version '{args.version}'; expected X.Y.Z.")

    if args.target == "desktop":
        update_desktop(args.root, args.version)
    else:
        update_android(args.root, args.version)
    return 0


if __name__ == "__main__":
    sys.exit(main())
