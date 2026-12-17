"""Evidence-linked knowledge graph, source review queue, and report persistence."""

from __future__ import annotations

import hashlib
import json
import sqlite3
import uuid
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit

ENTITY_TYPES = {
    "project",
    "protocol",
    "wallet",
    "token",
    "person",
    "organization",
    "validator",
    "other",
}
RELATION_TYPES = {
    "controls",
    "invested_in",
    "built_on",
    "integrates_with",
    "uses",
    "created",
    "associated_with",
    "holds",
    "governs",
    "audits",
    "competes_with",
    "other",
}
SOURCE_STATUSES = {"pending", "approved", "rejected", "needs_review"}


class IntelligenceStore:
    """SQLite store sharing the platform database and preserving evidence provenance."""

    def __init__(self, database_path: str | Path) -> None:
        self.path = str(database_path)
        Path(self.path).parent.mkdir(parents=True, exist_ok=True)
        with self._connect() as db:
            db.executescript("""
                CREATE TABLE IF NOT EXISTS kg_entities (
                    entity_id TEXT PRIMARY KEY, name TEXT NOT NULL, normalized_name TEXT NOT NULL UNIQUE,
                    entity_type TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
                    metadata_json TEXT NOT NULL DEFAULT '{}',
                    identity_namespace TEXT, identity_value TEXT,
                    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                );
                CREATE TABLE IF NOT EXISTS kg_relations (
                    relation_id TEXT PRIMARY KEY, source_entity_id TEXT NOT NULL REFERENCES kg_entities(entity_id),
                    target_entity_id TEXT NOT NULL REFERENCES kg_entities(entity_id), relation_type TEXT NOT NULL,
                    confidence REAL NOT NULL CHECK(confidence >= 0 AND confidence <= 1),
                    evidence_id TEXT, rationale TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                    UNIQUE(source_entity_id,target_entity_id,relation_type,evidence_id)
                );
                CREATE INDEX IF NOT EXISTS idx_kg_rel_source ON kg_relations(source_entity_id);
                CREATE INDEX IF NOT EXISTS idx_kg_rel_target ON kg_relations(target_entity_id);
                CREATE TABLE IF NOT EXISTS source_candidates (
                    candidate_id TEXT PRIMARY KEY, url TEXT NOT NULL UNIQUE, title TEXT NOT NULL DEFAULT '',
                    discovered_by TEXT NOT NULL DEFAULT 'agent', rationale TEXT NOT NULL DEFAULT '',
                    score REAL NOT NULL DEFAULT 0 CHECK(score >= 0 AND score <= 1), status TEXT NOT NULL DEFAULT 'pending'
                    CHECK(status IN ('pending','approved','rejected','needs_review')),
                    reviewer_id TEXT, review_note TEXT, created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                    reviewed_at TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_source_candidates_status ON source_candidates(status,created_at);
                CREATE TABLE IF NOT EXISTS source_candidate_events (
                    event_id TEXT PRIMARY KEY, candidate_id TEXT NOT NULL REFERENCES source_candidates(candidate_id),
                    previous_status TEXT NOT NULL, new_status TEXT NOT NULL, reviewer_id TEXT NOT NULL,
                    rationale TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                );
                CREATE TABLE IF NOT EXISTS intelligence_reports (
                    report_id TEXT PRIMARY KEY, title TEXT NOT NULL, report_type TEXT NOT NULL,
                    content TEXT NOT NULL, evidence_ids_json TEXT NOT NULL, generation_mode TEXT NOT NULL,
                    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                );
            """)
            columns = {row["name"] for row in db.execute("PRAGMA table_info(kg_entities)")}
            if "identity_namespace" not in columns:
                db.execute("ALTER TABLE kg_entities ADD COLUMN identity_namespace TEXT")
            if "identity_value" not in columns:
                db.execute("ALTER TABLE kg_entities ADD COLUMN identity_value TEXT")
            db.execute(
                """CREATE UNIQUE INDEX IF NOT EXISTS idx_kg_entities_identity
                ON kg_entities(identity_namespace, identity_value)
                WHERE identity_namespace IS NOT NULL AND identity_value IS NOT NULL"""
            )

    @contextmanager
    def _connect(self) -> Iterator[sqlite3.Connection]:
        db = sqlite3.connect(self.path, timeout=10)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA busy_timeout=10000")
        try:
            with db:
                yield db
        finally:
            db.close()

    def upsert_entity(
        self,
        name: str,
        entity_type: str,
        description: str = "",
        metadata: dict | None = None,
        *,
        identity_namespace: str | None = None,
        identity_value: str | None = None,
    ) -> dict:
        clean = " ".join(name.split())
        if not clean or len(clean) > 300:
            raise ValueError("Entity name must contain 1-300 characters")
        if entity_type not in ENTITY_TYPES:
            raise ValueError(f"entity_type must be one of: {', '.join(sorted(ENTITY_TYPES))}")
        if len(description) > 4000:
            raise ValueError("description exceeds 4000 characters")

        namespace = identity_namespace.strip().casefold() if identity_namespace else None
        identifier = identity_value.strip() if identity_value else None
        if bool(namespace) != bool(identifier):
            raise ValueError("identity_namespace and identity_value must be supplied together")
        if namespace and (len(namespace) > 100 or len(identifier or "") > 500):
            raise ValueError("Entity identity exceeds its allowed length")
        metadata_json = json.dumps(metadata or {}, sort_keys=True)
        if namespace and identifier:
            normalized = f"{clean.casefold()}::{namespace}:{identifier}"
            entity_id = hashlib.sha256(f"identity:{namespace}:{identifier}".encode()).hexdigest()
        else:
            normalized = clean.casefold()
            entity_id = hashlib.sha256(normalized.encode()).hexdigest()

        with self._connect() as db:
            row = None
            if namespace and identifier:
                row = db.execute(
                    "SELECT * FROM kg_entities WHERE identity_namespace=? AND identity_value=?",
                    (namespace, identifier),
                ).fetchone()
            if row is not None:
                db.execute(
                    """UPDATE kg_entities SET name=?, entity_type=?,
                    description=CASE WHEN ?='' THEN description ELSE ? END,
                    metadata_json=CASE WHEN ?='{}' THEN metadata_json ELSE ? END
                    WHERE entity_id=?""",
                    (
                        clean,
                        entity_type,
                        description,
                        description,
                        metadata_json,
                        metadata_json,
                        row["entity_id"],
                    ),
                )
            else:
                db.execute(
                    """INSERT INTO kg_entities(
                        entity_id,name,normalized_name,entity_type,description,metadata_json,
                        identity_namespace,identity_value
                    ) VALUES(?,?,?,?,?,?,?,?)
                    ON CONFLICT(normalized_name) DO UPDATE SET
                    name=excluded.name, entity_type=excluded.entity_type,
                    description=CASE WHEN excluded.description='' THEN kg_entities.description ELSE excluded.description END,
                    metadata_json=CASE WHEN excluded.metadata_json='{}' THEN kg_entities.metadata_json ELSE excluded.metadata_json END,
                    identity_namespace=excluded.identity_namespace,
                    identity_value=excluded.identity_value""",
                    (
                        entity_id,
                        clean,
                        normalized,
                        entity_type,
                        description,
                        metadata_json,
                        namespace,
                        identifier,
                    ),
                )
            if namespace and identifier:
                row = db.execute(
                    "SELECT * FROM kg_entities WHERE identity_namespace=? AND identity_value=?",
                    (namespace, identifier),
                ).fetchone()
            else:
                row = db.execute(
                    "SELECT * FROM kg_entities WHERE normalized_name=?", (normalized,)
                ).fetchone()
        if row is None:
            raise RuntimeError("Entity upsert did not persist")
        return dict(row)

    def add_relation(
        self,
        source_entity_id: str,
        target_entity_id: str,
        relation_type: str,
        evidence_id: str | None = None,
        confidence: float = 0.5,
        rationale: str = "",
    ) -> dict:
        if relation_type not in RELATION_TYPES:
            raise ValueError(f"relation_type must be one of: {', '.join(sorted(RELATION_TYPES))}")
        if source_entity_id == target_entity_id:
            raise ValueError("Self-relations are not allowed")
        if not 0 <= confidence <= 1:
            raise ValueError("confidence must be between 0 and 1")
        if len(rationale) > 4000:
            raise ValueError("rationale exceeds 4000 characters")
        relation_id = hashlib.sha256(
            f"{source_entity_id}:{target_entity_id}:{relation_type}:{evidence_id or ''}".encode()
        ).hexdigest()
        with self._connect() as db:
            for entity_id in (source_entity_id, target_entity_id):
                if (
                    db.execute(
                        "SELECT 1 FROM kg_entities WHERE entity_id=?", (entity_id,)
                    ).fetchone()
                    is None
                ):
                    raise ValueError("Unknown entity ID")
            db.execute(
                """INSERT INTO kg_relations(relation_id,source_entity_id,target_entity_id,relation_type,confidence,evidence_id,rationale)
                VALUES(?,?,?,?,?,?,?) ON CONFLICT(source_entity_id,target_entity_id,relation_type,evidence_id)
                DO UPDATE SET confidence=excluded.confidence,rationale=excluded.rationale""",
                (
                    relation_id,
                    source_entity_id,
                    target_entity_id,
                    relation_type,
                    confidence,
                    evidence_id,
                    rationale,
                ),
            )
            row = db.execute(
                "SELECT * FROM kg_relations WHERE relation_id=?", (relation_id,)
            ).fetchone()
        return dict(row) if row else {"status": "stored"}

    def graph_search(self, query: str = "", limit: int = 50) -> dict:
        if not 1 <= limit <= 200:
            raise ValueError("limit must be between 1 and 200")
        with self._connect() as db:
            if query.strip():
                needle = f"%{query.strip()}%"
                entities = db.execute(
                    "SELECT * FROM kg_entities WHERE name LIKE ? OR description LIKE ? ORDER BY name LIMIT ?",
                    (needle, needle, limit),
                ).fetchall()
            else:
                entities = db.execute(
                    "SELECT * FROM kg_entities ORDER BY created_at DESC LIMIT ?", (limit,)
                ).fetchall()
            ids = [row["entity_id"] for row in entities]
            relations = []
            if ids:
                marks = ",".join("?" for _ in ids)
                relations = db.execute(
                    f"SELECT r.*,s.name AS source_name,t.name AS target_name FROM kg_relations r JOIN kg_entities s ON s.entity_id=r.source_entity_id JOIN kg_entities t ON t.entity_id=r.target_entity_id WHERE r.source_entity_id IN ({marks}) OR r.target_entity_id IN ({marks}) ORDER BY r.created_at DESC LIMIT ?",
                    (*ids, *ids, limit * 4),
                ).fetchall()
        return {"entities": [dict(x) for x in entities], "relations": [dict(x) for x in relations]}

    def propose_source(
        self,
        url: str,
        title: str = "",
        discovered_by: str = "agent",
        rationale: str = "",
        score: float = 0.0,
    ) -> dict:
        parts = urlsplit(url.strip())
        if (
            parts.scheme not in {"http", "https"}
            or not parts.hostname
            or parts.username
            or parts.password
        ):
            raise ValueError("Only public HTTP(S) URLs without embedded credentials are accepted")
        if not 0 <= score <= 1:
            raise ValueError("score must be between 0 and 1")
        canonical = url.strip().rstrip("/")
        candidate_id = hashlib.sha256(canonical.encode()).hexdigest()
        with self._connect() as db:
            db.execute(
                "INSERT OR IGNORE INTO source_candidates(candidate_id,url,title,discovered_by,rationale,score) VALUES(?,?,?,?,?,?)",
                (
                    candidate_id,
                    canonical,
                    title[:500],
                    discovered_by[:200],
                    rationale[:4000],
                    score,
                ),
            )
            row = db.execute("SELECT * FROM source_candidates WHERE url=?", (canonical,)).fetchone()
        return dict(row)

    def list_source_candidates(self, status: str = "pending", limit: int = 50) -> list[dict]:
        if status not in SOURCE_STATUSES | {"all"}:
            raise ValueError("Invalid source status")
        if not 1 <= limit <= 200:
            raise ValueError("limit must be between 1 and 200")
        with self._connect() as db:
            if status == "all":
                rows = db.execute(
                    "SELECT * FROM source_candidates ORDER BY created_at DESC LIMIT ?", (limit,)
                ).fetchall()
            else:
                rows = db.execute(
                    "SELECT * FROM source_candidates WHERE status=? ORDER BY score DESC,created_at LIMIT ?",
                    (status, limit),
                ).fetchall()
        return [dict(row) for row in rows]

    def review_source(
        self, candidate_id: str, status: str, reviewer_id: str, rationale: str
    ) -> dict | None:
        if status not in SOURCE_STATUSES - {"pending"}:
            raise ValueError("Review status must be approved, rejected, or needs_review")
        reviewer, reason = reviewer_id.strip(), " ".join(rationale.split())
        if not reviewer or len(reviewer) > 200 or not reason or len(reason) > 4000:
            raise ValueError("Reviewer identity and a rationale (1-4000 chars) are required")
        with self._connect() as db:
            row = db.execute(
                "SELECT status FROM source_candidates WHERE candidate_id=?", (candidate_id,)
            ).fetchone()
            if row is None:
                return None
            db.execute(
                "UPDATE source_candidates SET status=?,reviewer_id=?,review_note=?,reviewed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE candidate_id=?",
                (status, reviewer, reason, candidate_id),
            )
            db.execute(
                "INSERT INTO source_candidate_events(event_id,candidate_id,previous_status,new_status,reviewer_id,rationale) VALUES(?,?,?,?,?,?)",
                (uuid.uuid4().hex, candidate_id, row["status"], status, reviewer, reason),
            )
            updated = db.execute(
                "SELECT * FROM source_candidates WHERE candidate_id=?", (candidate_id,)
            ).fetchone()
        return dict(updated)

    def save_report(
        self,
        title: str,
        report_type: str,
        content: str,
        evidence_ids: list[str],
        generation_mode: str,
    ) -> dict:
        report_id = uuid.uuid4().hex
        with self._connect() as db:
            db.execute(
                "INSERT INTO intelligence_reports(report_id,title,report_type,content,evidence_ids_json,generation_mode) VALUES(?,?,?,?,?,?)",
                (
                    report_id,
                    title[:300],
                    report_type[:100],
                    content,
                    json.dumps(list(dict.fromkeys(evidence_ids))),
                    generation_mode,
                ),
            )
            row = db.execute(
                "SELECT * FROM intelligence_reports WHERE report_id=?", (report_id,)
            ).fetchone()
        result = dict(row)
        result["evidence_ids"] = json.loads(result.pop("evidence_ids_json"))
        return result

    def get_report(self, report_id: str) -> dict | None:
        with self._connect() as db:
            row = db.execute(
                "SELECT * FROM intelligence_reports WHERE report_id=?", (report_id,)
            ).fetchone()
        if row is None:
            return None
        result = dict(row)
        result["evidence_ids"] = json.loads(result.pop("evidence_ids_json"))
        return result
