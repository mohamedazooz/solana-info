# Phases 1–3 implementation notes

This branch implements the first bounded slices of the Solana Info roadmap. It does not mark any phase release-complete.

## Phase 1 — Complete research navigation

- Added `config/domain_catalog.json` as the machine-readable taxonomy for 12 Solana research domains.
- Each domain has a stable ID, exact aliases, entity types, source families, query packs and playbook references.
- Added a standard-library loader that rejects duplicate IDs/aliases and malformed entries.
- Exposed `research_list_domains` as a read-only MCP tool.
- Existing `SOURCE_CATALOG.md`, `TOOLS_DIRECTORY.md` and `DOMAIN_MAP.md` remain the human navigation layer.

Still open: complete beginner-to-advanced guides and richer guided templates for every domain.

## Phase 2 — Source discovery and operational reliability

- The existing scheduled research sweep remains the discovery mechanism; no second crawler was introduced.
- The canonical `ResearchFacade` now puts previously unknown URLs into the source-review queue before calling `SourceRegistry.add` or `RefreshService.refresh_source`.
- The MCP server and scheduled worker both enforce the gate.
- A source is fetchable only after an operator approves it; the approval action registers it in the source registry. Pending, rejected and needs-review candidates are not fetched.
- Existing registered sources continue through the current freshness and robots-policy controls.
- Daily reports include per-topic review-queue counts/items and no longer create review records after content has already been fetched.

Still open: quarantine/rate-limit/retire lifecycle operations, full source health and content-drift monitoring, provider adapter coverage, metrics/alerts/dashboard and deployment SLOs.

## Phase 3 — Knowledge graph and analyst workflow

- Entity upsert accepts a stable external identity namespace/value pair. For example, two Solana tokens with the same ticker can remain distinct by mint address.
- Existing name-based IDs remain compatible for records without an external identity.
- Existing claim ledger supports evidence relations (`supports`, `contradicts`, `qualifies`) and append-only review history.

Still open: alias resolution with explicit uncertainty, valid-time intervals and supersession history, non-destructive near-duplicate clustering, reproducible notebooks/domain calculations, and broader correction workflow.

## Safety and validation

- Research remains read-only; no wallet signing or transaction execution was added.
- Retrieved source text remains untrusted data.
- The source-review gate is enforced in the MCP-facing research service and daily worker, not merely documented.
- CI must pass on this branch before merge. No claim of phase completion should be made from code changes alone.
