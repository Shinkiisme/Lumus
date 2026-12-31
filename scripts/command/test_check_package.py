import unittest
from pathlib import Path
from zipfile import ZipFile
from tempfile import TemporaryDirectory
from check_package import verify_apk, verify_desktop


class Package(unittest.TestCase):
    def test_missing_runtime(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            with self.assertRaises(ValueError):
                verify_desktop(path, "linux")
            apk = path / "core.apk"
            with ZipFile(apk, "w") as z:
                z.writestr("lib/arm64-v8a/liblumus_core.so", b"core")
            with self.assertRaises(ValueError):
                verify_apk(apk, "arm64-v8a")

    def test_runtime_is_loadable_library_not_placeholder(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            (path / "libonnxruntime.so").touch()
            with self.assertRaises(ValueError):
                verify_desktop(path, "linux")

    def test_windows_runtime_uses_x64_release_libraries(self):
        from runtime import CRT_FILES, stage_crt
        with TemporaryDirectory() as folder:
            path = Path(folder)
            folder = path / "VC/Redist/MSVC/14.44.35208"
            target = path / "app"
            target.mkdir()
            for arch in ("x64", "arm64"):
                dlls = folder / arch / "Microsoft.VC143.CRT"
                dlls.mkdir(parents=True)
                for name in CRT_FILES:
                    (dlls / name).write_text(arch)
            stage_crt(path, target)
            self.assertEqual((target / "msvcp140_1.dll").read_text(), "x64")
