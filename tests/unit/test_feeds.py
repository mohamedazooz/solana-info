from intiligence_mcp.config import settings
from intiligence_mcp.research import feeds
from intiligence_mcp.research.search import SearchResult


def test_parse_rss_feed():
    body = """<?xml version="1.0"?>
    <rss version="2.0"><channel><title>Helius</title>
      <item><title>Solana validator update</title>
      <link>https://www.helius.dev/blog/validator</link>
      <description>&lt;p&gt;Agave release notes&lt;/p&gt;</description>
      <pubDate>Tue, 10 Dec 2026 10:00:00 GMT</pubDate></item>
    </channel></rss>"""
    items = feeds._parse_feed(body, "https://www.helius.dev/blog/rss.xml")
    assert len(items) == 1
    assert items[0].title == "Solana validator update"
    assert items[0].url == "https://www.helius.dev/blog/validator"
    assert items[0].snippet == "Agave release notes"
    assert items[0].engine == "feed:www.helius.dev"


def test_parse_atom_feed():
    body = """<?xml version="1.0"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
      <entry><title>Agave v2.3.1</title>
      <link rel="alternate" href="https://github.com/anza-xyz/agave/releases/tag/v2.3.1"/>
      <updated>2026-12-10T10:00:00Z</updated>
      <summary>Solana validator release</summary></entry>
    </feed>"""
    items = feeds._parse_feed(body, "https://github.com/anza-xyz/agave/releases.atom")
    assert len(items) == 1
    assert items[0].url.endswith("/releases/tag/v2.3.1")
    assert items[0].published_at == "2026-12-10T10:00:00Z"


def test_parse_rejects_doctype_and_broken_xml():
    assert feeds._parse_feed("<!DOCTYPE foo [<!ENTITY x 'y'>]><rss/>", "https://x.test/feed") == []
    assert feeds._parse_feed("<rss", "https://x.test/feed") == []


def test_parse_drops_stale_items(monkeypatch):
    monkeypatch.setattr(settings, "feed_max_items_per_feed", 20)
    monkeypatch.setattr(settings, "feed_max_age_days", 180)
    body = """<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <item><title>Solana old news</title>
      <link>https://x.test/old</link>
      <pubDate>Tue, 10 Dec 2019 10:00:00 GMT</pubDate></item>
      <item><title>Solana fresh news</title>
      <link>https://x.test/fresh</link>
      <pubDate>Tue, 10 Dec 2026 10:00:00 GMT</pubDate></item>
    </channel></rss>"""
    items = feeds._parse_feed(body, "https://x.test/feed")
    assert [item.url for item in items] == ["https://x.test/fresh"]


def test_parse_keeps_undated_items(monkeypatch):
    monkeypatch.setattr(settings, "feed_max_items_per_feed", 20)
    body = """<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <item><title>Solana undated</title><link>https://x.test/undated</link></item>
    </channel></rss>"""
    items = feeds._parse_feed(body, "https://x.test/feed")
    assert [item.url for item in items] == ["https://x.test/undated"]


def test_parse_caps_items_per_feed(monkeypatch):
    monkeypatch.setattr(settings, "feed_max_items_per_feed", 1)
    body = """<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <item><title>Solana one</title><link>https://x.test/one</link></item>
      <item><title>Solana two</title><link>https://x.test/two</link></item>
    </channel></rss>"""
    items = feeds._parse_feed(body, "https://x.test/feed")
    assert [item.url for item in items] == ["https://x.test/one"]


def _feed_items(count: int, token: str = "wallet") -> tuple[SearchResult, ...]:
    return tuple(
        SearchResult(
            title=f"Solana {token} {index}",
            url=f"https://feed.test/{token}-{index}",
            snippet="ecosystem note",
            engine="feed:feed.test",
            published_at="2026-12-10",
        )
        for index in range(count)
    )


async def test_discover_ranks_topic_matches_and_drops_junk(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    feeds._cache.clear()

    items = (
        SearchResult(
            title="Solana wallet guide",
            url="https://feed.test/wallet",
            snippet="General wallet tips",
            engine="feed:feed.test",
            published_at="2026-12-10",
        ),
        SearchResult(
            title="Meteora DLMM liquidity update",
            url="https://feed.test/meteora",
            snippet="New DLMM vault SDK release",
            engine="feed:feed.test",
            published_at="2026-12-10",
        ),
        SearchResult(
            title="Microsoft Excel tricks",
            url="https://feed.test/excel",
            snippet="Office software",
            engine="feed:feed.test",
            published_at="2026-12-10",
        ),
    )

    async def fake_fetch(_url):
        return items

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items("Solana Meteora DLMM liquidity", limit=5)

    assert [item.url for item in result] == [
        "https://feed.test/meteora",
        "https://feed.test/wallet",
    ]


async def test_discover_limits_unmatched_fallback(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    feeds._cache.clear()

    async def fake_fetch(_url):
        return _feed_items(6)

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items("Solana NFT gaming", limit=6)

    assert len(result) == 2


async def test_discover_prefers_unused_urls(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    items = (
        SearchResult(
            title="Solana wallet one",
            url="https://a.test/wallet-one",
            snippet="wallet",
            engine="feed:a.test",
            published_at="2026-12-10",
        ),
        SearchResult(
            title="Solana wallet two",
            url="https://b.test/wallet-two",
            snippet="wallet",
            engine="feed:b.test",
            published_at="2026-12-10",
        ),
    )

    async def fake_fetch(_url):
        return items

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items(
        "Solana NFT gaming", limit=5, exclude_urls={"https://a.test/wallet-one"}
    )

    assert [item.url for item in result] == [
        "https://b.test/wallet-two",
        "https://a.test/wallet-one",
    ]


async def test_discover_reuses_urls_when_all_are_used(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    items = _feed_items(2)

    async def fake_fetch(_url):
        return items

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items(
        "Solana NFT gaming", limit=5, exclude_urls={item.url for item in items}
    )

    assert len(result) == 2


async def test_discover_caps_items_per_host(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    def make_item(index, host):
        return SearchResult(
            title=f"Meteora DLMM vault {index}",
            url=f"https://{host}/dlmm-{index}",
            snippet="Meteora DLMM vault release",
            engine=f"feed:{host}",
            published_at="2026-12-10",
        )

    async def fake_fetch(_url):
        return (
            make_item(1, "a.test"),
            make_item(2, "a.test"),
            make_item(3, "a.test"),
            make_item(4, "b.test"),
        )

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items("Solana Meteora DLMM vault", limit=5)

    hosts = [item.url.split("/")[2] for item in result]
    assert hosts.count("a.test") == 2
    assert hosts.count("b.test") == 1


async def test_discover_matches_topic_terms_in_urls(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    generic = SearchResult(
        title="Solana privacy update",
        url="https://blog.test/privacy",
        snippet="privacy",
        engine="feed:blog.test",
        published_at="2026-12-10",
    )
    release = SearchResult(
        title="v0.14.0",
        url="https://github.com/raydium-io/raydium-sdk-V2/releases/tag/v0.14.0",
        snippet="",
        engine="feed:github.com",
        published_at="2026-12-10",
    )

    async def fake_fetch(_url):
        return (generic, release)

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items("Raydium Solana AMM pools", limit=5)

    assert result[0].url == release.url


async def test_discover_focus_terms_exclude_other_protocols(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    kamino = SearchResult(
        title="Kamino lending release v1.24",
        url="https://github.com/Kamino-Finance/klend/releases/tag/v1.24.0",
        snippet="lending borrowing flash loan",
        engine="feed:github.com",
        published_at="2026-12-10",
    )
    marginfi = SearchResult(
        title="MarginFi lending release",
        url="https://github.com/mrgnlabs/marginfi-v2/releases/tag/v2.1.0",
        snippet="lending borrowing",
        engine="feed:github.com",
        published_at="2026-12-10",
    )
    drift = SearchResult(
        title="Drift Protocol v2 release",
        url="https://github.com/drift-labs/protocol-v2/releases/tag/v2.100.0",
        snippet="perpetuals order book",
        engine="feed:github.com",
        published_at="2026-12-10",
    )

    async def fake_fetch(_url):
        return (kamino, marginfi, drift)

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items(
        "Drift Protocol Solana perpetuals lending",
        limit=5,
        focus_terms=("drift protocol", "drift-labs"),
    )

    assert [item.url for item in result] == [drift.url]


async def test_discover_focus_returns_empty_instead_of_unrelated(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    async def fake_fetch(_url):
        return (
            SearchResult(
                title="Kamino lending release",
                url="https://github.com/Kamino-Finance/klend/releases/tag/v1.24.0",
                snippet="lending",
                engine="feed:github.com",
                published_at="2026-12-10",
            ),
        )

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items(
        "Lifinity Solana DEX pools", limit=5, focus_terms=("lifinity",)
    )

    assert result == []


async def test_discover_returns_disabled_when_off(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", False)
    assert await feeds.discover_feed_items("Solana DeFi", limit=5) == []


async def test_feed_failures_are_negatively_cached(monkeypatch):
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    feeds._cache.clear()
    calls: list[str] = []

    async def failing_fetch(url, **_kwargs):
        calls.append(url)
        raise RuntimeError("boom")

    monkeypatch.setattr(feeds, "fetch_response_details", failing_fetch)

    assert await feeds._fetch_feed("https://feed.test/rss") == ()
    assert await feeds._fetch_feed("https://feed.test/rss") == ()
    assert calls == ["https://feed.test/rss"]


async def test_discover_focus_ignores_snippet_only_mentions(monkeypatch):
    monkeypatch.setattr(settings, "feed_discovery_enabled", True)
    monkeypatch.setattr(settings, "discovery_feeds", "https://feed.test/rss")
    monkeypatch.setattr(settings, "feed_cache_seconds", 60)
    monkeypatch.setattr(settings, "feed_max_items_per_host", 2)
    feeds._cache.clear()

    jupiter_release = SearchResult(
        title="v7.1.0",
        url="https://github.com/jup-ag/metis-binary/releases/tag/v7.1.0",
        snippet="Jupiter routing now supports Raydium and Orca pools",
        engine="feed:github.com",
        published_at="2026-12-10",
    )
    raydium_release = SearchResult(
        title="v0.14.2",
        url="https://github.com/raydium-io/raydium-sdk-V2/releases/tag/v0.14.2",
        snippet="sdk release notes",
        engine="feed:github.com",
        published_at="2026-12-10",
    )

    async def fake_fetch(_url):
        return (jupiter_release, raydium_release)

    monkeypatch.setattr(feeds, "_fetch_feed", fake_fetch)
    result = await feeds.discover_feed_items(
        "Raydium Solana AMM pools",
        limit=5,
        focus_terms=("raydium",),
    )

    assert [item.url for item in result] == [raydium_release.url]
