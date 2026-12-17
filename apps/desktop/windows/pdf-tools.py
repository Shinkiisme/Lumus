"""Stage just the Windows x64 tools and their imported DLLs from MSYS2 UCRT64."""
import concurrent.futures
import hashlib
import json
import os
import shutil
import subprocess
import tarfile
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TARGET = HERE.parent / "target"
CACHE = TARGET / "pdf-build"
REPO = "https://repo.msys2.org/mingw/"
SOURCES = "Lumus-Windows-PDF-Sources.zip"
PACKAGES = json.loads((HERE / "pdf-tools.lock.json").read_text(encoding="utf-8"))


def fetch(item):
    repo, filename, sha = item
    dest = CACHE / filename

    def verify(path):
        with path.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != sha:
                raise ValueError(f"Invalid package: {filename}")

    if dest.exists():
        verify(dest)
        return
    with tempfile.TemporaryDirectory(dir=CACHE) as directory:
        temp = Path(directory) / filename
        subprocess.run(["curl.exe" if os.name == "nt" else "curl",
                        "--fail", "--show-error", "--silent", "--location",
                        "--retry", "3", "--max-time", "180", "--output", temp,
                        REPO + repo + filename], check=True)
        verify(temp)
        temp.replace(dest)


def stage(folder):
    licenses = folder / "licenses"
    licenses.mkdir()
    manifest = [f"MSYS2 UCRT64 binaries. Selected source archives: {SOURCES} in the same release. All source URLs below."]
    for pkg in PACKAGES:
        wanted = set(pkg["files"])
        source = REPO + "sources/" + pkg["base"] + ".src.tar.zst"
        manifest.extend(["", pkg["pkg"], pkg["license"], source, ", ".join(pkg["files"])])
        with tarfile.open(CACHE / pkg["pkg"]) as archive:
            for member in archive:
                if not (member.isfile() or member.islnk()):
                    continue
                path = Path(member.name)
                if path.parent == Path("ucrt64/bin") and path.name in wanted:
                    dest = folder / path.name
                    wanted.remove(path.name)
                elif member.name.startswith("ucrt64/share/licenses/"):
                    dest = licenses / path.relative_to("ucrt64/share/licenses")
                else:
                    continue
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(archive.extractfile(member).read())
        if wanted:
            raise ValueError(f"Missing files in {pkg['pkg']}: {wanted}")
    # These three binary packages omit their own license directory.
    for base, name in [("giflib", "COPYING"), ("poppler", "COPYING"), ("libidn2", "COPYING.LESSERv3")]:
        package = next(p for p in PACKAGES if p["base"].startswith("mingw-w64-" + base + "-"))
        with tarfile.open(CACHE / (package["base"] + ".src.tar.zst")) as sources:
            upstream = next(m for m in sources if m.name.endswith((".tar.gz", ".tar.xz")))
            with tarfile.open(fileobj=sources.extractfile(upstream)) as tar:
                notice = next(m for m in tar if m.name.endswith("/" + name))
                (licenses / (base + ".txt")).write_bytes(tar.extractfile(notice).read())
    (licenses / "packages.txt").write_text("\n".join(manifest), encoding="utf-8")


def main():
    CACHE.mkdir(parents=True, exist_ok=True)
    downloads = [("ucrt64/", p["pkg"], p["sha"]) for p in PACKAGES]
    source_map = {}
    for p in PACKAGES:
        if "srcsha" not in p:
            continue
        base = p["base"]
        if base in source_map and source_map[base][2] != p["srcsha"]:
            raise ValueError(f"Mismatched srcsha for {base}")
        source_map.setdefault(base, ("sources/", base + ".src.tar.zst", p["srcsha"]))
    sources = list(source_map.values())
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        list(pool.map(fetch, downloads + sources))
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        root = Path(tmp)
        stage(root)
        # Only list files from this build. Never pick up stale DLLs from target.
        lines = []
        for file in sorted(root.rglob("*")):
            if file.is_file():
                relative = file.relative_to(root)
                output = TARGET / "pdf-tools" / relative
                output.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(file, output)
                src = "..\\target\\pdf-tools\\" + relative.as_posix().replace("/", "\\")
                dest = "{app}\\pdf-tools"
                if relative.parent != Path("."):
                    dest += "\\" + relative.parent.as_posix().replace("/", "\\")
                lines.append(f'Source: "{src}"; DestDir: "{dest}"; Flags: ignoreversion')
        (TARGET / "pdf-tools.iss").write_text("\n".join(lines) + "\n", encoding="utf-8-sig")
    with zipfile.ZipFile(TARGET / SOURCES, "w") as z:
        for _, name, _ in sources:
            z.write(CACHE / name, name)
        for file in ("pdf-tools.lock.json", "pdf-tools.py"):
            z.write(HERE / file, file)


if __name__ == "__main__":
    main()
