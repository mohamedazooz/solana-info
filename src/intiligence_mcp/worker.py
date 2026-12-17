"""Single background worker for source refresh and daily Solana intelligence."""

from __future__ import annotations

import argparse
import asyncio
import logging
import time
from typing import Any

from intiligence_mcp.config import settings
from intiligence_mcp.research.facade import ResearchFacade
from intiligence_mcp.research.knowledge_base import KnowledgeBase
from intiligence_mcp.research.refresh import RefreshService
from intiligence_mcp.research.solana_intelligence import SolanaIntelligenceService
from intiligence_mcp.storage.challenges import AccessChallengeStore
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.intelligence import IntelligenceStore
from intiligence_mcp.storage.source_registry import SourceRegistry

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
logger = logging.getLogger("intiligence.worker")


def _build_services() -> tuple[RefreshService, SolanaIntelligenceService]:
    sources = SourceRegistry(settings.source_registry_path)
    evidence = EvidenceStore(settings.source_registry_path)
    freshness = FreshnessStore(settings.source_registry_path)
    challenges = AccessChallengeStore(settings.source_registry_path)
    refresh = RefreshService(sources, evidence, freshness, challenges)
    research = ResearchFacade(
        sources,
        evidence,
        freshness,
        refresh,
        review_store=IntelligenceStore(settings.source_registry_path),
        require_source_approval=True,
    )
    knowledge = (
        KnowledgeBase(
            settings.knowledge_dir,
            evidence,
            max_page_chars=settings.knowledge_max_page_chars,
        )
        if settings.knowledge_write_enabled
        else None
    )
    solana = SolanaIntelligenceService(
        research,
        settings.source_registry_path,
        knowledge=knowledge,
    )
    return refresh, solana


async def _run_refresh(service: RefreshService) -> None:
    result = await service.refresh_due(settings.refresh_worker_batch_size)
    outcomes: dict[str, int] = {}
    for item in result["results"]:
        status = str(item.get("status", "unknown"))
        outcomes[status] = outcomes.get(status, 0) + 1
    logger.info("source refresh completed: checked=%d outcomes=%s", result["checked"], outcomes)


async def _run_daily(service: SolanaIntelligenceService) -> dict[str, Any]:
    result = await service.run_daily(
        max_sources_per_topic=settings.solana_daily_max_sources_per_topic
    )
    logger.info(
        "Solana intelligence cycle completed: run_id=%s status=%s topics=%d evidence=%d new=%d",
        result["run_id"],
        result["status"],
        result["topics_scanned"],
        result["evidence_count"],
        result["new_evidence_count"],
    )
    knowledge = result.get("knowledge") or {}
    if knowledge:
        logger.info(
            "knowledge base: status=%s written=%s existing=%s total=%s root=%s",
            knowledge.get("status"),
            knowledge.get("pages_written"),
            knowledge.get("pages_existing"),
            knowledge.get("total_pages"),
            knowledge.get("root"),
        )
    return result


async def _run_once(refresh: RefreshService, solana: SolanaIntelligenceService) -> None:
    await _run_refresh(refresh)
    if settings.solana_daily_enabled:
        await _run_daily(solana)


async def _run_forever(refresh: RefreshService, solana: SolanaIntelligenceService) -> None:
    next_daily_run = 0.0
    while True:
        try:
            await _run_refresh(refresh)
        except Exception as exc:  # noqa: BLE001 - keep the long-running worker alive.
            logger.error("source refresh failed: %s", type(exc).__name__)

        now = time.monotonic()
        if settings.solana_daily_enabled and now >= next_daily_run:
            retry_delay = settings.solana_daily_interval_seconds
            try:
                result = await _run_daily(solana)
                if result["status"] in {"failed", "no_evidence_found"}:
                    retry_delay = min(retry_delay, 300)
                elif result["status"] == "partial":
                    retry_delay = min(retry_delay, 3600)
            except Exception as exc:  # noqa: BLE001 - keep the long-running worker alive.
                logger.error("daily intelligence cycle failed: %s", type(exc).__name__)
                retry_delay = min(retry_delay, 300)
            next_daily_run = time.monotonic() + retry_delay

        await asyncio.sleep(min(settings.refresh_worker_interval_seconds, 60))


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Intiligence source refresh and Solana daily worker"
    )
    parser.add_argument(
        "--once", action="store_true", help="run one refresh and daily intelligence cycle"
    )
    args = parser.parse_args()
    refresh, solana = _build_services()
    try:
        if args.once:
            asyncio.run(_run_once(refresh, solana))
        else:
            asyncio.run(_run_forever(refresh, solana))
    except KeyboardInterrupt:
        logger.info("worker stopped by operator")


if __name__ == "__main__":
    main()
