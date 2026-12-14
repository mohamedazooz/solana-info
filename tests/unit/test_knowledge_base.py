import asyncio

from intiligence_mcp.research.knowledge_base import KnowledgeBase
from intiligence_mcp.research.solana_intelligence import SolanaIntelligenceService
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.source_registry import SourceRegistry


def _seed_evidence(database, content: str = "Meteora DLMM docs\n\npub fn add_liquidity() {}"):
    sources = SourceRegistry(database)
    evidence = EvidenceStore(database)
    source = sources.add("https://docs.meteora.ag/dlmm", "Meteora DLMM docs")
    record = evidence.save(source.source_id, content)
    return sources, evidence, source, record


class FakeResearch:
    def __init__(self, evidence, source, record):
        self.evidence = evidence
        self.source = source
        self.record = record

    async def research(self, intent, **kwargs):
        return {
            "status": "ok",
            "search": {"status": "ok"},
            "evidence": [
                {
                    "evidence_id": self.record.evidence_id,
                    "source_id": self.source.source_id,
                    "title": "Meteora DLMM docs",
                    "url": self.source.url,
                    "captured_at": self.record.captured_at,
                    "freshness": "fresh",
                    "acquisition_status": "updated",
                }
            ],
        }


def test_knowledge_base_writes_markdown_pages_and_indexes(tmp_path):
    database = tmp_path / "kb.sqlite3"
    _, evidence, source, record = _seed_evidence(database)
    knowledge = KnowledgeBase(tmp_path / "knowledge", evidence)

    result = knowledge.write_run(
        run_id="run-1",
        completed_at="2026-12-10T00:00:00Z",
        findings=[
            {
                "evidence_id": record.evidence_id,
                "source_id": source.source_id,
                "topic_key": "meteora",
                "title": "Meteora DLMM docs",
                "url": source.url,
                "captured_at": record.captured_at,
                "freshness": "fresh",
            }
        ],
        topics=[{"key": "meteora", "label": "Meteora"}],
        topic_links={(record.evidence_id, "meteora")},
    )

    assert result["status"] == "ok"
    assert result["pages_written"] == 1
    assert result["total_pages"] == 1

    pages = list((tmp_path / "knowledge" / "sources").glob("*.md"))
    assert len(pages) == 1
    page = pages[0].read_text(encoding="utf-8")
    assert 'evidence_id: "' + record.evidence_id + '"' in page
    assert "Meteora DLMM docs" in page
    assert "`add_liquidity`" in page
    assert "content_is_untrusted: true" in page

    topic_index = (tmp_path / "knowledge" / "topics" / "meteora.md").read_text(encoding="utf-8")
    assert pages[0].name in topic_index
    assert "Captured source pages: 1" in topic_index

    readme = (tmp_path / "knowledge" / "README.md").read_text(encoding="utf-8")
    assert "Latest run: `run-1`" in readme
    assert "Meteora DLMM docs" in readme


def test_knowledge_base_is_idempotent_for_same_evidence(tmp_path):
    database = tmp_path / "kb-idempotent.sqlite3"
    _, evidence, source, record = _seed_evidence(database)
    knowledge = KnowledgeBase(tmp_path / "knowledge", evidence)

    def write_once():
        return knowledge.write_run(
            run_id="run-1",
            completed_at="2026-12-10T00:00:00Z",
            findings=[
                {
                    "evidence_id": record.evidence_id,
                    "source_id": source.source_id,
                    "topic_key": "meteora",
                    "title": "Meteora DLMM docs",
                    "url": source.url,
                    "captured_at": record.captured_at,
                    "freshness": "fresh",
                }
            ],
            topics=[{"key": "meteora", "label": "Meteora"}],
            topic_links={(record.evidence_id, "meteora")},
        )

    first = write_once()
    second = write_once()

    assert first["pages_written"] == 1
    assert second["pages_written"] == 0
    assert second["pages_existing"] == 1
    assert len(list((tmp_path / "knowledge" / "sources").glob("*.md"))) == 1


def test_daily_sweep_exports_knowledge_when_enabled(tmp_path):
    database = tmp_path / "sweep.sqlite3"
    _, evidence, source, record = _seed_evidence(database)

    knowledge = KnowledgeBase(tmp_path / "knowledge", evidence)
    service = SolanaIntelligenceService(
        FakeResearch(evidence, source, record),
        database,
        knowledge=knowledge,
    )
    report = asyncio.run(
        service.run_daily(
            topics=({"key": "meteora", "label": "Meteora", "query": "meteora dlmm"},),
            max_sources_per_topic=10,
        )
    )

    assert report["knowledge"]["status"] == "ok"
    assert report["knowledge"]["pages_written"] == 1
    assert (tmp_path / "knowledge" / "README.md").exists()
