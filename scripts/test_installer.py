#!/usr/bin/env python3
"""Exercise the POSIX installer with mocked downloads and isolated paths."""

from __future__ import annotations

import hashlib
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest


ROOT = Path(__file__).resolve().parent.parent
INSTALLER = ROOT / "scripts" / "install.sh"


class InstallerTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="byle-installer-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.fake_bin = self.root / "fake-bin"
        self.fake_bin.mkdir()
        self.home = self.root / "home"
        self.home.mkdir()
        self.tmp = self.root / "tmp"
        self.tmp.mkdir()
        self.prefix = self.root / "install"
        self.downloads = self.root / "downloads"
        self.downloads.mkdir()
        self.rm_log = self.root / "rm-calls.log"
        self.mac_command_log = self.root / "mac-commands.log"
        self.url_log = self.root / "download-urls.log"

        package = self.root / "package"
        (package / "std").mkdir(parents=True)
        (package / "lib").mkdir()
        (package / "by").write_text(
            "#!/bin/sh\nprintf 'by v0.9.3\\n'\n", encoding="utf-8"
        )
        (package / "by").chmod(0o755)
        (package / "std" / "json.by").write_text(
            "# bundled standard library\n", encoding="utf-8"
        )
        (package / "lib" / "libunwind.1.dylib").write_text(
            "mock dylib for installer relocation test\n", encoding="ascii"
        )
        self.bundle = self.downloads / "by-linux-arm64.tar.gz"
        with tarfile.open(self.bundle, "w:gz") as archive:
            archive.add(package / "by", arcname="by")
            archive.add(package / "lib", arcname="lib")
            archive.add(package / "std", arcname="std")
        digest = hashlib.sha256(self.bundle.read_bytes()).hexdigest()
        self.checksum = self.downloads / "by-linux-arm64.tar.gz.sha256"
        self.checksum.write_text(
            f"{digest}  by-linux-arm64.tar.gz\n", encoding="ascii"
        )

        self._write_command(
            "curl",
            """#!/usr/bin/env python3
import hashlib, os, shutil, sys
url = sys.argv[sys.argv.index('-o') - 1]
destination = sys.argv[sys.argv.index('-o') + 1]
with open(os.environ['BY_TEST_URL_LOG'], 'a', encoding='utf-8') as log:
    log.write(url + '\\n')
bundle = os.environ['BY_TEST_BUNDLE']
if url.endswith('.sha256'):
    filename = url.rsplit('/', 1)[-1][:-7]
    digest = hashlib.sha256(open(bundle, 'rb').read()).hexdigest()
    if os.environ.get('BY_TEST_BAD_CHECKSUM') == '1':
        digest = '0' * 64
    with open(destination, 'w', encoding='ascii') as output:
        output.write(f'{digest}  {filename}\\n')
else:
    shutil.copyfile(bundle, destination)
""",
        )
        self._write_command(
            "uname",
            """#!/bin/sh
case "$1" in
  -s) printf '%s\\n' "$BY_TEST_UNAME_S" ;;
  -m) printf '%s\\n' "$BY_TEST_UNAME_M" ;;
  *) exit 2 ;;
esac
""",
        )
        self._write_command(
            "sudo",
            "#!/bin/sh\nexit 1\n",
        )
        self._write_command(
            "rm",
            """#!/bin/sh
printf '%s\\n' "$*" >> "$BY_TEST_RM_LOG"
exec /bin/rm "$@"
""",
        )
        for command in ("codesign", "xattr", "install_name_tool"):
            self._write_command(
                command,
                """#!/bin/sh
printf '%s %s\\n' "${0##*/}" "$*" >> "$BY_TEST_MAC_COMMAND_LOG"
""",
            )

    def _write_command(self, name: str, content: str) -> None:
        command = self.fake_bin / name
        command.write_text(content, encoding="utf-8")
        command.chmod(0o755)

    def _run_installer(
        self,
        *,
        os_name: str = "Linux",
        arch: str = "aarch64",
        bad_checksum: bool = False,
    ) -> subprocess.CompletedProcess[str]:
        environment = os.environ.copy()
        environment.update(
            {
                "PATH": f"{self.fake_bin}:{environment['PATH']}",
                "HOME": str(self.home),
                "TMPDIR": str(self.tmp),
                "SHELL": "/bin/zsh",
                "BY_PREFIX": str(self.prefix),
                "BY_VERSION": "v0.9.3",
                "BY_TEST_BUNDLE": str(self.bundle),
                "BY_TEST_CHECKSUM": str(self.checksum),
                "BY_TEST_RM_LOG": str(self.rm_log),
                "BY_TEST_MAC_COMMAND_LOG": str(self.mac_command_log),
                "BY_TEST_URL_LOG": str(self.url_log),
                "BY_TEST_UNAME_S": os_name,
                "BY_TEST_UNAME_M": arch,
            }
        )
        if bad_checksum:
            environment["BY_TEST_BAD_CHECKSUM"] = "1"
        return subprocess.run(
            ["bash", str(INSTALLER)],
            cwd=self.root,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_valid_bundle_installs_binary_and_standard_library_in_prefix(self) -> None:
        result = self._run_installer()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue((self.prefix / "bin" / "by").is_file())
        self.assertTrue((self.prefix / "std" / "json.by").is_file())
        self.assertIn("Byle v0.9.3 installed successfully", result.stdout)
        self.assertNotIn("/usr/local/lib/by/libbyc_runtime.a", self.rm_log.read_text())

    def test_macos_arm64_installs_and_applies_ad_hoc_signatures(self) -> None:
        result = self._run_installer(os_name="Darwin", arch="arm64")

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue((self.prefix / "bin" / "by").is_file())
        self.assertTrue((self.prefix / "lib" / "libunwind.1.dylib").is_file())
        self.assertIn("by-macos-arm64.tar.gz", self.url_log.read_text())
        mac_commands = self.mac_command_log.read_text()
        self.assertIn("xattr -d com.apple.quarantine by", mac_commands)
        self.assertIn(
            "install_name_tool -change @executable_path/lib/libunwind.1.dylib "
            "@executable_path/../lib/libunwind.1.dylib",
            mac_commands,
        )
        self.assertIn("codesign -f -s - lib/libunwind.1.dylib", mac_commands)
        self.assertIn("codesign -f -s - by", mac_commands)
        self.assertIn("codesign -f -s - " + str(self.prefix / "bin" / "by"), mac_commands)
        self.assertIn("not Apple-notarized", result.stdout)

    def test_invalid_checksum_rejects_before_writing_install_prefix(self) -> None:
        result = self._run_installer(bad_checksum=True)

        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Checksum failed", result.stdout)
        self.assertFalse(self.prefix.exists())


if __name__ == "__main__":
    unittest.main()
