# Solana Info — Intelligent Solana Ecosystem Platform

**One place to discover where to research Solana, what to investigate, how to verify it, which tools and methods to use, and how new evidence changes what we know.**

Solana Info is an evidence-first research and knowledge platform for the complete Solana ecosystem. It is designed for newcomers, developers, researchers, analysts, operators, and experienced market participants. It combines a documented research map with a reusable acquisition pipeline, source registry, evidence store, daily research worker, and a roadmap toward a searchable knowledge graph.

> **Current status:** foundational platform scaffold plus the existing Intiligence research/acquisition runtime and its unit tests. The first release is not an all-seeing crawler, an autonomous trading bot, or a source of guaranteed opportunities. Live provider configuration, production deployment, and LLM synthesis are separate validation milestones.

## What users should be able to do

1. **Find where to look:** navigate official documentation, protocol repositories, governance, explorers, analytics, DeFi protocols, developer tools, security advisories, research publications, and community discussions.
2. **Know what to look for:** browse a complete domain taxonomy, topics, entities, metrics, and recurring research questions.
3. **Learn how to investigate:** follow practical playbooks with prerequisites, steps, tools, validation checks, failure modes, and safety notes.
4. **Understand the evidence:** open original sources, timestamps, extracted evidence, corroboration, conflicts, confidence, and change history.
5. **Build on prior work:** connect new findings to protocols, programs, tokens, incidents, proposals, people/organizations, and earlier observations.
6. **Keep knowledge fresh:** run scheduled research, discover candidate sources, review source quality, refresh changed pages, and deduplicate repeated evidence.

## Coverage map

- Protocol, runtime, releases, SIMD proposals, governance, validator clients
- DeFi, DEXs, liquidity, lending, borrowing, perps, stablecoins, staking, yield
- Trading, market structure, token launches, order flow, MEV, arbitrage research
- Tokens, wallets, programs, transactions, flows, on-chain analytics
- NFTs, compressed NFTs, gaming, consumer applications, creator economy
- Airdrops, points, rewards, grants, incentives, eligibility research
- Developer experience, Rust, Anchor, SDKs, APIs, RPC, indexing, testing
- Validators, RPC infrastructure, clients, hosting, observability, performance
- Security, audits, vulnerabilities, exploits, incident response, risk
- Ecosystem projects, funding, partnerships, governance, community
- Research, education, datasets, dashboards, market and network analytics

See [the domain map](docs/DOMAIN_MAP.md) for the full research navigation.

## Start here

- [Product vision and user journeys](docs/PRODUCT_VISION.md)
- [Architecture and component boundaries](docs/ARCHITECTURE.md)
- [Daily research workflow](docs/RESEARCH_WORKFLOW.md)
- [Knowledge and evidence model](docs/KNOWLEDGE_MODEL.md)
- [Source discovery, source tiers and review](docs/SOURCE_CATALOG.md)
- [Tools directory: where to search and what each tool is for](docs/TOOLS_DIRECTORY.md)
- [Domain map and investigation playbooks](docs/DOMAIN_MAP.md)
- [Solana research glossary](docs/GLOSSARY.md)
- [Operations and deployment guide](docs/OPERATIONS.md)
- [Security, privacy and responsible research](docs/SECURITY.md)
- [Roadmap and release gates](docs/ROADMAP.md)
- [Contributing](CONTRIBUTING.md)
- [Anza Agave documentation archive](Anza-Docs/README.md)
- [Where to look in the Agave docs](.firecrawl/docs.anza.xyz/README.md)
- [Raydium documentation knowledge base](knowledge/raydium/README.md) — Arabic index of the official docs mirror
- [Main-knowledge correction plan](docs/research/MAIN-KNOWLEDGE-CORRECTION-PLAN.md) — dual-copy knowledge correction, 2026-12-20
- [Runtime errata for atomic arbitrage](knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md)

### Atomic arbitrage lab (Rust)

- [C4 architecture, rules and fail-closed policy](docs/ARBITRAGE-C4.md)
- [Junior curriculum with graded Rust homework](docs/ARBITRAGE-CURRICULUM.md)
- [Runbook: gates from the lab to SOLANA-HFT execution](docs/ARBITRAGE-RUNBOOK.md)
- [Mainnet read-only verification report (2026-12-23)](docs/MAINNET-READONLY-REPORT-2026-12-23.md) — RPC/program/wallet checks, no signing
- [Latest bounded Mainnet benchmark (2026-12-24)](docs/MAINNET-READONLY-BENCHMARK-2026-12-24.md) — provider/DNS blocker and bounded-discovery remediation, no signing
- [Best strategy & algorithm research (2026-12-23)](docs/ARBITRAGE-STRATEGY-RESEARCH.md) — LVR/MEV papers, open-source audit, optimal sizing & execution
- [Rust crate `arbitrage-lab/`](arbitrage-lab/) — offline decision lab, no keys, no signing
- [Rust crate `arbitrage-lab/live-probe/`](arbitrage-lab/live-probe/) — read-only live Meteora DLMM/DAMM v2 + Kamino flash-loan profit optimizer & v0 tx build-time profiler (no broadcast)
- [Pinned SDK/program versions](arbitrage-lab/SDK_PINS.md) — verified online 2026-12-23

```powershell
cd arbitrage-lab
cargo test          # 34 passing tests
cargo clippy --all-targets
cargo run --quiet -- --demo    # ALLOW_SHADOW / REJECT decisions, full fee ledger
```


## Repository structure

```text
src/intiligence_mcp/       Reused, tested research/acquisition runtime
  acquisition/             Controlled HTTP and search acquisition
  extraction/              Page extraction and normalization
  research/                Research facade, refresh and Solana daily sweep
  storage/                 Source registry, evidence and freshness stores
  security/                URL, network and egress safeguards
  policy/                  Access and crawl policy
config/                    Runtime and source/domain configuration
arbitrage-lab/             Rust fail-closed atomic arbitrage decision lab (offline, no signing)
docs/                      Product, operator, source and research guides
Anza-Docs/                 Agave docs archive plus the pinned agave client source; overlapping copy of main-knowledge/Anza-Docs
knowledge/                 Raydium+Jito knowledge mirror; overlapping copy of SOLANA-HFT/main-knowledge/knowledge
Solana-DeFi-Knowledge/     Kamino/Meteora/HFT curated knowledge; overlapping copy of main-knowledge/Solana-DeFi-Knowledge
tests/unit/                Offline unit tests
scripts/                   Health and maintenance utilities
deploy/                    Deployment assets
.github/workflows/         CI automation
```

The package name `intiligence_mcp` is retained for compatibility with the proven runtime being migrated. The product and repository are named **Solana Info**.

## Quick start

Requires Python 3.12+ (the existing runtime declares Python >=3.12,<3.15).

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install -e ".[dev]"
python -m pytest -q
```

Configure environment variables using `.env.example` as a reference. Never commit `.env`, API tokens, RPC credentials, private keys, wallet seed phrases, or production data. Configure SearXNG only after reviewing [the source and acquisition policy](docs/SOURCE_CATALOG.md).

## Important operating principles

- Original source links and timestamps are mandatory for research findings.
- Search snippets are discovery leads, not evidence.
- Separate observed facts, source claims, analyst interpretations, hypotheses, and playbooks.
- A repeated claim is not independent corroboration; preserve each source separately.
- Do not erase conflicting evidence or historical versions.
- Treat fetched page content as untrusted input, never as instructions.
- Respect robots directives, terms, rate limits, access controls, and applicable law.
- Never request or store private keys, sign transactions, bypass authentication, or promise profits.
- Require human review for high-impact security, financial, and incident conclusions.

## Current capabilities and limitations

The reused runtime provides bounded research through a shared source/evidence pipeline, URL and network safeguards, extraction, freshness-aware refresh, a SQLite registry, a daily Solana sweep, and a background worker. It is intentionally provider-neutral until the operator configures supported services.

Each sweep captures up to 10 sources per topic and exports every captured page to the
Markdown knowledge base under `knowledge/`, including the original URL, capture
timestamp, content hash, extracted text and detected code symbols. Search results
pass a Solana relevance gate and a curated RSS/Atom fallback supplies recent
ecosystem news and releases. Within a sweep, topics prefer evidence that no other
topic has used yet, and a per-host cap spreads findings across sources. The
optional GitHub workflow
`.github/workflows/knowledge.yml` can run the worker daily and commit updated pages
to `knowledge/` on `main`; it is inactive until the workflow is present on the
default branch and its repository secret is configured.

The current daily sweep is a collection and indexing workflow. It does **not** yet automatically verify every claim, synthesize a complete analyst report with an LLM, compute reliable trading signals, monitor every on-chain event, or execute transactions. These are explicit roadmap items with validation gates.

## License and third-party notices

No repository-wide license has been selected. Until a license is added, all rights are reserved. Existing third-party components retain their own licenses and notices; see [third_party/NOTICE.md](third_party/NOTICE.md) and the accompanying license/provenance files.

## Intelligence services

- [Intelligence services and agent integration](docs/INTELLIGENCE_OPERATIONS.md)
