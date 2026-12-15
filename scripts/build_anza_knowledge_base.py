"""Copy every official Agave doc into the local knowledge-base layout.

A Firecrawl download of the live site hit a 10-request-per-minute limit after
10 pages. The remaining pages are the official Markdown from
anza-xyz/docs.anza.xyz, which keeps the code samples intact.
"""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "Anza-Docs" / "source" / "src"
OUTPUT = ROOT / ".firecrawl" / "docs.anza.xyz"
DOCS_COMMIT = "a76070548c25de791bf064c01cdeaee94c861301"
COLLECTED = "2026-12-15"

def all_source_pages() -> list[str]:
    pages = []
    for path in SOURCE.rglob("*"):
        if path.suffix.lower() not in {".md", ".mdx"}:
            continue
        if path.name.startswith("_"):
            continue
        pages.append(path.relative_to(SOURCE).as_posix())
    return sorted(pages)


def site_url(relative: str) -> str:
    stem = relative.removesuffix(".mdx").removesuffix(".md")
    if stem == "index":
        return "https://docs.anza.xyz/"
    if stem.endswith("/index"):
        return "https://docs.anza.xyz/" + stem[: -len("/index")] + "/"
    return "https://docs.anza.xyz/" + stem


def output_path(relative: str) -> Path:
    stem = relative.removesuffix(".mdx").removesuffix(".md")
    if stem == "index":
        return OUTPUT / "home" / "index.md"
    if stem.endswith("/index"):
        return OUTPUT / f"{stem[: -len('/index')]}/index.md"
    return OUTPUT / stem / "index.md"


def title_of(text: str, fallback: str) -> str:
    if text.startswith("---"):
        end = text.find("\n---", 3)
        if end != -1:
            for line in text[3:end].splitlines():
                if line.startswith("title:"):
                    return line.split(":", 1)[1].strip().strip('"')
    for line in text.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    return fallback


def blurb_of(text: str) -> str:
    body = text
    if body.startswith("---"):
        end = body.find("\n---", 3)
        if end != -1:
            body = body[end + 4 :]
    paragraphs = []
    current: list[str] = []
    for line in body.splitlines():
        stripped = line.strip()
        if not stripped:
            if current:
                paragraphs.append(" ".join(current))
                current = []
            continue
        if stripped.startswith("#") or stripped.startswith("import ") or stripped.startswith("<"):
            if current:
                paragraphs.append(" ".join(current))
                current = []
            continue
        current.append(stripped)
    if current:
        paragraphs.append(" ".join(current))
    for paragraph in paragraphs:
        if len(paragraph) < 40:
            continue
        if len(paragraph) > 280:
            return paragraph[:277].rsplit(" ", 1)[0] + "..."
        return paragraph
    return ""


def with_source(text: str, url: str) -> str:
    extra = f'source_url: "{url}"\ncollected: "{COLLECTED}"\ndocs_commit: "{DOCS_COMMIT}"\n'
    if text.startswith("---\n"):
        return "---\n" + extra + text[4:]
    return f"---\n{extra}---\n\n{text}"


def main() -> None:
    records = []
    missing = []
    for relative in all_source_pages():
        source = SOURCE / relative
        if not source.is_file():
            missing.append(relative)
            continue
        original = source.read_text(encoding="utf-8")
        url = site_url(relative)
        destination = output_path(relative)
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(with_source(original, url), encoding="utf-8")
        records.append(
            {
                "url": url,
                "file": destination.relative_to(ROOT).as_posix(),
                "title": title_of(original, relative),
                "blurb": blurb_of(original),
                "section": relative.split("/")[0] if "/" in relative else "introduction",
                "origin": (SOURCE / relative).relative_to(ROOT).as_posix(),
            }
        )
    manifest = {
        "source": "https://docs.anza.xyz/",
        "goal": "reference",
        "depth": "exhaustive",
        "collected": COLLECTED,
        "method": "Firecrawl download saved 10 of 128 live pages, then stopped on a 10 requests/minute limit. Every official Markdown page was then copied from Anza-Docs/source so the folder is complete and code samples stay intact.",
        "docs_repo": "https://github.com/anza-xyz/docs.anza.xyz",
        "docs_commit": DOCS_COMMIT,
        "page_count": len(records),
        "missing": missing,
        "pages": records,
    }
    (OUTPUT / "sources.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print(f"copied={len(records)} missing={len(missing)}")
    for item in missing:
        print("MISSING", item)


if __name__ == "__main__":
    main()
