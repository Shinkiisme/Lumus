"""Stage verified ONNX Runtime CPU libraries at build time."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import sys
import os
import shutil
import subprocess
import tarfile
import urllib.request
import zipfile


# Imported by onnxruntime.dll even if the Rust executable links its CRT statically.
CRT_FILES = ("msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll")


def stage_crt(install: Path, out: Path):
    redist = install / "VC/Redist/MSVC"
    paths = [p for p in redist.glob("*/x64/Microsoft.VC*.CRT")
             if all((p / dll).is_file() for dll in CRT_FILES)]
    if not paths:
        raise ValueError("Missing x64 Visual C++ redistributable files")
    source = max(paths, key=lambda p: tuple(map(int, p.parents[1].name.split("."))))
    for name in CRT_FILES:
        shutil.copyfile(source / name, out / name)


def visual_studio():
    where = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    location = subprocess.check_output(
        [where, "-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
         "-property", "installationPath", "-utf8"], encoding="utf-8").strip()
    if not location:
        raise ValueError("Visual Studio C++ build tools not found")
    return Path(location)


def stage(target, out, archive):
    root = Path(__file__).resolve().parents[2]
    desc = json.loads((root / "apps/desktop/onnx-runtime.lock.json").read_text())[target]
    if archive:
        data = archive.read_bytes()
    else:
        with urllib.request.urlopen(desc["url"], timeout=120) as response:
            data = response.read()
    if hashlib.sha256(data).hexdigest() != desc["sha256"]:
        raise ValueError("Unexpected ONNX Runtime archive")
    src = io.BytesIO(data)
    out.mkdir(exist_ok=True, parents=True)
    if target == "android":
        with zipfile.ZipFile(src) as z:
            for abi in ("arm64-v8a", "x86_64"):
                (out / abi).mkdir(exist_ok=True)
                (out / abi / desc["lib"]).write_bytes(z.read(f'jni/{abi}/{desc["lib"]}'))
        return
    if target == "win32":
        with zipfile.ZipFile(src) as z:
            member, = [p for p in z.namelist() if p.endswith("/lib/" + desc["lib"])]
            lib = z.read(member)
    else:
        with tarfile.open(fileobj=src) as tar:
            member, = [m for m in tar if m.isfile() and m.name.endswith("/lib/" + desc["lib"])]
            lib = tar.extractfile(member).read()
    dest = {"darwin": "libonnxruntime.dylib", "linux": "libonnxruntime.so", "win32": "onnxruntime.dll"}
    (out / dest[target]).write_bytes(lib)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", action="store_true")
    parser.add_argument("--target", default=sys.platform)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--archive", type=Path)
    args = parser.parse_args()
    stage(args.target, args.out, args.archive)
    if args.target == sys.platform == "win32":
        stage_crt(visual_studio(), args.out)
