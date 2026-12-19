#!/usr/bin/env python3
"""Exercise release draft/retry behavior without contacting GitHub."""

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
HELPER = ROOT / "scripts" / "prepare-release-draft.sh"
FAKE_GH = r'''#!/usr/bin/env python3
import json
import os
import sys

args = sys.argv[1:]
with open(os.environ["GH_CALLS"], "a", encoding="utf-8") as calls:
    calls.write(json.dumps(args) + "\n")

if args[:2] == ["release", "view"]:
    state = os.environ["GH_RELEASE_STATE"]
    if state == "missing":
        raise SystemExit(1)
    print("true" if state == "draft" else "false")
elif args[:2] == ["release", "create"]:
    if os.environ.get("GH_CREATE_FAIL") == "1":
        raise SystemExit(3)
else:
    raise SystemExit(2)
'''


class ReleaseDraftTests(unittest.TestCase):
    def run_helper(
        self,
        state: str,
        *,
        create_fails: bool = False,
        release_tag: str = "v0.9.3-test",
    ):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        temp_path = Path(temp.name)
        fake_bin = temp_path / "bin"
        fake_bin.mkdir()
        fake_gh = fake_bin / "gh"
        fake_gh.write_text(FAKE_GH, encoding="utf-8")
        fake_gh.chmod(0o755)
        output = temp_path / "github-output"
        calls = temp_path / "gh-calls"
        env = os.environ.copy()
        env.update(
            {
                "PATH": f"{fake_bin}{os.pathsep}{env['PATH']}",
                "RELEASE_TAG": release_tag,
                "GITHUB_REPOSITORY": "byral-bo/byle",
                "GITHUB_OUTPUT": str(output),
                "GH_RELEASE_STATE": state,
                "GH_CALLS": str(calls),
                "GH_CREATE_FAIL": "1" if create_fails else "0",
            }
        )
        result = subprocess.run(
            [str(HELPER)], capture_output=True, text=True, env=env, check=False
        )
        recorded = [json.loads(line) for line in calls.read_text().splitlines()]
        output_text = output.read_text() if output.exists() else ""
        return result, recorded, output_text

    def test_existing_draft_is_reused(self) -> None:
        result, calls, output = self.run_helper("draft")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "preview_only=true\nrelease_state=draft\n")
        self.assertEqual(len(calls), 1)
        self.assertEqual(calls[0][:2], ["release", "view"])

    def test_published_release_is_never_mutated(self) -> None:
        result, calls, output = self.run_helper("published")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "preview_only=true\nrelease_state=published\n")
        self.assertEqual(len(calls), 1)
        self.assertEqual(calls[0][:2], ["release", "view"])

    def test_missing_release_is_created_as_verified_draft(self) -> None:
        result, calls, output = self.run_helper("missing")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "preview_only=true\nrelease_state=draft\n")
        self.assertEqual(calls[1][:2], ["release", "create"])
        self.assertIn("v0.9.3-test", calls[1])
        self.assertIn("--verify-tag", calls[1])
        self.assertIn("--draft", calls[1])

    def test_create_failure_does_not_report_a_draft(self) -> None:
        result, calls, output = self.run_helper("missing", create_fails=True)
        self.assertEqual(result.returncode, 3)
        self.assertEqual(output, "preview_only=true\n")
        self.assertEqual(calls[1][:2], ["release", "create"])

    def test_non_preview_tag_uses_the_multi_platform_release_path(self) -> None:
        result, _, output = self.run_helper("draft", release_tag="v1.0.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(output, "preview_only=false\nrelease_state=draft\n")


if __name__ == "__main__":
    unittest.main()
