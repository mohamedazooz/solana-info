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
    assert research.calls[0][1] == {
        "max_sources": 3,
        "freshness_mode": "balanced",
        "include_specialist_databases": False,
    }


def test_daily_sweep_validates_source_budget(tmp_path):
    service = SolanaIntelligenceService(FakeResearch(), tmp_path / "solana.sqlite3")

    import asyncio

    import pytest

    with pytest.raises(ValueError):
        asyncio.run(service.run_daily(max_sources_per_topic=4))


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
