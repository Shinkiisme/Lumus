"""Stage verified ONNX Runtime CPU libraries at build time."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
import urllib.request
import zipfile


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
