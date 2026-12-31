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
