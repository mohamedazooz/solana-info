# Roadmap

Roadmap items are gated by evidence of correctness, not just feature completion. Phase 1–3 are still partial: checked items describe implemented slices, not release completion.

## Phase 0 — Repository foundation (in progress)
- [x] Establish the new Solana Info repository.
- [x] Reuse the existing tested research/acquisition runtime rather than rebuilding a second crawler.
- [x] Carry over the unit tests, safe configuration example, deployment assets and operational scripts.
- [x] Document product scope, architecture, source governance, domain navigation and evidence rules.
- [ ] Run the full test suite in the new checkout and fix migration issues.
- [ ] Add CI and establish a green default branch.

## Phase 1 — Complete research navigation
- [x] Machine-readable domain/topic catalog with aliases, query packs and entity types (`config/domain_catalog.json`, validated loader and MCP discovery tool).
- [x] Curated source directory with source tier, coverage, method, access policy and review date (`docs/SOURCE_CATALOG.md`).
- [ ] Beginner-to-advanced guides, glossary and practical playbooks per domain.
- [x] User-facing “where to search” directory and guided research templates (`docs/TOOLS_DIRECTORY.md`, `docs/DOMAIN_MAP.md`, standard investigation template).

## Phase 2 — Source discovery and operational reliability
- [x] Candidate source discovery on each scheduled cycle (bounded search/feed sweep).
- [x] Source review queue: approve/reject/needs-review with reviewer rationale; first acquisition is blocked until approval. Quarantine/rate-limit/retire lifecycle actions remain open.
- [ ] Source health, freshness, content drift, robots and policy monitoring.
- [ ] Better provider adapters for official APIs, GitHub, RSS and structured datasets.
- [ ] Metrics, structured logs, alerting, retries and operational dashboards.

## Phase 3 — Knowledge graph and analyst workflow
- [ ] Entity resolution with stable IDs and uncertainty. Deterministic external identity keys are implemented; alias resolution and uncertainty scoring remain open.
- [ ] Claims, evidence links, contradiction handling and append-only review history are implemented in `storage/claims.py`; valid-time intervals and supersession history remain open.
- [ ] Near-duplicate clustering without destroying independent sources.
- [ ] Reproducible analyst notebooks and domain-specific calculations.
- [ ] Human review and correction workflow.

## Phase 4 — Intelligence products and user experience
- [ ] Searchable web UI and API.
- [ ] Project, token, program, wallet, validator, proposal and incident pages.
- [ ] Daily/weekly digests with change detection and evidence citations.
- [ ] Alerts by topic/entity/source and user-defined research watchlists.
- [ ] LLM synthesis with strict citation checks, prompt-injection isolation and evaluation sets.

## Phase 5 — Scale and specialization
- [ ] PostgreSQL/object storage and dedicated search index when SQLite limits are measured.
- [ ] Optional vector retrieval for semantic discovery, always grounded in evidence.
- [ ] On-chain data integrations with provider coverage and cost controls.
- [ ] Domain-specific analytics and reproducible strategy research.

## Release gates

- No production claim without tests and observable evidence.
- No new source is trusted by default.
- No automated analysis is published without provenance and uncertainty.
- No high-impact action is executed by the research system.
- Backups, restore tests, secrets handling, access control and rate limits are required before production.
