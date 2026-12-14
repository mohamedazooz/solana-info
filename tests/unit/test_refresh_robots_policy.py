from intiligence_mcp.policy.robots import RobotsPolicyError
from intiligence_mcp.research import refresh
from intiligence_mcp.research.refresh import RefreshService
from intiligence_mcp.storage.challenges import AccessChallengeStore
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.source_registry import SourceRegistry


def _service(tmp_path):
    database = tmp_path / "refresh-robots-policy.sqlite3"
    sources = SourceRegistry(database)
    evidence = EvidenceStore(database)
    freshness = FreshnessStore(database)
    challenges = AccessChallengeStore(database)
    service = RefreshService(sources, evidence, freshness, challenges)
    source = sources.add("https://example.com/docs")
    freshness.ensure(source.source_id)
    return service, source


async def test_refresh_source_treats_robots_policy_error_as_denied(tmp_path, monkeypatch):
    service, source = _service(tmp_path)

    async def fake_fetch(*_args, **_kwargs):
        raise RobotsPolicyError("robots.txt returned 429; acquisition denied")

    monkeypatch.setattr(refresh, "fetch_response_details", fake_fetch)
    result = await service.refresh_source(source.source_id, force=True)

    assert result["status"] == "blocked_by_robots_txt"
    assert result["source_id"] == source.source_id
