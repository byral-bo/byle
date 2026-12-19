#!/usr/bin/env python3
import sys
from pathlib import Path
import tempfile
import unittest
import gzip
import tarfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import archive_release


class ReproducibleArchiveTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="byle-archive-test-")
        self.root = Path(self.temporary.name)
        self.source = self.root / "input"
        (self.source / "std").mkdir(parents=True)
        (self.source / "z-last.by").write_text("last", encoding="utf-8")
        (self.source / "std" / "a-first.by").write_text("first", encoding="utf-8")

    def tearDown(self):
        self.temporary.cleanup()

    def test_tar_gz_ignores_input_mtimes_and_uses_stable_order(self):
        first = self.root / "first.tar.gz"
        second = self.root / "second.tar.gz"
        archive_release.write_tar_gz(self.source, first, epoch=123456789)
        (self.source / "z-last.by").touch()
        archive_release.write_tar_gz(self.source, second, epoch=123456789)

        self.assertEqual(first.read_bytes(), second.read_bytes())
        with gzip.open(first, "rb") as compressed:
            with tarfile.open(fileobj=compressed, mode="r:") as archive:
                self.assertEqual(
                    archive.getnames(), ["std", "std/a-first.by", "z-last.by"]
                )
                self.assertTrue(all(member.mtime == 123456789 for member in archive))
                self.assertTrue(all(member.uid == 0 and member.gid == 0 for member in archive))
                self.assertEqual(archive.getmember("z-last.by").mode, 0o644)

    def test_zip_ignores_input_mtimes_and_uses_normalized_timestamp(self):
        first = self.root / "first.zip"
        second = self.root / "second.zip"
        archive_release.write_zip(self.source, first, epoch=123456789)
        (self.source / "z-last.by").touch()
        archive_release.write_zip(self.source, second, epoch=123456789)

        self.assertEqual(first.read_bytes(), second.read_bytes())
        with zipfile.ZipFile(first) as archive:
            self.assertEqual(
                archive.namelist(), ["std/", "std/a-first.by", "z-last.by"]
            )
            self.assertTrue(
                all(info.date_time == (1980, 1, 1, 0, 0, 0) for info in archive.infolist())
            )
            self.assertEqual(archive.getinfo("z-last.by").external_attr >> 16 & 0o777, 0o644)


if __name__ == "__main__":
    unittest.main()
