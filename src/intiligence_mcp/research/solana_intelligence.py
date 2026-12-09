"""Daily Solana ecosystem research built on the evidence-first Intiligence pipeline.

This is the single domain orchestrator. It delegates discovery and acquisition to
ResearchFacade, so source identity, freshness, SSRF controls and evidence storage
remain centralized rather than duplicated in the former OmniPulse runtime.
"""

from __future__ import annotations

import json
import sqlite3
import uuid
from collections.abc import Iterator
from contextlib import contextmanager
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from intiligence_mcp.research.facade import ResearchFacade
from intiligence_mcp.storage.intelligence import IntelligenceStore

SOLANA_TOPICS: tuple[dict[str, str], ...] = (
    {
        "key": "protocol_governance",
        "label": "Protocol, runtime, releases & governance",
        "query": "Solana protocol runtime mainnet releases upgrades SIMD governance validator client changes latest",
    },
    {
        "key": "defi_markets",
        "label": "DeFi, DEX, lending, liquidity & yield",
        "query": "Solana DeFi DEX AMM lending borrowing perpetuals stablecoins staking liquid staking yield risk updates",
    },
    {
        "key": "trading_market_structure",
        "label": "Trading, token launches & market structure",
        "query": "Solana trading market structure token launches liquidity slippage routing execution market data latest",
    },
    {
        "key": "mev_arbitrage",
        "label": "MEV, searchers, bundles & arbitrage research",
        "query": "Solana MEV Jito searchers bundles priority fees order flow transaction ordering arbitrage research latest",
    },
    {
        "key": "tokens_onchain",
        "label": "Tokens, wallets, programs & on-chain analytics",
        "query": "Solana SPL tokens token extensions wallets holders program activity transactions on-chain analytics latest",
    },
    {
        "key": "nft_gaming",
        "label": "NFTs, compressed NFTs, gaming & consumer apps",
        "query": "Solana NFT compressed NFTs marketplaces gaming consumer applications creator economy updates latest",
    },
    {
        "key": "airdrops_rewards",
        "label": "Airdrops, points, grants & rewards",
        "query": "Solana ecosystem airdrop points rewards incentives grants eligibility snapshots official announcements latest",
    },
    {
        "key": "developer_ecosystem",
        "label": "Developers, SDKs, APIs & application tooling",
        "query": "Solana developers Rust Anchor SDK APIs RPC tooling testing deployment indexing tutorials releases latest",
    },
    {
        "key": "validators_infrastructure",
        "label": "Validators, RPC, clients & infrastructure",
        "query": "Solana validators RPC providers Agave Firedancer infrastructure hosting snapshots performance monitoring updates",
    },
    {
        "key": "security_incidents",
        "label": "Security, audits, vulnerabilities & incidents",
        "query": "Solana security audit vulnerability exploit incident response postmortem bug bounty protocol risk latest",
    },
    {
        "key": "ecosystem_projects",
        "label": "Projects, teams, funding & integrations",
        "query": "Solana ecosystem projects startups funding grants accelerators partnerships integrations new launches latest",
    },
    {
        "key": "research_analytics",
        "label": "Research, datasets, metrics & education",
        "query": "Solana technical research papers datasets dashboards metrics benchmarks ecosystem analytics education latest",
    },
)


class SolanaIntelligenceService:
    """Run a bounded daily sweep and retain a deduplicated evidence index."""

    def __init__(self, research: ResearchFacade, database_path: str | Path) -> None:
        self.research = research
        self.database_path = str(database_path)
        self.intelligence_store = IntelligenceStore(database_path)
        Path(self.database_path).parent.mkdir(parents=True, exist_ok=True)
        self._initialize()

    @contextmanager
    def _connect(self) -> Iterator[sqlite3.Connection]:
        db = sqlite3.connect(self.database_path, timeout=15)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA busy_timeout=15000")
        try:
            with db:
                yield db
        finally:
            db.close()

    def _initialize(self) -> None:
        with self._connect() as db:
            db.execute("PRAGMA journal_mode=WAL")
            db.executescript(
                """
                CREATE TABLE IF NOT EXISTS solana_daily_runs (
                    run_id TEXT PRIMARY KEY,
                    started_at TEXT NOT NULL,
                    completed_at TEXT NOT NULL,
                    status TEXT NOT NULL,
                    topic_count INTEGER NOT NULL,
                    evidence_count INTEGER NOT NULL,
                    new_evidence_count INTEGER NOT NULL,
                    report_json TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS solana_findings (
                    evidence_id TEXT PRIMARY KEY,
                    source_id TEXT NOT NULL,
                    topic_key TEXT NOT NULL,
                    title TEXT,
                    url TEXT NOT NULL,
                    first_seen_at TEXT NOT NULL,
                    last_seen_at TEXT NOT NULL,
                    last_run_id TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_solana_findings_topic
                    ON solana_findings(topic_key, last_seen_at);
                CREATE TABLE IF NOT EXISTS solana_run_findings (
                    run_id TEXT NOT NULL,
                    evidence_id TEXT NOT NULL,
                    topic_key TEXT NOT NULL,
                    PRIMARY KEY (run_id, evidence_id, topic_key),
                    FOREIGN KEY (run_id) REFERENCES solana_daily_runs(run_id),
                    FOREIGN KEY (evidence_id) REFERENCES solana_findings(evidence_id)
                );
                """
            )

    async def run_daily(
        self,
        *,
        max_sources_per_topic: int = 2,
        topics: tuple[dict[str, str], ...] = SOLANA_TOPICS,
    ) -> dict[str, Any]:
        if (
            isinstance(max_sources_per_topic, bool)
            or not isinstance(max_sources_per_topic, int)
            or not 1 <= max_sources_per_topic <= 3
        ):
            raise ValueError("max_sources_per_topic must be between 1 and 3")

        started_at = datetime.now(UTC).isoformat()
        run_id = str(uuid.uuid4())
        topic_results: list[dict[str, Any]] = []
        findings_by_id: dict[str, dict[str, Any]] = {}
        topic_links: set[tuple[str, str]] = set()

        for topic in topics:
            try:
                packet = await self.research.research(
                    topic["query"],
                    max_sources=max_sources_per_topic,
                    freshness_mode="balanced",
                    include_specialist_databases=False,
                )
                topic_findings = []
                for evidence in packet.get("evidence", []):
                    evidence_id = evidence.get("evidence_id")
                    if not evidence_id:
                        continue
                    item = {
                        "evidence_id": evidence_id,
                        "source_id": evidence.get("source_id", ""),
                        "topic_key": topic["key"],
                        "title": evidence.get("title") or topic["label"],
                        "url": evidence.get("url", ""),
                        "captured_at": evidence.get("captured_at"),
                        "freshness": evidence.get("freshness", "unknown"),
                        "acquisition_status": evidence.get("acquisition_status", "unknown"),
                    }
                    findings_by_id.setdefault(evidence_id, item)
                    if item["url"].startswith(("http://", "https://")):
                        self.intelligence_store.propose_source(
                            item["url"],
                            item["title"],
                            "daily-solana-agent",
                            f"Discovered during topic scan: {topic['label']}",
                            0.5,
                        )
                    topic_links.add((evidence_id, topic["key"]))
                    topic_findings.append(item)
                topic_results.append(
                    {
                        "topic": topic["key"],
                        "label": topic["label"],
                        "status": packet.get("status", "unknown"),
                        "search": packet.get("search", {}),
                        "evidence_count": len(topic_findings),
                        "findings": topic_findings,
                    }
                )
            except Exception as exc:  # noqa: BLE001 - isolate topic failures and continue the sweep.
                topic_results.append(
                    {
                        "topic": topic["key"],
                        "label": topic["label"],
                        "status": "error",
                        "error_type": type(exc).__name__,
                        "evidence_count": 0,
                        "findings": [],
                    }
                )

        completed_at = datetime.now(UTC).isoformat()
        new_count = 0
        with self._connect() as db:
            for item in findings_by_id.values():
                cursor = db.execute(
                    """
                    INSERT OR IGNORE INTO solana_findings
                    (evidence_id, source_id, topic_key, title, url, first_seen_at, last_seen_at, last_run_id)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                    """,
                    (
                        item["evidence_id"],
                        item["source_id"],
                        item["topic_key"],
                        item["title"],
                        item["url"],
                        completed_at,
                        completed_at,
                        run_id,
                    ),
                )
                new_count += cursor.rowcount
                db.execute(
                    """
                    UPDATE solana_findings
                    SET last_seen_at=?, last_run_id=?, title=?, url=?
                    WHERE evidence_id=?
                    """,
                    (completed_at, run_id, item["title"], item["url"], item["evidence_id"]),
                )
            report = {
                "run_id": run_id,
                "started_at": started_at,
                "completed_at": completed_at,
                "status": _overall_status(topic_results),
                "topics_scanned": len(topic_results),
                "evidence_count": len(findings_by_id),
                "new_evidence_count": new_count,
                "repeat_evidence_count": len(findings_by_id) - new_count,
                "topics": topic_results,
                "notice": (
                    "Findings are source-linked evidence, not verified investment advice or "
                    "automatically confirmed claims. Review original sources and timestamps."
                ),
            }
            db.execute(
                """
                INSERT INTO solana_daily_runs
                (run_id, started_at, completed_at, status, topic_count, evidence_count,
                 new_evidence_count, report_json)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    run_id,
                    started_at,
                    completed_at,
                    report["status"],
                    len(topic_results),
                    len(findings_by_id),
                    new_count,
                    json.dumps(report, ensure_ascii=False, separators=(",", ":")),
                ),
            )
            for evidence_id, topic_key in topic_links:
                db.execute(
                    "INSERT OR IGNORE INTO solana_run_findings(run_id, evidence_id, topic_key) VALUES (?, ?, ?)",
                    (run_id, evidence_id, topic_key),
                )
        return report


def _overall_status(topic_results: list[dict[str, Any]]) -> str:
    statuses = [item.get("status") for item in topic_results]
    successful = sum(status == "ok" for status in statuses)
    failed = sum(status == "error" for status in statuses)
    if successful and failed:
        return "partial"
    if successful:
        return "completed"
    if failed:
        return "failed"
    return "no_evidence_found"
