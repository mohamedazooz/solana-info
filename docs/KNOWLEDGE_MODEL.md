# Knowledge and evidence model

## Separate observations from conclusions

The platform should distinguish these records rather than storing everything as a generic article:

| Record | Meaning |
|---|---|
| Source | A website, repository, API, dataset, publication, or community channel |
| Source revision | A particular observed version of a source page or resource |
| Evidence | A specific excerpt, datum, event record, code change, or structured observation |
| Claim | A statement that can be supported, challenged, qualified, or superseded |
| Entity | A protocol, program, token, wallet, validator, proposal, organization, product, or incident |
| Relationship | A typed, time-aware link between entities or claims |
| Analysis | A reproducible interpretation with method, assumptions, and evidence |
| Playbook | A repeatable procedure with prerequisites, steps, checks, and risks |
| Metric | A named measurement with unit, definition, provider, and time window |
| Research run | A timestamped execution with queries, sources, statuses, and outputs |

## Provenance requirements

Every evidence record must be traceable to an original URL or authorized data endpoint. Preserve:
- source and canonical URL
- retrieval timestamp and publication/update timestamp when known
- content hash and revision identifier
- extraction method and adapter version
- relevant excerpt or structured-data path
- source tier and review state
- query/run that discovered it

Never replace provenance with a generated summary.

## Claims and contradiction handling

A claim should include subject, predicate, object/value, qualifiers, valid-time interval, observed-time interval, status, and evidence links. Status examples: proposed, supported, disputed, retracted, superseded, unknown.

When two sources disagree:
1. preserve both claims and their evidence;
2. compare publication and observation times;
3. inspect primary records and definitions;
4. record plausible reasons for divergence (different time windows, units, methodology, or incentives);
5. avoid selecting a winner unless the evidence supports it.

## Entity resolution

Use stable identifiers when available: program IDs, mint addresses, proposal IDs, repository URLs, validator identities, and canonical project domains. Names and tickers are not unique. A ticker match alone must never merge token entities. Wallet labels and ownership attributions need evidence and uncertainty.

## Time-aware knowledge

Track both:
- **valid time:** when the fact or event applies in the world;
- **transaction/observation time:** when the platform learned or stored it.

This allows historical questions such as “what did we know before this incident?” and “when did this metric change?”

## Deduplication vs corroboration

Deduplication prevents the same content from flooding the feed. Corroboration measures whether independent sources support the same claim. Keep multiple source records even when their text is near-identical; identify syndication/copying relationships instead of treating copied pages as independent confirmation.

## Suggested future graph edges

`mentions`, `created_by`, `governed_by`, `deployed_on`, `uses_program`, `integrates_with`, `audited_by`, `affected_by`, `proposes_change_to`, `supersedes`, `corroborates`, `contradicts`, `measured_by`, `derived_from`.

## Storage and privacy

Public research data can still contain personal information. Minimize collection, avoid unnecessary wallet-to-person attribution, respect deletion/retention requirements, and keep credentials outside the knowledge store.
