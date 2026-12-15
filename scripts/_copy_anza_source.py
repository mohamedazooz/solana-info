"""Copy the official docs.anza.xyz source into the local archive.

Keeps every Markdown file, documentation asset, and site source file.
Leaves out the git checkout and the vendored KaTeX bundle.
"""

from __future__ import annotations

import os
import shutil
from pathlib import Path

SOURCE = Path(os.environ["TEMP"]) / "docs.anza.xyz"
DEST = Path(__file__).resolve().parents[1] / "Anza-Docs" / "source"
SKIP_DIRS = {".git", "katex", "node_modules", ".docusaurus", "build"}
SKIP_FILES = {".DS_Store"}


def should_skip(relative: Path) -> bool:
    return any(part in SKIP_DIRS for part in relative.parts)


def main() -> None:
    if not (SOURCE / "src").is_dir():
        raise SystemExit(f"missing clone at {SOURCE}")
    if DEST.exists():
        shutil.rmtree(DEST)
    copied = 0
    markdown = 0
    code = 0
    for path in SOURCE.rglob("*"):
        if not path.is_file():
            continue
        relative = path.relative_to(SOURCE)
        if should_skip(relative) or path.name in SKIP_FILES:
            continue
        target = DEST / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
        copied += 1
        suffix = path.suffix.lower()
        if suffix in {".md", ".mdx"}:
            markdown += 1
        if suffix in {
            ".js",
            ".jsx",
            ".mjs",
            ".ts",
            ".tsx",
            ".sh",
            ".json",
            ".css",
            ".yml",
            ".yaml",
        }:
            code += 1
    print(f"copied={copied} markdown={markdown} code={code} dest={DEST}")


if __name__ == "__main__":
    main()
