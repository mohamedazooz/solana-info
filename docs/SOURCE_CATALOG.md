# Source catalog and source quality

## Where to research

Use source types as a navigation system. The following are starting points, not an assertion that every source is always correct or currently available.

| Source family | Best for | Verification approach |
|---|---|---|
| Official Solana documentation and announcements | protocol behavior, releases, developer guidance | compare docs with release notes, code and proposals |
| Core client and ecosystem GitHub repositories | implementation, issues, commits, releases | pin commit/tag and inspect code/tests |
| SIMD and governance records | proposed and accepted protocol changes | inspect proposal status, discussion, vote and implementation |
| Network status and validator sources | outages, performance and client health | compare multiple independent telemetry sources |
| Explorers and indexed on-chain data | transactions, accounts, programs, token activity | verify slot, commitment, provider, query and data coverage |
| Protocol documentation and dashboards | DeFi markets, TVL, liquidity, rates, risk parameters | inspect methodology, contracts and time windows |
| Security firms and audit reports | vulnerabilities, audits and incident analysis | identify scope, date, version, remediation and disclosure status |
| Research papers and technical blogs | mechanisms, measurements and design trade-offs | check methods, data, authorship and reproducibility |
| Community forums and social channels | early leads, user reports, discussion and sentiment | treat as leads; seek primary evidence |
| Grants, accelerator and ecosystem directories | project discovery and ecosystem activity | verify project identity and current status |

## Seed sources

Start with official sources and repositories, then add domain-specific providers through review. Candidate URLs should be checked for current ownership, terms, robots policy, redirects, and availability before activation.

- Solana home and announcements: https://solana.com/
- Solana documentation: https://solana.com/docs
- Solana developer resources: https://solana.com/developers
- Solana GitHub organization: https://github.com/solana-labs
- Anza GitHub organization: https://github.com/anza-xyz
- Solana improvement documents: https://github.com/solana-foundation/solana-improvement-documents
- Solana network status: https://status.solana.com/
- Jito documentation and code: https://www.jito.wtf/ and https://github.com/jito-foundation
- Anchor framework: https://www.anchor-lang.com/ and https://github.com/coral-xyz/anchor

These are initial discovery seeds only. The active registry is the operational source of truth.

## Source tiers

- **Tier 1 — primary:** official protocol docs, source code, governance records, first-party APIs, signed announcements, original audit/postmortem.
- **Tier 2 — specialist:** established analytics providers, recognized security researchers, reputable technical research, independent data services.
- **Tier 3 — community:** forums, social posts, newsletters, community dashboards, project discussions.
- **Tier 4 — unverified lead:** anonymous claims, copied content, promotional posts, unknown dashboards, scraped aggregators.

Tier describes provenance, not automatic truth. Primary sources may be incomplete or promotional; specialist sources can have methodology gaps; community leads can reveal issues early but require corroboration.

## Admission checklist

Before activating a source, record:
- canonical domain and publisher/owner
- source family and domain coverage
- primary/secondary/community classification
- access method (public HTML, official API, Git, RSS, etc.)
- terms, robots policy, rate limits, attribution and licensing constraints
- update cadence and expected freshness
- content quality, language, duplicate rate, timestamp reliability
- security posture and redirect behavior
- confidence/review state, owner, and next review date

## Discovery and monitoring

Search results and social links are candidates, not trusted sources. Deduplicate candidates by canonical domain and URL, verify the publisher, and place unknown sources in a review queue. Track HTTP failures, content drift, redirects, stale pages, empty extraction, and policy changes. Quarantine suspicious or compromised sources.

## Acquisition policy

- Prefer official APIs, feeds, Git endpoints, and documented export interfaces.
- Respect robots.txt, terms, rate limits, and access restrictions.
- Do not bypass login walls, paywalls, CAPTCHAs, or anti-bot controls.
- Do not scrape private groups or private user data.
- Apply timeouts, response-size caps, safe URL parsing, DNS/IP checks, redirect validation, and per-host pacing.
- Preserve attribution and license metadata for reuse.
