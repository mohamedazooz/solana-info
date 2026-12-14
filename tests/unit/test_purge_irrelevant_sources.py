import importlib.util
from pathlib import Path

from intiligence_mcp.config import settings
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.source_registry import SourceRegistry

_SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "purge_irrelevant_sources.py"


def _load_script():
    spec = importlib.util.spec_from_file_location("purge_irrelevant_sources", _SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def test_purge_removes_junk_sources_and_their_evidence(tmp_path):
    database = tmp_path / "purge.sqlite3"
    sources = SourceRegistry(database)
    evidence = EvidenceStore(database)
    freshness = FreshnessStore(database)

    good = sources.add("https://solana.com/news", "Solana network news")
    junk = sources.add("https://www.el-ahly.com/", "Banque Misr")
    for source in (good, junk):
        freshness.ensure(source.source_id)
        evidence.capture(
            source.source_id,
            b"<html><body>Captured</body></html>",
            "Captured",
            media_type="text/html",
            http_status=200,
            final_url=source.url,
            extractor_name="test",
            extractor_version="1",
        )

    module = _load_script()
    assert module.main(["--database", str(database), "--apply"]) == 0

    remaining = SourceRegistry(database)
    assert remaining.get(good.source_id) is not None
    assert remaining.get(junk.source_id) is None
    assert evidence.latest_for_source(junk.source_id) is None
    assert freshness.get(junk.source_id) is None


def test_purge_removes_denylisted_hosts_even_when_relevant(tmp_path, monkeypatch):
    database = tmp_path / "denylist.sqlite3"
    sources = SourceRegistry(database)

    good = sources.add("https://solana.com/news", "Solana network news")
    blocked = sources.add("https://junk.example/solana-news", "Solana news roundup")

    monkeypatch.setattr(settings, "domain_denylist", "junk.example")

    module = _load_script()
    assert module.main(["--database", str(database), "--apply"]) == 0

    remaining = SourceRegistry(database)
    assert remaining.get(good.source_id) is not None
    assert remaining.get(blocked.source_id) is None
