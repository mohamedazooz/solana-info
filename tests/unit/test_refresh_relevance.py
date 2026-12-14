from intiligence_mcp.config import settings
from intiligence_mcp.research.refresh import RefreshService
from intiligence_mcp.storage.challenges import AccessChallengeStore
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.source_registry import SourceRegistry


def _service(tmp_path):
    database = tmp_path / "refresh-relevance.sqlite3"
    sources = SourceRegistry(database)
    evidence = EvidenceStore(database)
    freshness = FreshnessStore(database)
    challenges = AccessChallengeStore(database)
    return RefreshService(sources, evidence, freshness, challenges), sources, freshness


async def test_refresh_due_skips_irrelevant_sources(tmp_path, monkeypatch):
    monkeypatch.setattr(settings, "solana_relevance_filter_enabled", True)
    service, sources, freshness = _service(tmp_path)
    junk = [
        sources.add("https://www.el-ahly.com/", "Banque Misr"),
        sources.add("https://www.microsoft.com/microsoft-365/excel", "Microsoft 365 Excel"),
        sources.add("https://www.whatsapp.com/download", "WhatsApp"),
    ]
    good = sources.add("https://solana.com/news", "Solana network news")
    for source in [*junk, good]:
        freshness.ensure(source.source_id)

    refreshed = []

    async def fake_refresh(source_id, *, force=False):
        refreshed.append(source_id)
        return {"status": "updated", "source_id": source_id}

    monkeypatch.setattr(service, "refresh_source", fake_refresh)
    result = await service.refresh_due(2)

    assert refreshed == [good.source_id]
    assert result["checked"] == 1
    assert result["skipped_irrelevant"] == 3
