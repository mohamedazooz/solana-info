# Research workflow

## Daily cycle

1. **Plan:** load active domains, due sources, new source candidates, and operator-defined priorities.
2. **Discover:** search the web and approved indexes for new pages, repositories, proposals, releases, incident reports, datasets, and discussions.
3. **Classify:** infer topic, entity, source type, language, publication date, and likely relevance.
4. **Review source:** compare against canonical URL/domain identity, source tier, policy, robots/access requirements, and existing registry state.
5. **Acquire:** fetch only allowed public content using bounded adapters and host-level pacing.
6. **Extract:** normalize text, metadata, timestamps, tables and code references while retaining source locators.
7. **Deduplicate:** compare canonical URL, normalized content hash, evidence identity, and semantic similarity candidates. Similarity is a review hint, not an automatic deletion rule.
8. **Record:** store new evidence and link repeated observations to prior evidence; preserve independent sources.
9. **Analyze:** identify what changed, what is corroborated, what conflicts, affected entities, possible implications, and open questions.
10. **Publish:** create domain digests and searchable records with evidence links and confidence labels.
11. **Learn:** record source quality, missed topics, false positives, failures, and new queries for the next cycle.

## Research result schema

Every finding should carry:
- stable finding/evidence ID
- title and concise neutral summary
- domain/topic and relevant entities
- original URL and canonical URL
- source ID and source tier
- publication time (if available), first seen, last seen, capture time
- content hash and revision/snapshot reference
- evidence excerpt or structured data locator
- classification: fact, source claim, analysis, hypothesis, opinion, or lead
- confidence and confidence rationale
- corroborating and conflicting evidence references
- method, query, filters, and time window
- review state and reviewer (when applicable)

## Source discovery lifecycle

`candidate -> classified -> policy_checked -> reviewed -> active -> monitored`

Alternative outcomes: `rejected`, `quarantined`, `stale`, `blocked`, `retired`.

New sources should not silently become trusted. Apply a low request budget until the source has passed identity, relevance, quality, and policy checks. Re-check ownership, redirects, robots rules, terms, and content quality over time.

## Deduplication policy

- Canonicalize URL carefully; preserve meaningful query parameters and never merge different entities based on URL shape alone.
- Exact content hashes detect identical content.
- Evidence IDs provide stable references for the existing pipeline.
- Near-duplicate detection should propose clusters for review, especially when pages have different timestamps or authors.
- Keep separate records for independent reporting of the same event.
- Store first seen, last seen, source revision, and run membership.

## Analysis and confidence

Do not collapse confidence into a single unexplained score. Show evidence quality, source independence, recency, corroboration, and unresolved conflicts separately. A primary source can still be incomplete or self-interested. A high number of copied articles is not strong corroboration.

## Daily output

A useful digest contains:
- executive overview of material changes
- new and updated findings by domain
- important protocol/governance changes
- incidents and security advisories
- new projects, tools, APIs, datasets, and sources
- on-chain/market observations with time windows and provider limitations
- airdrop/reward leads marked unverified until official criteria are found
- contradictions, low-confidence items, and follow-up research tasks
- links to the original evidence

## Current behavior

The carried-over worker currently runs the existing bounded Solana topic sweep and refreshes due registered sources. The full source-discovery review queue, analyst synthesis, entity graph, and digest publishing are target capabilities; they must not be described as live until implemented and tested.

## Markdown knowledge export

Each sweep captures up to 10 sources per topic and writes a Markdown page per
captured page under `knowledge/sources/`, plus topic indexes under
`knowledge/topics/` and a root `knowledge/README.md` index. Pages include the
original URL, source/evidence IDs, capture timestamps, content hash, extracted
text and a heuristic list of detected code symbols (for example Rust `fn`
signatures and TypeScript functions) so protocol docs and SDK repositories such
as Meteora's documentation and GitHub sources can be reviewed from the repository.
