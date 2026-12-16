"""Offline checks for release validation, independent of the Windows build."""
from pathlib import Path
import json
import tempfile
import unittest
from unittest.mock import patch

import verify


class ReleaseChecks(unittest.TestCase):
    def test_local_profile_rejected_in_binary(self):
        for path in [r"C:\Users\tester\project", "D:/users/Test/.cargo", "/home/test/project"]:
            for encoding in ["ascii", "utf-16-le"]:
                with self.subTest(path=path, encoding=encoding):
                    with self.assertRaisesRegex(ValueError, "Local profile"):
                        verify.check_paths(path.encode(encoding), "app.exe")

    def test_remapped_paths_allowed(self):
        verify.check_paths(b"/cargo/registry/src/crate.rs\x00/project/host/src/lib.rs", "host.exe")

    def test_changed_adb_source_rejected_even_with_current_notes(self):
        with tempfile.TemporaryDirectory() as tmp:
            assets = Path(tmp)
            source = json.loads((verify.ROOT / "desktop/adb-source.lock.json").read_bytes())
            (assets / source["archive"]).write_bytes(b"wrong source")
            notes = (verify.ROOT / "packaging/windows/RELEASE.md").read_bytes()
            (assets / "RELEASE.md").write_bytes(notes)
            with patch.object(verify, "assets", assets):
                with self.assertRaisesRegex(ValueError, "Incorrect ADB source archive"):
                    verify.check()


if __name__ == "__main__":
    unittest.main()
