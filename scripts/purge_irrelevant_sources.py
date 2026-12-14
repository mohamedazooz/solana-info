"""Remove registered sources that fail the Solana relevance gate.

Usage (inside the worker container):

    python scripts/purge_irrelevant_sources.py --dry-run
    python scripts/purge_irrelevant_sources.py --apply

The script deletes a source together with its evidence, artifacts, freshness
state, challenges and daily-run links.  It is intentionally conservative:
sources without a title or URL that mention a configured Solana term are
removed, which is exactly the same gate used for new search discovery.
"""

from __future__ import annotations

import argparse
import sqlite3
import sys
from pathlib import Path
from urllib.parse import urlsplit

from intiligence_mcp.config import settings
from intiligence_mcp.research.relevance import configured_terms, is_relevant


def _tables(db: sqlite3.Connection) -> set[str]:
    return {row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}


def _blocked_host(url: str) -> bool:
    host = (urlsplit(url).hostname or "").lower().rstrip(".")
    if not host:
        return False
    deny = settings.domains(settings.domain_denylist)
    return any(host == denied or host.endswith("." + denied) for denied in deny)


def _find_doomed(db: sqlite3.Connection) -> list[tuple[str, str, str]]:
    rows = db.execute("SELECT source_id, url, COALESCE(title, '') FROM sources").fetchall()
    return [
        (source_id, url, title)
        for source_id, url, title in rows
        if _blocked_host(url) or not is_relevant(title, url)
    ]


def _purge(db: sqlite3.Connection, doomed: list[tuple[str, str, str]]) -> dict[str, int]:
    tables = _tables(db)
    counts: dict[str, int] = {}

    db.execute("CREATE TEMP TABLE _doomed(source_id TEXT PRIMARY KEY)")
    db.executemany(
        "INSERT INTO _doomed(source_id) VALUES(?)",
        [(source_id,) for source_id, _url, _title in doomed],
    )
    db.execute("CREATE TEMP TABLE _doomed_evidence(evidence_id TEXT PRIMARY KEY)")
    if "evidence" in tables:
        db.execute(
            "INSERT INTO _doomed_evidence "
            "SELECT evidence_id FROM evidence WHERE source_id IN (SELECT source_id FROM _doomed)"
        )
    db.execute("CREATE TEMP TABLE _doomed_artifacts(artifact_id TEXT PRIMARY KEY)")
    if "artifacts" in tables:
        db.execute(
            "INSERT INTO _doomed_artifacts "
            "SELECT artifact_id FROM artifacts WHERE source_id IN (SELECT source_id FROM _doomed)"
        )
    db.execute("CREATE TEMP TABLE _doomed_candidates(candidate_id TEXT PRIMARY KEY)")
    if "source_candidates" in tables:
        for candidate_id, url, title in db.execute(
            "SELECT candidate_id, url, COALESCE(title, '') FROM source_candidates"
        ).fetchall():
            if _blocked_host(url) or not is_relevant(title, url):
                db.execute(
                    "INSERT INTO _doomed_candidates(candidate_id) VALUES(?)", (candidate_id,)
                )

    deletes: list[tuple[str, str]] = [
        (
            "evidence_capsules",
            (
                "DELETE FROM evidence_capsules WHERE evidence_id IN "
                "(SELECT evidence_id FROM _doomed_evidence)"
            ),
        ),
        (
            "representations",
            (
                "DELETE FROM representations WHERE evidence_id IN "
                "(SELECT evidence_id FROM _doomed_evidence) OR artifact_id IN "
                "(SELECT artifact_id FROM _doomed_artifacts)"
            ),
        ),
        (
            "artifacts",
            "DELETE FROM artifacts WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
        (
            "artifact_blobs",
            (
                "DELETE FROM artifact_blobs WHERE raw_sha256 NOT IN "
                "(SELECT raw_sha256 FROM artifacts)"
            ),
        ),
        (
            "evidence",
            "DELETE FROM evidence WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
        (
            "access_challenges",
            "DELETE FROM access_challenges WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
        (
            "freshness_events",
            "DELETE FROM freshness_events WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
        (
            "source_freshness",
            "DELETE FROM source_freshness WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
        (
            "solana_run_findings",
            (
                "DELETE FROM solana_run_findings WHERE evidence_id IN "
                "(SELECT evidence_id FROM _doomed_evidence)"
            ),
        ),
        (
            "solana_findings",
            (
                "DELETE FROM solana_findings WHERE evidence_id IN "
                "(SELECT evidence_id FROM _doomed_evidence)"
            ),
        ),
        (
            "kg_relations",
            (
                "DELETE FROM kg_relations WHERE evidence_id IN "
                "(SELECT evidence_id FROM _doomed_evidence)"
            ),
        ),
        (
            "source_candidate_events",
            (
                "DELETE FROM source_candidate_events WHERE candidate_id IN "
                "(SELECT candidate_id FROM _doomed_candidates)"
            ),
        ),
        (
            "source_candidates",
            (
                "DELETE FROM source_candidates WHERE candidate_id IN "
                "(SELECT candidate_id FROM _doomed_candidates)"
            ),
        ),
        (
            "sources",
            "DELETE FROM sources WHERE source_id IN (SELECT source_id FROM _doomed)",
        ),
    ]
    for table, statement in deletes:
        if table not in tables:
            continue
        cursor = db.execute(statement)
        counts[table] = counts.get(table, 0) + max(cursor.rowcount, 0)

    counts["sources_checked"] = len(doomed)
    return counts


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Purge non-Solana sources from the registry")
    parser.add_argument(
        "--database",
        default=settings.source_registry_path,
        help=f"SQLite database path (default: {settings.source_registry_path})",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--apply", action="store_true", help="Delete the matching rows")
    mode.add_argument(
        "--dry-run", action="store_true", help="Only report what would be deleted (default)"
    )
    args = parser.parse_args(argv)

    path = Path(args.database)
    if not path.exists():
        print(f"database not found: {path}", file=sys.stderr)
        return 2

    with sqlite3.connect(path, timeout=30) as db:
        db.execute("PRAGMA foreign_keys=ON")
        doomed = _find_doomed(db)
        print(f"relevance terms: {', '.join(configured_terms())}")
        print(f"database: {path}")
        print(f"sources matching the gate to purge: {len(doomed)}")
        for source_id, url, title in doomed:
            print(f"  - {url}  ({title[:80] or 'no title'})")
        if not args.apply:
            print("dry run only; pass --apply to delete")
            return 0
        counts = _purge(db, doomed)
        print("deleted rows:")
        for table, count in sorted(counts.items()):
            print(f"  {table}: {count}")
        db.commit()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
