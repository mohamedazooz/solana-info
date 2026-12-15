"""Capture the public Agave documentation at https://docs.anza.xyz/.

Reads the published sitemap, saves each documentation page as Markdown, and
writes a manifest. Page bodies stay attributed to Anza; this script does not
treat fetched HTML as instructions.
"""

from __future__ import annotations

import json
import os
import re
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from html import unescape
from pathlib import Path
from urllib.parse import urldefrag, urljoin, urlparse

from lxml import html
from lxml.html import HtmlElement

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "Anza-Docs"
PAGES = OUTPUT / "pages"
SITEMAP_URL = "https://docs.anza.xyz/sitemap.xml"
ORIGIN = "https://docs.anza.xyz"
RETRIEVED = "2026-12-15"
USER_AGENT = "SolanaInfoResearch/1.0 (local Agave docs archive)"
WORKERS = 6
TIMEOUT_SECONDS = 40

HEADING_TAGS = {"h1", "h2", "h3", "h4", "h5", "h6"}
SKIP_TAGS = {"script", "style", "svg", "button", "noscript"}


def fetch(url: str) -> tuple[int, str]:
    request = urllib.request.Request(
        url, headers={"User-Agent": USER_AGENT, "Accept": "text/html,application/xml"}
    )
    last_error: Exception | None = None
    for attempt in range(3):
        try:
            with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response:
                status = getattr(response, "status", 200)
                body = response.read().decode("utf-8", errors="replace")
                return status, body
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", errors="replace")
            if error.code in {429, 500, 502, 503, 504} and attempt < 2:
                time.sleep(1.5 * (attempt + 1))
                last_error = error
                continue
            return error.code, detail
        except urllib.error.URLError as error:
            last_error = error
            if attempt < 2:
                time.sleep(1.5 * (attempt + 1))
                continue
            raise
    raise RuntimeError(f"fetch failed for {url}: {last_error}")


def sitemap_urls(xml_text: str) -> list[str]:
    urls = re.findall(r"<loc>(.*?)</loc>", xml_text)
    cleaned = [unescape(url.strip()) for url in urls]
    unique = list(dict.fromkeys(cleaned))
    if not unique:
        raise RuntimeError("sitemap contained no URLs")
    return unique


def page_path(url: str) -> Path:
    parsed = urlparse(url)
    if parsed.netloc and parsed.netloc != "docs.anza.xyz":
        raise ValueError(f"unexpected host: {url}")
    path = parsed.path.strip("/")
    if not path:
        return PAGES / "index.md"
    if path.endswith("/"):
        path = path.rstrip("/")
    return (
        PAGES / Path(path) / "index.md"
        if urlparse(url).path.endswith("/")
        else PAGES / f"{path}.md"
    )


def drop_chrome(node: HtmlElement) -> None:
    for child in list(node.xpath(".//*")):
        classes = child.get("class") or ""
        if child.tag in SKIP_TAGS or "hash-link" in classes or "copyButton" in classes:
            child.drop_tree()


def language_of(node: HtmlElement) -> str:
    classes = node.get("class") or ""
    match = re.search(r"language-([A-Za-z0-9_+-]+)", classes)
    if not match:
        return ""
    language = match.group(1)
    return "" if language == "text" else language


def code_text(node: HtmlElement) -> str:
    lines = node.xpath(".//div[contains(@class,'token-line')]")
    if lines:
        rendered = []
        for line in lines:
            rendered.append("".join(line.itertext()).replace("\u200b", ""))
        return "\n".join(rendered).rstrip("\n")
    return "".join(node.itertext()).replace("\u200b", "").strip("\n")


def clean_inline(value: str) -> str:
    value = value.replace("\u200b", "").replace("\xa0", " ")
    return re.sub(r"\s+", " ", value)


def inline(node: HtmlElement, base_url: str) -> str:
    """Render the text and children of a node, without wrapping the node itself."""
    parts: list[str] = [node.text or ""]
    for child in node:
        parts.append(inline_element(child, base_url))
    return clean_inline("".join(parts))


def inline_element(node: HtmlElement, base_url: str) -> str:
    classes = node.get("class") or ""
    tail = node.tail or ""
    if node.tag in SKIP_TAGS or "hash-link" in classes:
        return tail
    if node.tag == "br":
        return "\n" + tail
    if node.tag == "a":
        label = clean_inline(inline(node, base_url)).strip() or node.get("href") or ""
        href = node.get("href") or ""
        if href and not href.startswith("#"):
            href = urljoin(base_url, href)
        rendered = f"[{label}]({href})" if href else label
        return rendered + tail
    if node.tag in {"strong", "b"}:
        return f"**{clean_inline(inline(node, base_url)).strip()}**" + tail
    if node.tag in {"em", "i"}:
        return f"*{clean_inline(inline(node, base_url)).strip()}*" + tail
    if node.tag == "code":
        return f"`{''.join(node.itertext()).replace(chr(96), '')}`" + tail
    if node.tag == "img":
        src = urljoin(base_url, node.get("src") or "")
        return f"![{node.get('alt') or ''}]({src})" + tail
    return inline(node, base_url) + tail


def render_list(node: HtmlElement, base_url: str, depth: int = 0) -> str:
    ordered = node.tag == "ol"
    items: list[str] = []
    index = 1
    for child in node:
        if child.tag != "li":
            continue
        item_lines = render_list_item(child, base_url, depth, f"{index}. " if ordered else "- ")
        items.append(item_lines)
        index += 1
    return "\n".join(items)


def render_list_item(node: HtmlElement, base_url: str, depth: int, marker: str) -> str:
    indent = "  " * depth
    chunks: list[str] = []
    nested: list[str] = []
    text_parts: list[str] = [node.text or ""]
    for child in node:
        if child.tag in {"ul", "ol"}:
            nested.append(render_list(child, base_url, depth + 1))
            if child.tail:
                text_parts.append(child.tail)
        else:
            text_parts.append(inline_element(child, base_url))
    text = clean_inline("".join(text_parts)).strip()
    chunks.append(f"{indent}{marker}{text}".rstrip())
    chunks.extend(nested)
    return "\n".join(part for part in chunks if part.strip())


def render_table(node: HtmlElement, base_url: str) -> str:
    rows: list[list[str]] = []
    for tr in node.xpath(".//tr"):
        cells = []
        for cell in tr:
            if cell.tag not in {"th", "td"}:
                continue
            cells.append(re.sub(r"\s+", " ", inline(cell, base_url)).strip().replace("|", "\\|"))
        if cells:
            rows.append(cells)
    if not rows:
        return ""
    width = max(len(row) for row in rows)
    rows = [row + [""] * (width - len(row)) for row in rows]
    header = rows[0]
    body = rows[1:] or [[""] * width]
    lines = [
        "| " + " | ".join(header) + " |",
        "| " + " | ".join("---" for _ in header) + " |",
    ]
    lines.extend("| " + " | ".join(row) + " |" for row in body)
    return "\n".join(lines)


def render_block(node: HtmlElement, base_url: str) -> str:
    classes = node.get("class") or ""
    if node.tag in SKIP_TAGS or "hash-link" in classes:
        return ""
    if "codeBlockContainer" in classes or node.tag == "pre":
        language = language_of(node)
        fenced = code_text(node)
        return f"```{language}\n{fenced}\n```"
    if (
        "admonition" in classes
        and "admonitionHeading" not in classes
        and "admonitionContent" not in classes
    ):
        heading_nodes = node.xpath(".//*[contains(@class,'admonitionHeading')]")
        content_nodes = node.xpath(".//*[contains(@class,'admonitionContent')]")
        label = ""
        if heading_nodes:
            label = re.sub(r"\s+", " ", "".join(heading_nodes[0].itertext())).strip()
        source = content_nodes[0] if content_nodes else node
        body = render_block(source, base_url).strip() if content_nodes else ""
        if not content_nodes:
            for child in node:
                if isinstance(child, HtmlElement) and "admonitionHeading" not in (
                    child.get("class") or ""
                ):
                    rendered = render_block(child, base_url).strip()
                    if rendered:
                        body = f"{body}\n\n{rendered}".strip()
        quoted = (
            "\n".join(f"> {line}" if line else ">" for line in body.splitlines()) if body else ">"
        )
        if label:
            return f"> **{label}**\n>\n{quoted}"
        return quoted
    if node.tag == "a" and node.get("href"):
        href = node.get("href") or ""
        if href and not href.startswith("#"):
            href = urljoin(base_url, href)
        label = re.sub(r"\s+", " ", inline(node, base_url)).strip() or href
        return f"[{label}]({href})" if href else label
    if node.tag in HEADING_TAGS:
        level = int(node.tag[1])
        text = re.sub(r"\s+", " ", inline(node, base_url)).strip()
        return f"{'#' * level} {text}" if text else ""
    if node.tag in {"p", "header"}:
        if node.tag == "header":
            headings = node.xpath(".//h1|.//h2|.//h3")
            if headings:
                return "\n\n".join(
                    render_block(child, base_url)
                    for child in node
                    if isinstance(child, HtmlElement)
                )
        text = inline(node, base_url).strip()
        return text
    if node.tag in {"ul", "ol"}:
        return render_list(node, base_url)
    if node.tag == "blockquote":
        text = "\n\n".join(
            part
            for part in (
                render_block(child, base_url) for child in node if isinstance(child, HtmlElement)
            )
            if part.strip()
        )
        if not text.strip() and (node.text or "").strip():
            text = inline(node, base_url).strip()
        return "\n".join(f"> {line}" if line else ">" for line in text.splitlines())
    if node.tag == "table":
        return render_table(node, base_url)
    if node.tag == "img":
        src = urljoin(base_url, node.get("src") or "")
        return f"![{node.get('alt') or ''}]({src})"
    if node.tag == "hr":
        return "---"
    if node.tag == "li":
        return render_list_item(node, base_url, 0, "- ")
    parts = []
    if (
        node.text
        and node.text.strip()
        and node.tag not in {"div", "section", "article", "main", "span"}
    ):
        parts.append(node.text.strip())
    for child in node:
        if isinstance(child, HtmlElement):
            rendered = render_block(child, base_url)
            if rendered.strip():
                parts.append(rendered.strip())
        if child.tail and child.tail.strip():
            parts.append(child.tail.strip())
    return "\n\n".join(parts)


def content_root(document: html.HtmlElement) -> HtmlElement | None:
    nodes = document.xpath("//div[contains(@class,'theme-doc-markdown')]")
    if nodes:
        return nodes[0]
    articles = document.xpath("//article")
    if articles:
        return articles[0]
    mains = document.xpath("//main")
    return mains[0] if mains else None


def page_title(document: html.HtmlElement) -> str:
    heading = document.xpath("//div[contains(@class,'theme-doc-markdown')]//h1")
    if heading:
        return re.sub(r"\s+", " ", "".join(heading[0].itertext())).replace("\u200b", "").strip()
    title = document.find(".//title")
    if title is None or not title.text:
        return ""
    return title.text.replace("| Agave", "").strip()


def headings_of(markdown: str) -> list[dict[str, str | int]]:
    found = []
    for line in markdown.splitlines():
        match = re.match(r"^(#{1,6}) +(.+)$", line)
        if match:
            found.append({"level": len(match.group(1)), "text": match.group(2).strip()})
    return found


def internal_links(document: html.HtmlElement, page_url: str) -> list[str]:
    found: list[str] = []
    for href in document.xpath("//a/@href"):
        absolute = urljoin(page_url, href)
        absolute, _fragment = urldefrag(absolute)
        parsed = urlparse(absolute)
        if parsed.scheme not in {"http", "https"} or parsed.netloc != "docs.anza.xyz":
            continue
        if re.search(
            r"\.(png|jpg|jpeg|gif|svg|css|js|xml|ico|woff2?)$", parsed.path, re.IGNORECASE
        ):
            continue
        if parsed.path in {"", "/"}:
            found.append(ORIGIN + "/")
            continue
        found.append(ORIGIN + parsed.path)
    return list(dict.fromkeys(found))


def to_markdown(page_url: str, raw_html: str) -> tuple[str, str, str, list[str]]:
    document = html.fromstring(raw_html)
    title = page_title(document)
    root = content_root(document)
    if root is None:
        body = "_No main documentation content was found on this page._"
    else:
        drop_chrome(root)
        rendered = render_block(root, page_url).strip()
        body = rendered or "_The page main region had no extractable text._"
    soft_404 = (
        "Page Not Found" in title or '<h1 class="hero__title">Page Not Found</h1>' in raw_html
    )
    status_note = "soft-404" if soft_404 else "ok"
    markdown = (
        "---\n"
        f"source: {page_url}\n"
        f"title: {json.dumps(title, ensure_ascii=False)}\n"
        f"retrieved: {RETRIEVED}\n"
        f"content_status: {status_note}\n"
        "copyright: Copyright © 2026 Anza. Local research capture of the public page.\n"
        "---\n\n"
        f"{body}\n"
    )
    return title, status_note, markdown, internal_links(document, page_url)


def save_page(url: str, status: int, raw_html: str) -> dict[str, object]:
    destination = page_path(url)
    title, content_status, markdown, links = to_markdown(url, raw_html)
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(markdown, encoding="utf-8")
    relative = destination.relative_to(OUTPUT).as_posix()
    return {
        "url": url,
        "file": relative,
        "http_status": status,
        "content_status": content_status,
        "title": title,
        "bytes": len(markdown.encode("utf-8")),
        "headings": headings_of(markdown),
        "internal_links": links,
    }


ASSET_RE = re.compile(r"https://docs\.anza\.xyz(/assets/[^)\s]+)")


def mirror_assets() -> tuple[int, list[str]]:
    """Download hosted documentation images and point Markdown at the local copies."""
    urls: set[str] = set()
    files = list(PAGES.rglob("*.md"))
    for path in files:
        urls.update(ASSET_RE.findall(path.read_text(encoding="utf-8")))
    failures: list[str] = []
    saved = 0
    local_for: dict[str, Path] = {}
    for asset_path in sorted(urls):
        destination = OUTPUT / asset_path.lstrip("/")
        destination.parent.mkdir(parents=True, exist_ok=True)
        request = urllib.request.Request(ORIGIN + asset_path, headers={"User-Agent": USER_AGENT})
        try:
            with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response:
                payload = response.read()
                status = getattr(response, "status", 200)
        except urllib.error.HTTPError as error:
            failures.append(f"HTTP {error.code} {asset_path}")
            continue
        except urllib.error.URLError as error:
            failures.append(f"{error} {asset_path}")
            continue
        if status != 200 or payload.startswith((b"<!DOCTYPE", b"<!doctype")):
            failures.append(f"HTTP {status} {asset_path}")
            continue
        destination.write_bytes(payload)
        local_for[asset_path] = destination
        saved += 1
    for path in files:
        text = path.read_text(encoding="utf-8")
        for asset_path, destination in local_for.items():
            relative = Path(os_relpath(destination, path.parent)).as_posix()
            text = text.replace(ORIGIN + asset_path, relative)
        path.write_text(text, encoding="utf-8")
    return saved, failures


def os_relpath(destination: Path, start: Path) -> str:
    return Path(os.path.relpath(destination, start)).as_posix()


def main() -> None:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    sitemap_status, sitemap_body = fetch(SITEMAP_URL)
    if sitemap_status != 200:
        raise SystemExit(f"sitemap HTTP {sitemap_status}")
    (OUTPUT / "sitemap.xml").write_text(sitemap_body, encoding="utf-8")
    urls = sitemap_urls(sitemap_body)
    print(f"sitemap_urls={len(urls)}")

    records: list[dict[str, object]] = []
    failures: list[dict[str, str]] = []

    def one(url: str) -> dict[str, object]:
        status, body = fetch(url)
        if status != 200:
            return {
                "url": url,
                "http_status": status,
                "error": f"HTTP {status}",
                "body": body[:500],
            }
        record = save_page(url, status, body)
        return record

    with ThreadPoolExecutor(max_workers=WORKERS) as pool:
        futures = {pool.submit(one, url): url for url in urls}
        for future in as_completed(futures):
            url = futures[future]
            try:
                record = future.result()
            except Exception as error:  # noqa: BLE001 - record every page failure
                failures.append({"url": url, "error": str(error)})
                print(f"FAIL {url} {error}")
                continue
            if "error" in record:
                failures.append({"url": url, "error": str(record["error"])})
                print(f"HTTP {record['http_status']} {url}")
                continue
            records.append(record)
            print(f"OK {record['content_status']} {url}")

    saved_urls = {str(record["url"]) for record in records}
    discovered = []
    for record in records:
        for link in record.get("internal_links", []):
            normalized = str(link).rstrip("/")
            if normalized in {item.rstrip("/") for item in saved_urls}:
                continue
            if link not in discovered:
                discovered.append(link)

    extra_records = []
    for link in discovered:
        try:
            status, body = fetch(link)
        except Exception as error:  # noqa: BLE001
            failures.append({"url": link, "error": f"discovered: {error}"})
            continue
        if status != 200 or "Page Not Found" in body and "theme-doc-markdown" not in body:
            continue
        title, content_status, markdown, _links = to_markdown(link, body)
        if content_status == "soft-404":
            continue
        destination = page_path(link)
        # Discovered category links may or may not have a trailing slash. Prefer the fetched URL.
        try:
            destination = page_path(link)
        except ValueError:
            continue
        if destination.exists():
            continue
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(markdown, encoding="utf-8")
        extra_records.append(
            {
                "url": link,
                "file": destination.relative_to(OUTPUT).as_posix(),
                "http_status": status,
                "content_status": content_status,
                "title": title,
                "bytes": len(markdown.encode("utf-8")),
                "headings": headings_of(markdown),
                "discovered": True,
            }
        )
        print(f"EXTRA {link}")

    asset_saved, asset_failures = mirror_assets()
    print(f"assets_saved={asset_saved} asset_failures={len(asset_failures)}")
    for record in records + extra_records:
        file_path = OUTPUT / str(record["file"])
        if file_path.exists():
            record["bytes"] = file_path.stat().st_size

    records.sort(key=lambda item: str(item["url"]))
    manifest = {
        "source": ORIGIN,
        "sitemap": SITEMAP_URL,
        "retrieved": RETRIEVED,
        "sitemap_http_status": sitemap_status,
        "sitemap_url_count": len(urls),
        "saved_count": len(records),
        "extra_saved_count": len(extra_records),
        "failure_count": len(failures),
        "asset_saved_count": asset_saved,
        "asset_failures": asset_failures,
        "pages": [
            {key: value for key, value in record.items() if key != "internal_links"}
            for record in records
        ],
        "extra_pages": extra_records,
        "failures": failures,
        "sitemap_urls_missing": sorted(set(urls) - saved_urls),
    }
    (OUTPUT / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(
        f"saved={len(records)} extra={len(extra_records)} "
        f"failures={len(failures)} missing={len(manifest['sitemap_urls_missing'])}"
    )


if __name__ == "__main__":
    main()
