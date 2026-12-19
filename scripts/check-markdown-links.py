#!/usr/bin/env python3
"""Check that inline Markdown links point to existing local files."""

from __future__ import annotations

import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parent.parent
LINK = re.compile(r"(?<!!)\[[^\]]*\]\((?:<([^>]+)>|([^\s)]+))(?:\s+[^)]*)?\)")
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")
HTML_ID = re.compile(r"\bid=[\"']([^\"']+)[\"']")
EXTERNAL_SCHEMES = {"http", "https", "mailto", "tel", "data"}
IGNORED_DIRS = {".git", "target", "node_modules", "dist"}


def main() -> int:
    failures: list[str] = []
    markdown_files = sorted(
        path
        for path in ROOT.rglob("*.md")
        if not IGNORED_DIRS.intersection(path.relative_to(ROOT).parts)
    )

    for source in markdown_files:
        content = source.read_text(encoding="utf-8")
        for match in LINK.finditer(content):
            raw_target = match.group(1) or match.group(2)
            parsed = urlsplit(raw_target)
            if parsed.scheme.lower() in EXTERNAL_SCHEMES or parsed.netloc:
                continue
            target = (
                source if not parsed.path else (source.parent / unquote(parsed.path)).resolve()
            )
            if not target.exists():
                line = content.count("\n", 0, match.start()) + 1
                failures.append(
                    f"{source.relative_to(ROOT)}:{line}: missing target {raw_target}"
                )
                continue

            fragment = unquote(parsed.fragment)
            if fragment and target.is_file() and target.suffix.lower() == ".md":
                anchors = markdown_anchors(target)
                if fragment not in anchors:
                    line = content.count("\n", 0, match.start()) + 1
                    failures.append(
                        f"{source.relative_to(ROOT)}:{line}: missing anchor #{fragment} in "
                        f"{target.relative_to(ROOT)}"
                    )

    if failures:
        print("Broken local Markdown links:", file=sys.stderr)
        print("\n".join(failures), file=sys.stderr)
        return 1

    print(f"Markdown links: OK ({len(markdown_files)} files)")
    return 0


def markdown_anchors(path: Path) -> set[str]:
    anchors: set[str] = set()
    counts: dict[str, int] = {}
    in_fence = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            in_fence = not in_fence
            continue
        if in_fence:
            continue

        anchors.update(HTML_ID.findall(line))
        match = HEADING.match(line)
        if not match:
            continue
        title = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", match.group(1))
        title = re.sub(r"[`*~]", "", title).strip().lower()
        slug = "".join(
            char
            for char in title
            if char.isalnum() or char in {"-", "_", " "}
        )
        slug = re.sub(r"\s+", "-", slug).strip("-")
        duplicate = counts.get(slug, 0)
        counts[slug] = duplicate + 1
        anchors.add(slug if duplicate == 0 else f"{slug}-{duplicate}")

    return anchors


if __name__ == "__main__":
    raise SystemExit(main())
