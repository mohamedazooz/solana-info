"""Load and validate the canonical Solana research domain catalog."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

_CATALOG_PATH = Path(__file__).resolve().parents[3] / "config" / "domain_catalog.json"
_DOMAIN_ID = re.compile(r"^[a-z][a-z0-9_]{1,79}$")


def load_domain_catalog(path: str | Path | None = None) -> list[dict[str, Any]]:
    """Load the checked-in taxonomy and reject malformed or duplicate entries."""
    catalog_path = Path(path) if path is not None else _CATALOG_PATH
    payload = json.loads(catalog_path.read_text(encoding="utf-8"))
    if not isinstance(payload, dict) or payload.get("schema_version") != 1:
        raise ValueError("Unsupported domain catalog schema_version")
    domains = payload.get("domains")
    if not isinstance(domains, list) or not domains:
        raise ValueError("Domain catalog must contain a non-empty domains list")
    seen_ids: set[str] = set()
    seen_aliases: set[str] = set()
    for domain in domains:
        if not isinstance(domain, dict):
            raise TypeError("Each domain entry must be an object")
        domain_id = domain.get("id")
        if not isinstance(domain_id, str) or not _DOMAIN_ID.fullmatch(domain_id):
            raise ValueError(f"Invalid domain id: {domain_id!r}")
        if domain_id in seen_ids:
            raise ValueError(f"Duplicate domain id: {domain_id}")
        seen_ids.add(domain_id)
        required_fields = (
            "title",
            "aliases",
            "entity_types",
            "source_families",
            "query_packs",
            "playbooks",
        )
        for field in required_fields:
            if field not in domain:
                raise ValueError(f"Domain {domain_id} is missing {field}")
        if not isinstance(domain["title"], str) or not domain["title"].strip():
            raise ValueError(f"Domain {domain_id} has an empty title")
        for field in ("aliases", "entity_types", "source_families", "query_packs", "playbooks"):
            values = domain[field]
            if (
                not isinstance(values, list)
                or not values
                or any(not isinstance(value, str) or not value.strip() for value in values)
            ):
                raise ValueError(f"Domain {domain_id} has invalid {field}")
        for alias in domain["aliases"]:
            normalized = alias.casefold().strip()
            if normalized in seen_aliases:
                raise ValueError(f"Duplicate domain alias: {alias}")
            seen_aliases.add(normalized)
    return domains


def find_domain(
    domain_id_or_alias: str, catalog: list[dict[str, Any]] | None = None
) -> dict[str, Any] | None:
    """Resolve a domain by stable ID or unambiguous exact alias."""
    query = " ".join(domain_id_or_alias.casefold().split())
    if not query:
        return None
    for domain in catalog if catalog is not None else load_domain_catalog():
        aliases = {" ".join(alias.casefold().split()) for alias in domain["aliases"]}
        if query == domain["id"].casefold() or query in aliases:
            return domain
    return None
