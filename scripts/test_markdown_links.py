#!/usr/bin/env python3
"""Unit tests for Markdown heading-anchor generation."""

import importlib.util
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).with_name("check-markdown-links.py")
SPEC = importlib.util.spec_from_file_location("markdown_link_checker", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECKER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKER)


class MarkdownAnchorTests(unittest.TestCase):
    def test_unicode_and_underscores_are_preserved(self) -> None:
        anchors = self.anchors("## API de `foo_bar()` y español\n")
        self.assertIn("api-de-foo_bar-y-español", anchors)

    def test_duplicate_headings_receive_numeric_suffixes(self) -> None:
        anchors = self.anchors("## Repetido\n## Repetido\n")
        self.assertIn("repetido", anchors)
        self.assertIn("repetido-1", anchors)

    def test_html_ids_are_collected(self) -> None:
        anchors = self.anchors('<a id="custom-target"></a>\n')
        self.assertIn("custom-target", anchors)

    @staticmethod
    def anchors(contents: str) -> set[str]:
        with tempfile.TemporaryDirectory() as directory:
            markdown = Path(directory) / "sample.md"
            markdown.write_text(contents, encoding="utf-8")
            return CHECKER.markdown_anchors(markdown)


if __name__ == "__main__":
    unittest.main()
