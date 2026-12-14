"""Curated RSS/Atom discovery for Solana news, releases and incident feeds.

Search engines are useful for the long tail, but a private datacenter IP can be
served generic, query-ignoring results.  These operator-selected feeds are a
reliable fallback and keep the daily sweep anchored to official ecosystem
sources.  Every item still passes the Solana relevance gate before acquisition.
"""

from __future__ import annotations

import asyncio
import html
import logging
import re
import time
import xml.etree.ElementTree as ET
from datetime import UTC, datetime, timedelta
from email.utils import parsedate_to_datetime
from urllib.parse import urlsplit

from intiligence_mcp.acquisition.http import fetch_response_details
from intiligence_mcp.config import settings
from intiligence_mcp.research.relevance import is_relevant, matches_terms
from intiligence_mcp.research.search import SearchResult

logger = logging.getLogger("intiligence.feeds")

DEFAULT_FEEDS: tuple[str, ...] = (
    "https://www.helius.dev/blog/rss.xml",
    "https://cointelegraph.com/rss/tag/solana",
    "https://status.solana.com/history.rss",
    "https://www.theblock.co/rss.xml",
    "https://github.com/anza-xyz/agave/releases.atom",
    "https://github.com/solana-labs/solana/releases.atom",
    "https://github.com/MeteoraAg/dlmm-sdk/releases.atom",
    "https://github.com/coral-xyz/anchor/releases.atom",
    "https://github.com/jito-foundation/jito-solana/releases.atom",
    # DEX and lending/flash-loan project release feeds.
    "https://github.com/orca-so/whirlpools/releases.atom",
    "https://github.com/jup-ag/jupiter-swap-api/releases.atom",
    "https://github.com/Ellipsis-Labs/phoenix-v1/releases.atom",
    "https://github.com/openbook-dex/program/releases.atom",
    "https://github.com/drift-labs/protocol-v2/releases.atom",
    "https://github.com/saber-hq/stable-swap/releases.atom",
    "https://github.com/Kamino-Finance/klend/releases.atom",
    "https://github.com/mrgnlabs/marginfi-v2/releases.atom",
    "https://github.com/solendprotocol/solana-program-library/releases.atom",
    "https://github.com/blockworks-foundation/mango-v4/releases.atom",
    # Project blogs.
    "https://medium.com/feed/@orca-so",
    "https://medium.com/feed/marginfi",
    "https://medium.com/feed/blockworks-foundation",
    "https://medium.com/feed/jupiter-exchange",
    "https://medium.com/feed/@driftprotocol",
    "https://medium.com/feed/@ZetaMarkets",
    "https://github.com/raydium-io/raydium-sdk-V2/releases.atom",
)

_ATOM = "{http://www.w3.org/2005/Atom}"
_TAGS_RE = re.compile(r"<[^>]+>")
_SPACES_RE = re.compile(r"\s+")
_TOKEN_RE = re.compile(r"[a-z0-9]+")

_TOPIC_STOPWORDS = {
    "solana",
    "latest",
    "update",
    "updates",
    "news",
    "new",
    "official",
    "announcements",
    "documentation",
    "source",
    "instructions",
    "instruction",
    "functions",
    "function",
    "current",
    "recent",
    "changes",
    "about",
    "with",
    "from",
    "into",
    "their",
    "this",
    "that",
    "using",
    "over",
    "program",
    "programs",
    "code",
    "github",
    "sdk",
    "api",
    "data",
    "tool",
    "tools",
    "tooling",
    "platform",
    "platforms",
    "developer",
    "developers",
    "development",
    "build",
    "building",
    "create",
    "creating",
    "guide",
    "guides",
    "tutorial",
    "tutorials",
    "release",
    "releases",
    "version",
    "versions",
    "testing",
    "deployment",
    "indexing",
}

_cache: dict[str, tuple[float, tuple[SearchResult, ...]]] = {}


def _clean(value: str | None, limit: int) -> str:
    if not value:
        return ""
    text = html.unescape(_TAGS_RE.sub(" ", value))
    return _SPACES_RE.sub(" ", text).strip()[:limit]


def _published_at(value: str) -> datetime | None:
    value = value.strip()
    if not value:
        return None
    try:
        return parsedate_to_datetime(value).astimezone(UTC)
    except (TypeError, ValueError, OverflowError):
        pass
    try:
        return datetime.fromisoformat(value).astimezone(UTC)
    except ValueError:
        return None


def _is_recent(value: str) -> bool:
    parsed = _published_at(value)
    if parsed is None:
        return True
    return parsed >= datetime.now(UTC) - timedelta(days=settings.feed_max_age_days)


def _text(element: ET.Element, *names: str) -> str:
    for name in names:
        found = element.findtext(name)
        if found and found.strip():
            return found
    return ""


def _parse_feed(body: str, feed_url: str) -> list[SearchResult]:
    if "<!doctype" in body[:2048].lower():
        return []
    try:
        root = ET.fromstring(body)
    except ET.ParseError:
        return []
    host = urlsplit(feed_url).hostname or "feed"
    items: list[SearchResult] = []

    def add(title: str, link: str, summary: str, published: str) -> None:
        if len(items) >= settings.feed_max_items_per_feed:
            return
        if not _is_recent(published):
            return
        clean_title = _clean(title, 500)
        clean_url = link.strip()[:2048]
        if not clean_title or not clean_url.startswith(("http://", "https://")):
            return
        items.append(
            SearchResult(
                title=clean_title,
                url=clean_url,
                snippet=_clean(summary, 1200),
                engine=f"feed:{host}",
                published_at=_clean(published, 64) or None,
            )
        )

    if root.tag == "rss" or root.tag.endswith("}rss"):
        channel = root.find("channel")
        entries = channel.findall("item") if channel is not None else root.iter("item")
        for item in entries:
            add(
                _text(item, "title"),
                _text(item, "link", "guid"),
                _text(item, "description", "summary"),
                _text(item, "pubDate", "published", "updated"),
            )
    elif root.tag == f"{_ATOM}feed" or root.tag == "feed":
        for entry in root.findall(f"{_ATOM}entry") or root.findall("entry"):
            link = ""
            for link_element in entry.findall(f"{_ATOM}link") + entry.findall("link"):
                if link_element.get("rel") in {None, "", "alternate"}:
                    link = link_element.get("href") or ""
                    if link:
                        break
            add(
                _text(entry, f"{_ATOM}title", "title"),
                link or _text(entry, f"{_ATOM}id", "id"),
                _text(entry, f"{_ATOM}summary", f"{_ATOM}content", "summary", "content"),
                _text(entry, f"{_ATOM}published", f"{_ATOM}updated", "published", "updated"),
            )
    return items


def _configured_feeds() -> tuple[str, ...]:
    raw = settings.discovery_feeds.strip()
    if not raw:
        return DEFAULT_FEEDS
    feeds = tuple(item.strip() for item in raw.split(",") if item.strip())
    return feeds or DEFAULT_FEEDS


def _topic_tokens(intent: str) -> set[str]:
    tokens = set()
    for token in _TOKEN_RE.findall(intent.lower()):
        if len(token) < 3 or token in _TOPIC_STOPWORDS:
            continue
        tokens.add(token[:-1] if len(token) > 4 and token.endswith("s") else token)
    return tokens


async def _fetch_feed(url: str) -> tuple[SearchResult, ...]:
    cached = _cache.get(url)
    now = time.monotonic()
    if cached is not None and now - cached[0] < settings.feed_cache_seconds:
        return cached[1]
    try:
        response = await fetch_response_details(
            url,
            accept=(
                "application/rss+xml,application/atom+xml,"
                "application/xml,text/xml,text/html;q=0.8,*/*;q=0.5"
            ),
        )
        if response.status != 200:
            logger.warning("feed unavailable: %s HTTP %s", url, response.status)
            _cache[url] = (now, ())
            return ()
        parsed = tuple(_parse_feed(response.text, url))
    except Exception as exc:  # noqa: BLE001 - one bad feed must not abort discovery.
        logger.warning("feed discovery failed: %s %s", url, type(exc).__name__)
        _cache[url] = (now, ())
        return ()
    _cache[url] = (now, parsed)
    return parsed


async def discover_feed_items(
    intent: str,
    limit: int = 10,
    *,
    exclude_urls: set[str] | None = None,
    focus_terms: tuple[str, ...] | None = None,
) -> list[SearchResult]:
    """Return recent, Solana-relevant feed items ranked by topic overlap.

    ``exclude_urls`` holds URLs already used elsewhere in the current sweep.
    Unused items are ranked first so topics receive distinct evidence, and the
    per-host cap keeps one prolific blog from filling every topic.
    ``focus_terms`` restricts a protocol topic to items that name that protocol,
    so release notes for a different project are never treated as evidence.
    """
    if not settings.feed_discovery_enabled or limit < 1:
        return []
    batches = await asyncio.gather(
        *(_fetch_feed(url) for url in _configured_feeds()), return_exceptions=True
    )
    excluded = exclude_urls or set()
    focus = focus_terms or ()
    tokens = _topic_tokens(intent)
    seen: set[str] = set()
    ranked: list[tuple[int, int, SearchResult]] = []
    order = 0
    for batch in batches:
        if isinstance(batch, BaseException):
            continue
        for item in batch:
            if item.url in seen:
                continue
            seen.add(item.url)
            if not is_relevant(item.title, item.snippet, item.url):
                continue
            if focus and not matches_terms(item.title, item.url, terms=focus):
                continue
            haystack = f"{item.title} {item.snippet} {item.url}".lower()
            score = sum(1 for token in tokens if token in haystack)
            ranked.append((score, order, item))
            order += 1

    ranked.sort(key=lambda entry: (entry[2].url in excluded, -entry[0], entry[1]))
    if focus:
        ordered = [item for _score, _order, item in ranked]
    else:
        matched = [item for score, _order, item in ranked if score > 0]
        fallback = [item for score, _order, item in ranked if score == 0]
        needed_fallback = max(0, min(limit, 2) - len(matched))
        ordered = [*matched, *fallback[:needed_fallback]]

    chosen: list[SearchResult] = []
    host_counts: dict[str, int] = {}
    max_per_host = settings.feed_max_items_per_host
    for item in ordered:
        if len(chosen) >= limit:
            break
        host = (urlsplit(item.url).hostname or "").lower()
        if host_counts.get(host, 0) >= max_per_host:
            continue
        host_counts[host] = host_counts.get(host, 0) + 1
        chosen.append(item)
    return chosen
