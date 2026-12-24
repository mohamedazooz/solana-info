# Architecture

## Design

Use one research runtime and one canonical evidence pipeline. Domain modules describe *what* to investigate; acquisition adapters describe *how* to collect it; the knowledge layer records *what was observed and how it is connected*. Avoid separate crawlers and databases for each domain.

```text
User / Scheduler / MCP
        |
Research Planner and Domain Taxonomy
        |
Source Discovery ---- Source Registry / Review State
        |
Acquisition Adapters (search, HTTP, APIs, browser when approved)
        |
Policy + URL/DNS/Egress Guards
        |
Extraction -> Normalization -> Evidence Identity
        |
Evidence Store + Freshness + Run History
        |
Deduplication -> Entity Resolution -> Relationships
        |
Analysis / Reports / Alerts / Search UI
```

## Current implementation

The migrated `src/intiligence_mcp` package is the working base. It includes the research facade, search and acquisition adapters, source registry, evidence storage, freshness/refresh services, security controls, MCP server, and daily Solana intelligence service. The existing unit suite is carried over as a regression baseline.

The daily service delegates topics to the shared `ResearchFacade`; it does not implement a second crawler. The worker refreshes registered sources and schedules a bounded Solana research sweep. Both use the configured source registry database.

## Target logical modules

- **domain_catalog:** taxonomy, entities, recurring questions, playbook metadata.
- **source_discovery:** candidate discovery, source classification, duplicate detection, review queue.
- **source_registry:** canonical URL/domain identity, ownership, tier, policy, cadence, status.
- **acquisition:** search, HTTP, official APIs, Git repositories, approved browser workflows.
- **extraction:** clean text, metadata, structured tables, code, timestamps, language.
- **evidence:** provenance, content hashes, snapshots/revisions, claim references.
- **knowledge:** entity resolution, relationships, temporal facts, contradiction graph.
- **analysis:** topic-specific methods, metrics, impact and uncertainty analysis.
- **delivery:** UI/API/MCP, alerts, daily digests, export and audit logs.

## Data flow and contracts

1. A research request is mapped to one or more domain topics and query plans.
2. Search returns candidate URLs only; candidate ranking never establishes truth.
3. URLs pass policy, scheme, DNS, private-network and redirect checks.
4. Acquisition returns content plus request metadata and source provenance.
5. Extraction produces normalized text and structured metadata.
6. Evidence identity is computed from stable source/content identifiers; repeated observations update last-seen metadata without deleting source history.
7. Entity and claim candidates are linked to evidence; uncertain matches remain unresolved.
8. Analysis output stores method, inputs, time window, assumptions, and evidence references.
9. Reports expose both the conclusion and the route back to primary evidence.

## Knowledge copies

This repository stores overlapping knowledge copies of `SOLANA-HFT/main-knowledge`: `knowledge/`, `Anza-Docs/pages`, and `Solana-DeFi-Knowledge/`. The named canonical tree remains `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge` and is not inside solana-info. Dual-copy correction notes live in `docs/research/MAIN-KNOWLEDGE-CORRECTION-PLAN.md`. Unique files are not copied across trees.

## Storage evolution

SQLite is appropriate for the current single-node baseline and tests. Keep repositories behind storage interfaces so a later move to PostgreSQL, object storage, and a search/vector index does not leak into domain logic. Raw snapshots should have retention controls and content hashes; large binary assets should not be placed directly in relational rows.

## Reliability

- Per-topic failure isolation; one failing source must not cancel the whole run.
- Bounded concurrency, request timeouts, response-size limits, retries with backoff, and per-host pacing.
- Idempotent run operations and unique evidence keys.
- Explicit statuses: completed, partial, failed, and no evidence.
- Structured logs with run IDs and source IDs; no credentials or private data in logs.
- Health checks and operational metrics for queue depth, staleness, source failures, and dedup rates.

## Extension rule

Add a new domain by extending taxonomy and playbooks, not by copying the crawler. Add a new source provider through an adapter and policy review, not through domain-specific HTTP code.
