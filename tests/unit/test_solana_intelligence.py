from intiligence_mcp.research.solana_intelligence import (
    SOLANA_TOPICS,
    SolanaIntelligenceService,
)


class FakeResearch:
    def __init__(self):
        self.calls = []

    async def research(self, intent, **kwargs):
        self.calls.append((intent, kwargs))
        if "security" in intent:
            raise RuntimeError("provider failed")
        return {
            "status": "ok",
            "search": {"status": "ok"},
            "evidence": [
                {
                    "evidence_id": "ev-1",
                    "source_id": "src-1",
                    "title": "Solana update",
                    "url": "https://example.org/update",
                    "captured_at": "2026-12-09T00:00:00Z",
                    "freshness": "fresh",
                    "acquisition_status": "updated",
                }
            ],
        }


def test_daily_sweep_deduplicates_evidence_and_keeps_topic_errors(tmp_path):
    service = SolanaIntelligenceService(FakeResearch(), tmp_path / "solana.sqlite3")
    topics = (
        {"key": "protocol", "label": "Protocol", "query": "protocol updates"},
        {"key": "security", "label": "Security", "query": "security updates"},
    )

    import asyncio

    first = asyncio.run(service.run_daily(topics=topics))
    second = asyncio.run(service.run_daily(topics=topics))

    assert first["topics_scanned"] == 2
    assert first["status"] == "partial"
    assert first["evidence_count"] == 1
    assert first["new_evidence_count"] == 1
    assert first["topics"][1]["status"] == "error"
    assert second["new_evidence_count"] == 0
    assert second["repeat_evidence_count"] == 1


def test_daily_sweep_uses_single_evidence_pipeline(tmp_path):
    research = FakeResearch()
    service = SolanaIntelligenceService(research, tmp_path / "solana.sqlite3")

    import asyncio

    result = asyncio.run(service.run_daily(topics=SOLANA_TOPICS[:1], max_sources_per_topic=3))

    assert result["status"] == "completed"
    assert len(research.calls) == 1
    kwargs = research.calls[0][1]
    assert kwargs["max_sources"] == 3
    assert kwargs["freshness_mode"] == "balanced"
    assert kwargs["include_specialist_databases"] is False
    assert kwargs["focus_terms"] is None
    assert isinstance(kwargs["exclude_urls"], set)


def test_daily_sweep_validates_source_budget(tmp_path):
    service = SolanaIntelligenceService(FakeResearch(), tmp_path / "solana.sqlite3")

    import asyncio

    import pytest

    with pytest.raises(ValueError):
        asyncio.run(service.run_daily(max_sources_per_topic=11))


def test_same_evidence_is_linked_to_every_matching_topic(tmp_path):
    import asyncio
    import sqlite3

    topics = (
        {"key": "protocol", "label": "Protocol", "query": "protocol updates"},
        {"key": "defi", "label": "DeFi", "query": "defi markets"},
    )
    database = tmp_path / "multi-topic.sqlite3"
    service = SolanaIntelligenceService(FakeResearch(), database)
    report = asyncio.run(service.run_daily(topics=topics))

    with sqlite3.connect(database) as db:
        links = db.execute(
            "SELECT topic_key FROM solana_run_findings WHERE run_id=? ORDER BY topic_key",
            (report["run_id"],),
        ).fetchall()

    assert [row[0] for row in links] == ["defi", "protocol"]


class RotatingResearch:
    def __init__(self):
        self.exclude_snapshots = []

    async def research(self, intent, **kwargs):
        used = kwargs["exclude_urls"]
        self.exclude_snapshots.append(set(used))
        index = len(used)
        return {
            "status": "ok",
            "search": {"status": "ok"},
            "evidence": [
                {
                    "evidence_id": f"ev-{index}",
                    "source_id": f"src-{index}",
                    "title": f"Solana item {index}",
                    "url": f"https://example.org/item-{index}",
                    "captured_at": "2026-12-09T00:00:00Z",
                    "freshness": "fresh",
                    "acquisition_status": "updated",
                }
            ],
        }


def test_daily_sweep_prefers_unused_urls_across_topics(tmp_path):
    import asyncio

    topics = (
        {"key": "protocol", "label": "Protocol", "query": "protocol updates"},
        {"key": "defi", "label": "DeFi", "query": "defi markets"},
    )
    research = RotatingResearch()
    service = SolanaIntelligenceService(research, tmp_path / "distinct.sqlite3")
    report = asyncio.run(service.run_daily(topics=topics))

    assert research.exclude_snapshots[0] == set()
    assert research.exclude_snapshots[1] == {"https://example.org/item-0"}
    assert report["evidence_count"] == 2
    assert [item["url"] for item in report["topics"][1]["findings"]] == [
        "https://example.org/item-1"
    ]


def test_daily_sweep_passes_protocol_focus_terms(tmp_path):
    import asyncio

    research = FakeResearch()
    service = SolanaIntelligenceService(research, tmp_path / "focus.sqlite3")
    raydium = next(topic for topic in SOLANA_TOPICS if topic["key"] == "raydium")

    asyncio.run(service.run_daily(topics=(raydium,)))

    assert research.calls[0][1]["focus_terms"] == ("raydium",)
    assert research.calls[0][1]["seed_urls"] == (
        "https://docs.raydium.io/",
        "https://github.com/raydium-io/raydium-sdk-V2",
    )
