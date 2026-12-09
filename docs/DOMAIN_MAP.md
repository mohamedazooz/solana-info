# Domain map and investigation playbooks

This is the user's navigation map: start with the question, select a domain, then follow the source types, methods, tools, and validation checks. Each domain should eventually have a dedicated guide, glossary, entity directory, query pack, and repeatable playbooks.

## 1. Protocol, runtime and governance
**Questions:** What changed in the protocol? Which client versions are affected? What is proposed, accepted, activated, or deprecated?

**Look at:** official docs, release notes, Agave/Firedancer repositories, SIMD records, validator announcements, network status, core developer discussions.

**Methods:** compare release tags and commits; track proposal lifecycle; map feature flags and activation conditions; compare client behavior across versions.

**Playbooks:** release impact review; SIMD lifecycle tracking; validator/client compatibility matrix; upgrade readiness checklist.

## 2. DeFi and liquidity
**Questions:** Where is liquidity deployed? How do lending, borrowing, perps, AMMs and stablecoins work? What are the protocol risks?

**Look at:** protocol docs, contracts/programs, risk parameters, dashboards, oracle docs, governance proposals, independent analytics.

**Methods:** normalize TVL and volume definitions; inspect pool depth and utilization; compare oracle dependencies, liquidation mechanics, admin controls and audits.

**Playbooks:** protocol due diligence; pool liquidity review; lending market risk map; stablecoin dependency analysis.

## 3. Trading and market structure
**Questions:** How is a market structured? What affects execution quality, slippage, liquidity and volatility?

**Look at:** DEX documentation, market data providers, transaction records, pool state, order routing documentation, exchange announcements.

**Methods:** define time windows; account for fees, slippage, latency, failed transactions and data coverage; avoid survivorship bias.

**Playbooks:** token market snapshot; liquidity migration review; execution-cost comparison; event-driven market study.

## 4. MEV and arbitrage research
**Questions:** How do searchers, validators, bundles, priority fees and order flow interact? What is theoretically or empirically possible?

**Look at:** Jito documentation, client source code, protocol research, public transaction data, validator configuration and independent studies.

**Methods:** reconstruct transaction ordering with slot/block context; distinguish gross from net outcomes; include fees, failed attempts, latency and competition; identify assumptions.

**Playbooks:** MEV mechanism map; bundle lifecycle walkthrough; arbitrage hypothesis validation; execution-risk checklist.

**Safety:** research findings are not profit guarantees. Never submit transactions or manage keys automatically.

## 5. Tokens and on-chain analytics
**Questions:** What is a token's mint and supply structure? Which programs and accounts interact with it? What changed in holder and liquidity distributions?

**Look at:** explorers, RPC providers, indexers, token metadata, program source, issuer disclosures and analytics dashboards.

**Methods:** identify mint/program IDs; define wallet clustering assumptions; distinguish token accounts from owners; record slot/time and provider limitations.

**Playbooks:** token due diligence; mint authority review; holder concentration analysis; program interaction map.

## 6. NFTs, gaming and consumer applications
**Questions:** Which standards and programs are used? How do compressed NFTs, marketplaces, games and consumer apps operate?

**Look at:** project docs, program repositories, marketplace docs, creator channels, ecosystem directories and on-chain records.

**Methods:** inspect metadata permanence, royalties, ownership semantics, marketplace coverage and game asset utility.

**Playbooks:** collection research; compressed NFT technical walkthrough; marketplace comparison; game economy map.

## 7. Airdrops, points and rewards
**Questions:** Is a campaign official? What are its eligibility rules, dates, exclusions, and risks?

**Look at:** official project domains, verified announcements, docs, governance, contract/program activity and campaign terms.

**Methods:** confirm official domain and account identity; preserve snapshot/deadline timestamps; distinguish confirmed criteria from speculation; flag wallet-draining signatures and impersonation.

**Playbooks:** campaign verification; eligibility checklist; points-program tracker; scam-screening workflow.

**Safety:** never connect a wallet or sign a transaction because a third-party post promises rewards.

## 8. Developer tools and application engineering
**Questions:** How do I build, test, deploy, monitor, and upgrade a Solana program or application?

**Look at:** official docs, Rust and Solana SDK references, Anchor docs, examples, GitHub repositories, changelogs, RPC/API provider documentation.

**Methods:** pin versions; reproduce examples; test locally/devnet; inspect program IDs and deployment authority; measure compute and transaction limits.

**Playbooks:** local development setup; Anchor program lifecycle; RPC integration; indexer design; deployment and upgrade review.

## 9. Validators and infrastructure
**Questions:** How do validator clients, RPC nodes, staking, scheduling, snapshots and observability work?

**Look at:** client repositories, validator docs, operator guides, status pages, RPC provider docs, public performance datasets.

**Methods:** compare client versions, hardware assumptions, vote credits, skipped slots, latency, uptime, stake concentration and data sampling.

**Playbooks:** validator due diligence; RPC provider comparison; node health review; client upgrade plan.

## 10. Security and incidents
**Questions:** What was affected? How was it exploited? Which versions/programs are vulnerable? What is fixed and what remains uncertain?

**Look at:** original advisories, audit reports, GitHub security notices, postmortems, program code, official status and remediation commits.

**Methods:** build a timeline; map affected assets/programs; separate confirmed impact from estimates; verify remediation and scope; preserve disclosure context.

**Playbooks:** incident triage; audit scope review; dependency vulnerability check; postmortem extraction; remediation verification.

## 11. Ecosystem, funding and governance
**Questions:** Who is building what? What grants and integrations exist? What decisions are being made?

**Look at:** official project sites, foundation announcements, grant programs, governance forums, proposals, repositories, event agendas.

**Methods:** verify organization identity, project status, funding source, integration evidence and proposal lifecycle.

**Playbooks:** project profile; grant tracking; ecosystem map; governance vote brief.

## 12. Research, metrics and education
**Questions:** What does a metric mean? Which datasets and studies are reliable? What is changing over time?

**Look at:** reproducible research, dashboards, papers, data APIs, technical blogs and historical datasets.

**Methods:** record units, definitions, sample periods, methodology, missingness and provider changes; compare like with like.

**Playbooks:** metric dictionary; dashboard audit; trend analysis; research reproducibility review.

## Standard investigation template

1. State the question and why it matters.
2. Define entities, time window, scope, and exclusions.
3. Identify primary sources and independent corroborating sources.
4. Choose tools and explain why they fit the question.
5. Record exact queries, endpoints, filters, versions, and assumptions.
6. Collect evidence with timestamps and provenance.
7. Check data quality, conflicts, missingness, and alternative explanations.
8. Write findings with confidence and limitations.
9. List next steps, risks, and what would falsify the conclusion.
10. Save the reusable method as a playbook.
