import hashlib
import unittest
from pack_e5 import checked


class PackTest(unittest.TestCase):
    def test_mismatch(self):
        with self.assertRaises(ValueError):
            checked(b"wrong", "0" * 64)
        self.assertEqual(checked(b"x", hashlib.sha256(b"x").hexdigest()), b"x")
