# Operations guide

## Local setup

1. Use Python 3.12 or 3.13.
2. Create a virtual environment.
3. Install the package with development extras.
4. Copy .env.example to a local .env only if configuring services that require it.
5. Keep secrets out of Git and out of issue/trace output.

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install -e ".[dev]"
python -m pytest -q
```

## Environment

The existing runtime reads settings with the INTILIGENCE_ prefix. The daily worker settings include:
- INTILIGENCE_SOLANA_DAILY_ENABLED
- INTILIGENCE_SOLANA_DAILY_INTERVAL_SECONDS
- INTILIGENCE_SOLANA_DAILY_MAX_SOURCES_PER_TOPIC
- INTILIGENCE_SOURCE_REGISTRY_PATH

Search acquisition requires an operator-configured SearXNG endpoint. The .env.example contains a placeholder for the SearXNG service secret; generate a unique secret locally and never commit it. Optional browser, distributed, and Tor dependencies are not installed by default.

## Run the worker

The package exposes solana-info-worker and compatibility entry points. The worker refreshes due sources and runs the configured daily Solana sweep. Use the --once flag for a single bounded cycle:

```powershell
python -m intiligence_mcp.worker --once
```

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
