# Coverage and Evidence Ledger

**Repository snapshot reviewed:** `main`, tree SHA `9226d41e98b15421129184dc7956f48fd50c42dd` (2026-12-20).

## Verified repository facts

- The repository is `mohamedazooz/solana-info`; default branch is `main`.
- The recursive Git tree returned 988 tracked blobs at the reviewed snapshot.
- `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/` contains the existing function catalog, quote math, atomic fee ledger, Kamino/DLMM design, instruction contracts, integration audits, RPC reviews and test plans.
- The function catalog itself says it is a synthesis of captured documentation and explicitly distinguishes official-documented, derived, engineering and unverified-integer items.
- The current coverage ledger reports 553 discovered documentation URLs across Kamino and Meteora roots (334 Kamino, 134 Meteora Developer Guides, 85 Meteora Core Products). It explicitly says these mapped URL sets may overlap and are not a deduplicated unique count.
- The same ledger reports 46 confirmed official documentation captures: 11 Kamino and 35 Meteora. It explicitly states that a mapped URL is not a captured page.
- The coverage ledger lists additional pending Kamino and Meteora documentation/source gaps. Therefore the repository does not establish that every official page has been scraped.

## Important distinctions

| Term | Meaning | What it does not prove |
|---|---|---|
| Mapped URL | URL discovered by a crawler/map | Page content captured |
| Captured page | Content stored as a repository file | Current page freshness or complete source coverage |
| IDL captured | Interface schema stored | Deployed program matches it without provenance check |
| Source pinned | Specific upstream revision recorded | Deployment binary is identical |
| Quote tested | Quote checked against fixtures or reference | Live execution matches under all states |
| Simulation passed | One transaction simulated successfully | Mainnet landing or profitability |
| Devnet execution | A transaction landed on Devnet | Mainnet economics or repeatability |
| Mainnet canary | Bounded observation/run | Production readiness or positive expected value |

## Known validation boundaries in existing records

- The coverage ledger records IDL parsing and selected Devnet read-only account checks.
- It records no signed Devnet transaction or quote-vs-execution test for DLMM Pro at the time of that ledger.
- The next-steps document records a historical Devnet Kamino → DLMM transaction and clearly limits what it proves.
- The same next-steps document records a bounded mainnet canary with no signed transaction and zero candidates above the configured minimum profit in the observed window; the stream ended without reconnect before the runtime cap.
- These are dated repository records, not claims about a new run performed by this PR.

## Scraping completeness

**Do not describe the Kamino/Meteora scrape as complete.** The coverage file explicitly labels 553 URLs as mapped with full scrape pending and separately lists only 46 captured official documentation pages. The true unique URL denominator is not established because the mapped roots may overlap. Additional pages and source/API surfaces are explicitly pending.

A complete scrape claim would require:
1. export of the deduplicated discovered URL manifest;
2. a terminal status for every URL (captured, excluded with reason, failed after retries, redirected, duplicate);
3. persisted page content and source URL metadata for every captured URL;
4. reproducible crawl timestamp, version and script/config;
5. reconciliation of the manifest against the crawler output and repository files.

## Evidence classification

Use these labels in future additions:
- `OFFICIAL_DOCUMENTED`: captured official docs state the behavior/formula.
- `SOURCE_CODE_VERIFIED`: behavior confirmed in a pinned official source snapshot.
- `DERIVED_FORMULA`: arithmetic composed from documented rules.
- `ENGINEERING_RECOMMENDATION`: proposed system design, not protocol behavior.
- `VERSION_SENSITIVE`: must be checked against deployed code and pinned release.
- `UNVERIFIED`: insufficient evidence; do not use as a production assumption.

## Follow-up work

1. Inventory all actual source-capture and scraping scripts and their manifests.
2. Reconcile each script's output against the coverage ledger; report successes, failures, retries and duplicates.
3. Trace each function catalog entry to its exact source file and upstream revision.
4. Add raw test vectors for fee modes, rounding, token extensions and bin/tick boundaries.
5. Differential-test each adapter against the exact pinned SDK/program.
6. Update this ledger only when new files and evidence exist.
