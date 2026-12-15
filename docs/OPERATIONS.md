# Operations guide

## Local setup

1. Use Python 3.12 or 3.13.
2. Create a virtual environment.
3. Install the package with development extras.
4. Keep local paths, provider keys, and service secrets in `.env`. Use `.env.example` as the key list when creating that file. `.env` is the only runtime file for those values.
5. Keep secrets out of Git and out of issue/trace output.

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install -e ".[dev]"
python -m pytest -q
```

## Environment

The existing runtime reads settings with the INTILIGENCE_ prefix from `.env`. The daily worker settings include:
- INTILIGENCE_SOLANA_DAILY_ENABLED
- INTILIGENCE_SOLANA_DAILY_INTERVAL_SECONDS
- INTILIGENCE_SOLANA_DAILY_MAX_SOURCES_PER_TOPIC (1-10)
- INTILIGENCE_MAX_SEARCH_RESULTS
- INTILIGENCE_SOURCE_REGISTRY_PATH
- INTILIGENCE_KNOWLEDGE_WRITE_ENABLED
- INTILIGENCE_KNOWLEDGE_DIR
- INTILIGENCE_KNOWLEDGE_MAX_PAGE_CHARS
- INTILIGENCE_FEED_DISCOVERY_ENABLED
- INTILIGENCE_DISCOVERY_FEEDS
- INTILIGENCE_FEED_MAX_ITEMS_PER_FEED
- INTILIGENCE_FEED_MAX_ITEMS_PER_HOST
- INTILIGENCE_FEED_MAX_AGE_DAYS

Search acquisition requires an operator-configured SearXNG endpoint. The .env.example contains a placeholder for the SearXNG service secret; generate a unique secret locally and never commit it. Optional browser, distributed, and Tor dependencies are not installed by default.

Search results pass a Solana relevance gate before source registration: the title,
snippet or URL must mention a configured ecosystem term. A curated RSS/Atom
fallback (`INTILIGENCE_DISCOVERY_FEEDS`) supplies recent news, release and incident
items when the search engine is unavailable or returns query-ignoring results.
Use `INTILIGENCE_SOLANA_RELEVANCE_TERMS` to tune the term set and
`INTILIGENCE_DOMAIN_DENYLIST` to block known off-topic host suffixes. Each sweep
also tracks URLs it has already used, so later topics prefer fresh evidence, and
`INTILIGENCE_FEED_MAX_ITEMS_PER_HOST` (default 2) stops one prolific blog from
filling every topic. The purge helper removes existing sources that fail the gate:

```powershell
python scripts/purge_irrelevant_sources.py --database .data/sources.sqlite3 --dry-run
python scripts/purge_irrelevant_sources.py --database .data/sources.sqlite3 --apply
```

## Run the worker

The package exposes solana-info-worker and compatibility entry points. The worker refreshes due sources and runs the configured daily Solana sweep. Use the --once flag for a single bounded cycle:

```powershell
python -m intiligence_mcp.worker --once
```

The worker writes Markdown knowledge pages to `INTILIGENCE_KNOWLEDGE_DIR` (default
`knowledge/`). Each page records the original URL, capture timestamp, content hash
and extracted text; `knowledge/topics/` and `knowledge/README.md` are rebuilt as
indexes.

## Optional GitHub knowledge export

`.github/workflows/knowledge.yml` runs daily at 03:17 UTC (and on manual dispatch),
executes one bounded worker cycle and commits new `knowledge/` pages to `main`.
The workflow only runs after it is committed to the default branch and the
`INTILIGENCE_SEARXNG_URL` repository secret is configured; otherwise it skips
capture. An optional `INTILIGENCE_EGRESS_PROXY_URL` secret is passed through when
the operator requires an egress proxy.

This export is separate from the VPS deployment. The VPS worker writes knowledge
pages under its own `INTILIGENCE_KNOWLEDGE_DIR` (for example
`/app/.data/knowledge`) and does not push them to GitHub.

## Docker

Review compose.yaml, .env.example, network egress, volume paths and provider terms before deployment. Validate the configuration first:

```powershell
docker compose config --quiet
docker compose up -d --build
docker compose ps
docker compose logs -f solana-intelligence-worker
```

Do not deploy into another existing platform or restart shared production services without an explicit change plan and approval.

## Operations checklist

- Confirm the source registry path is persistent and backed up.
- Verify SearXNG and egress proxy health.
- Check daily run status, topic coverage, new/repeated evidence and failure counts.
- Monitor stale sources, redirect changes, extraction failures and rate limiting.
- Review newly discovered sources before trusting them.
- Rotate credentials after exposure and ensure they are not in logs.
- Test database restore before schema migrations.

## Known limits

The current worker runs bounded research and source refresh. It does not yet provide a full user-facing search UI, analyst-approved LLM synthesis, a complete entity graph, or automatic on-chain streaming. A successful worker start does not prove all providers are reachable; validate live integrations separately.
