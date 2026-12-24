import hashlib

import pytest

from intiligence_mcp.research import facade
from intiligence_mcp.research.facade import ResearchFacade
from intiligence_mcp.research.refresh import RefreshService
from intiligence_mcp.research.search import SearchResult
from intiligence_mcp.storage.challenges import AccessChallengeStore
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.intelligence import IntelligenceStore
from intiligence_mcp.storage.source_registry import SourceRegistry


@pytest.mark.asyncio
async def test_new_discovery_is_queued_before_fetch_until_approved(tmp_path, monkeypatch):
    database = tmp_path / "review-gate.sqlite3"
    sources = SourceRegistry(database)
    evidence = EvidenceStore(database)
    freshness = FreshnessStore(database)
    review_store = IntelligenceStore(database)
    refresh = RefreshService(sources, evidence, freshness, AccessChallengeStore(database))
    service = ResearchFacade(
        sources,
        evidence,
        freshness,
        refresh,
        review_store=review_store,
        require_source_approval=True,
    )

    async def search(_query, limit):
        return [
            SearchResult(
                title="Example Solana Docs",
                url="https://example.org/solana",
                snippet="Solana docs",
                engine="test",
                published_at=None,
            )
        ][:limit]

    async def no_feeds(_intent, limit, *, exclude_urls=None, focus_terms=None):
        return []

    async def no_specialist(_query, limit):
        return {"status": "not_requested", "result_count": 0, "results": []}

    refresh_calls = []

    async def should_not_fetch(*_args, **_kwargs):
        refresh_calls.append(True)
        raise AssertionError("unapproved source was fetched")

    monkeypatch.setattr(facade, "search_web", search)
    monkeypatch.setattr(facade, "discover_feed_items", no_feeds)
    monkeypatch.setattr(facade, "search_deep_web", no_specialist)
    monkeypatch.setattr(refresh, "refresh_source", should_not_fetch)

    first = await service.research("Solana docs", include_specialist_databases=False)
    assert first["status"] == "awaiting_source_review"
    assert first["review_queue"]["pending_count"] == 1
    assert first["evidence"] == []
    assert refresh_calls == []

    candidate = first["review_queue"]["items"][0]
    reviewed = review_store.review_source(
        candidate["candidate_id"],
        "approved",
        "operator-1",
        "Verified publisher",
    )
    assert reviewed["status"] == "approved"
    sources.add(reviewed["url"], reviewed["title"])

    async def fetch_approved(source_id, *, force=False):
        raw = b"<html><body>Approved source evidence.</body></html>"
        evidence.capture(
            source_id,
            raw,
            "Approved source evidence.",
            media_type="text/html",
            http_status=200,
            final_url=sources.get(source_id).url,
            extractor_name="test",
            extractor_version="1",
        )
        freshness.mark_verified(
            source_id,
            raw_sha256=hashlib.sha256(raw).hexdigest(),
            http_status=200,
        )
        return {"status": "updated"}

    monkeypatch.setattr(refresh, "refresh_source", fetch_approved)
    second = await service.research("Solana docs", include_specialist_databases=False)
    assert second["status"] == "ok"
    assert second["acquisition"]["evidence_count"] == 1
    assert second["review_queue"]["pending_count"] == 0
