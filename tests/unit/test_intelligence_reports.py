import pytest

from intiligence_mcp.research.reports import build_report
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.intelligence import IntelligenceStore
from intiligence_mcp.storage.source_registry import SourceRegistry


def test_report_uses_existing_evidence_and_persists_provenance(tmp_path):
    database = tmp_path / "platform.sqlite3"
    sources = SourceRegistry(database)
    source = sources.add("https://solana.com/docs")
    evidence = EvidenceStore(database)
    record = evidence.save(source.source_id, "Solana documentation release notes")
    intelligence = IntelligenceStore(database)

    report = build_report(
        [record.evidence_id],
        evidence,
        intelligence,
        title="Solana daily brief",
    )

    assert report["generation_mode"] == "evidence_inventory_no_llm"
    assert record.evidence_id in report["evidence_ids"]
    assert "Solana documentation release notes" in report["content"]
    assert intelligence.get_report(report["report_id"])["evidence_ids"] == [record.evidence_id]


def test_report_rejects_unknown_evidence(tmp_path):
    database = tmp_path / "platform.sqlite3"
    SourceRegistry(database)
    EvidenceStore(database)
    intelligence = IntelligenceStore(database)
    with pytest.raises(ValueError, match="Unknown evidence"):
        build_report(["missing"], EvidenceStore(database), intelligence, title="Brief")
