"""Verify weights contained in the actual binaries, including split APKs."""
import argparse
from pathlib import Path
from zipfile import ZipFile
from runtime import CRT_FILES

COMMAND = Path(__file__).resolve().parents[2] / "apps/desktop/src/command"


def verify_core(data):
    manifest = COMMAND / "e5/data/SHA256SUMS"
    for line in manifest.read_text().splitlines():
        _, name = line.split(maxsplit=1)
        if (manifest.parent / name).read_bytes() not in data:
            raise ValueError("Missing " + name)
    for name in ("intent.bin", "tagger.bin", "split.bin"):
        if (COMMAND / "models" / name).read_bytes() in data:
            raise ValueError("Old model still embedded: " + name)


def verify_apk(apk: Path, abi: str):
    with ZipFile(apk) as z:
        for name in ("liblumus_core.so", "libonnxruntime.so"):
            if z.namelist().count(f"lib/{abi}/{name}") != 1:
                raise ValueError(f"{abi}: {name}")
        with z.open(f"lib/{abi}/libonnxruntime.so") as lib:
            if lib.read(4) != b"\x7fELF":
                raise ValueError("Invalid runtime")
        verify_core(z.read(f"lib/{abi}/liblumus_core.so"))


def verify_desktop(root: Path, target: str):
    exe, lib = {
        "linux": ("lumus", "libonnxruntime.so"),
        "flatpak": ("bin/lumus", "lib/libonnxruntime.so"),
        "darwin": ("Contents/MacOS/Lumus", "Contents/Frameworks/libonnxruntime.dylib"),
        "win32": ("lumus.exe", "onnxruntime.dll"),
    }[target]
    if target == "win32" and not all((root / name).is_file() for name in CRT_FILES):
        raise ValueError("Missing Visual C++ runtime")
    if not (root / lib).is_file():
        raise ValueError("Missing " + lib)
    with (root / lib).open("rb") as f:
        signature = {"win32": b"MZ", "darwin": b"\xcf\xfa\xed\xfe"}.get(target, b"\x7fELF")
        if f.read(len(signature)) != signature:
            raise ValueError("Invalid " + lib)
    verify_core((root / exe).read_bytes())


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("target")
    p.add_argument("path", type=Path)
    args = p.parse_args()
    if args.target in ("arm64-v8a", "x86_64"):
        verify_apk(args.path, args.target)
    else:
        verify_desktop(args.path, args.target)
    print("E5 verified:", args.target)
