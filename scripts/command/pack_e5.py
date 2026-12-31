"""Reproduce the inference-only assets of round 13 in a new folder."""
import hashlib
import json
from pathlib import Path
import sys

from unsigned import convert


def checked(data, expected):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("Sai mã băm E5")
    return data


def pack(source: Path, out: Path):
    import numpy as np
    import io

    hashes = {p: h for h, p in (line.split(maxsplit=1) for line in
              (source / "sealed/frozen.sha256").read_text().splitlines())}

    def read(path):
        return checked((source / path).read_bytes(), hashes[path])

    files = {"ranker.json": read("sealed/ranker.json")}
    for name in ("h1", "h2"):
        folder = name + "/pack/"
        for shared in ("tokenizer.json", "labels.json"):
            data = read(folder + shared)
            if files.setdefault(shared, data) != data:
                raise ValueError(shared)
        files[name + ".onnx"] = convert(read(folder + "int8.onnx"))
        index, blob = {}, bytearray()
        with np.load(io.BytesIO(read(folder + "weights.npz")), allow_pickle=False) as arrays:
            for key in sorted(arrays.files):
                a = arrays[key]
                if a.dtype.name not in ("int8", "float32"):
                    raise ValueError(key)
                raw = a.astype(a.dtype.newbyteorder("<"), copy=False).tobytes(order="C")
                index[key] = [a.dtype.name, list(a.shape), len(blob), len(raw)]
                blob.extend(raw)
        files[name + ".bin"] = blob
        files[name + ".json"] = json.dumps(index, indent=2).encode()
    out.mkdir(parents=True)
    for name, data in files.items():
        (out / name).write_bytes(data)
    (out / "SHA256SUMS").write_bytes("".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n"
        for name, data in sorted(files.items())).encode())


if __name__ == "__main__":
    pack(Path(sys.argv[1]), Path(sys.argv[2]))
