import json

import pytest

from intiligence_mcp.research.domain_catalog import find_domain, load_domain_catalog


def test_domain_catalog_is_valid_and_resolves_aliases():
    domains = load_domain_catalog()
    assert len(domains) == 12
    assert find_domain("mev")["id"] == "mev_arbitrage"
    assert find_domain("protocol_runtime_governance", domains)["title"].startswith("Protocol")


def test_domain_catalog_rejects_duplicate_aliases(tmp_path):
    path = tmp_path / "domains.json"
    domain = {
        "id": "domain_one",
        "title": "One",
        "aliases": ["same"],
        "entity_types": ["protocol"],
        "source_families": ["official_docs"],
        "query_packs": ["query"],
        "playbooks": ["playbook"],
    }
    duplicate = {**domain, "id": "domain_two"}
    path.write_text(
        json.dumps({"schema_version": 1, "domains": [domain, duplicate]}), encoding="utf-8"
    )
    with pytest.raises(ValueError, match="Duplicate domain alias"):
        load_domain_catalog(path)
