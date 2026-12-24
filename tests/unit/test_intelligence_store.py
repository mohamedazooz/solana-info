import pytest

from intiligence_mcp.storage.intelligence import IntelligenceStore


def test_graph_entities_and_evidence_linked_relations(tmp_path):
    store = IntelligenceStore(tmp_path / "intel.sqlite3")
    project = store.upsert_entity("Jupiter", "project", "Solana aggregator")
    protocol = store.upsert_entity("Solana", "protocol")
    assert store.upsert_entity("jupiter", "project")["entity_id"] == project["entity_id"]
    edge = store.add_relation(
        project["entity_id"],
        protocol["entity_id"],
        "built_on",
        evidence_id="ev-1",
        confidence=0.9,
        rationale="Official docs",
    )
    assert edge["evidence_id"] == "ev-1"
    result = store.graph_search("Jup")
    assert result["entities"][0]["name"] == "jupiter"
    assert result["relations"][0]["relation_type"] == "built_on"


def test_graph_rejects_unknown_entities_and_invalid_confidence(tmp_path):
    store = IntelligenceStore(tmp_path / "intel.sqlite3")
    a = store.upsert_entity("A", "project")
    with pytest.raises(ValueError):
        store.add_relation(a["entity_id"], "missing", "uses")
    with pytest.raises(ValueError):
        store.add_relation(a["entity_id"], "other", "uses", confidence=2)


def test_source_review_requires_identity_and_records_decision(tmp_path):
    store = IntelligenceStore(tmp_path / "intel.sqlite3")
    candidate = store.propose_source("https://example.org/blog", "Example", score=0.8)
    assert candidate["status"] == "pending"
    with pytest.raises(ValueError):
        store.review_source(candidate["candidate_id"], "approved", "", "Looks useful")
    reviewed = store.review_source(
        candidate["candidate_id"], "approved", "reviewer-1", "Official project docs"
    )
    assert reviewed["status"] == "approved"
    assert store.list_source_candidates("pending") == []
    assert store.list_source_candidates("approved")[0]["reviewer_id"] == "reviewer-1"


def test_source_candidates_deduplicate_and_validate_url(tmp_path):
    store = IntelligenceStore(tmp_path / "intel.sqlite3")
    first = store.propose_source("https://example.org/news", score=0.4)
    second = store.propose_source("https://example.org/news", score=0.9)
    assert first["candidate_id"] == second["candidate_id"]
    assert len(store.list_source_candidates("all")) == 1
    with pytest.raises(ValueError):
        store.propose_source("file:///etc/passwd")


def test_report_storage_round_trip(tmp_path):
    store = IntelligenceStore(tmp_path / "intel.sqlite3")
    report = store.save_report("Daily Solana", "daily", "Evidence summary", ["ev-1"], "fallback")
    loaded = store.get_report(report["report_id"])
    assert loaded["content"] == "Evidence summary"
    assert loaded["evidence_ids"] == ["ev-1"]


def test_external_identity_prevents_same_ticker_from_merging_distinct_tokens(tmp_path):
    store = IntelligenceStore(tmp_path / "identity.sqlite3")
    first = store.upsert_entity(
        "BONK",
        "token",
        identity_namespace="solana_mint",
        identity_value="MintAddress1111111111111111111111111111111",
    )
    second = store.upsert_entity(
        "BONK",
        "token",
        identity_namespace="solana_mint",
        identity_value="MintAddress2222222222222222222222222222222",
    )
    same_first = store.upsert_entity(
        "Bonk Token",
        "token",
        identity_namespace="solana_mint",
        identity_value="MintAddress1111111111111111111111111111111",
    )
    assert first["entity_id"] != second["entity_id"]
    assert first["entity_id"] == same_first["entity_id"]
    assert len(store.graph_search()["entities"]) == 2


def test_external_identity_requires_namespace_and_value_together(tmp_path):
    store = IntelligenceStore(tmp_path / "identity-validation.sqlite3")
    with pytest.raises(ValueError, match="supplied together"):
        store.upsert_entity("Token", "token", identity_namespace="solana_mint")
