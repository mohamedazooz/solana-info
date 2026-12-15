# Intelligence services and agent integration

## Capabilities added

- **Knowledge graph:** typed entities (projects, protocols, wallets, tokens, people, organizations, validators) and typed relationships. Relations can cite an existing evidence ID and carry a confidence value and rationale. The first iteration exposes graph curation/search tools; automated entity resolution and relationship extraction are follow-on work.
- **Evidence-grounded reports:** reports accept 1-20 existing evidence IDs, persist their provenance, and never silently fetch unrelated material. With no model configuration the system writes an explicit evidence inventory. An optional OpenAI-compatible Chat Completions endpoint enables generated analysis; the prompt treats source text as untrusted and requires inline evidence IDs.
- **Source review queue:** the daily Solana sweep now proposes discovered URLs to a deduplicated review queue. Approval/rejection/needs-review decisions require an operator identity and rationale and are recorded as events. Approval idempotently ensures the candidate is registered for scheduled refresh. Important boundary: the current research fa?ade can register and acquire a URL during its initial discovery before the daily sweep records that URL in the review queue. The queue is therefore an auditable governance workflow, not yet a hard pre-fetch gate. Existing discovery/fetch behavior remains subject to URL, DNS, robots, and acquisition policies.
- **MCP interface:** the capabilities are exposed as MCP tools, so an MCP-capable agent can use them without a bespoke integration.

## New MCP tools

| Tool | Purpose |
|---|---|
| `intelligence_upsert_entity` | Create/update a graph node |
| `intelligence_add_relation` | Add an evidence-linked graph edge |
| `intelligence_search_graph` | Search nodes and connected edges |
| `intelligence_propose_source` | Add a candidate to review |
| `intelligence_list_sources` | List source review queue |
| `intelligence_review_source` | Approve/reject/flag with an audit rationale |
| `intelligence_generate_report` | Generate and persist a report from evidence IDs |
| `intelligence_get_report` | Retrieve a persisted report |

The existing `research_*` tools remain available for search, acquisition, evidence, claims, and daily Solana sweeps.

## Configure paths, keys, and report synthesis

Local paths and keys live in `.env`. `.env.example` lists the same keys with empty or placeholder values. Do not copy secrets into Git, source, MCP arguments, or a second config file.

The report endpoint must be an OpenAI-compatible Chat Completions API. If endpoint, key, or model is missing, report generation writes a clearly labeled evidence inventory.

Cursor reads `.cursor/mcp.json`, which only names the virtualenv interpreter and sets `envFile` to `.env`. `.cursor/permissions.json` allowlists `intiligence:*` so those tools can run without a separate approval prompt when Agent run mode is Auto-review, Allowlist, or Run Everything. Cursor does not accept the allowlist inside `mcp.json` or `.env`.

Docker Compose keeps reading `SEARXNG_SECRET`, `TELEGRAM_BOT_TOKEN`, and `TELEGRAM_ALLOWED_USER_IDS` from `.env`. Container paths, the internal SearXNG URL, the egress proxy, and Redis stay in the compose files because those values are not valid for the host process.

## Connect from Cursor

1. From the repository root, create the virtual environment and install the package if it is not already installed:

   ```powershell
   py -3.13 -m venv .venv
   .\.venv\Scripts\python.exe -m pip install -e ".[dev]"
   ```

2. Copy `.env.example` to `.env` when `.env` does not exist, then set the local absolute paths and any secrets in `.env`.
3. Reload MCP servers. Cursor starts `python -m intiligence_mcp.server` from `.cursor/mcp.json` and loads `.env`.
4. Confirm the agent lists the `research_*` and `intelligence_*` tools.
5. Ask the agent to run `research_solana_intelligence`, review pending sources with `intelligence_list_sources`, and approve a candidate with `intelligence_review_source` only after checking the official site, ownership, relevance, and robots/access policy.
6. Use `intelligence_upsert_entity` and `intelligence_add_relation` to curate graph nodes and edges. Use `intelligence_generate_report` with evidence IDs returned by research tools, then retrieve it with `intelligence_get_report`.

Other MCP clients can launch the same module. Point them at `.env` rather than duplicating paths and keys in the client config.

## Daily worker and production readiness

The worker entry point remains `solana-info-worker`. Run it only after configuring a reachable SearXNG/search provider, durable writable storage, a stable operator reviewer identity, outbound egress controls, backups, and monitoring. The daily sweep is not enabled as a hosted production service by this pull request. Do not run multiple workers against an unshared local SQLite file. For multi-instance production, use a managed database/queue design and shared rate-limit/robots coordination before scaling.

## Current boundaries

- No browser dashboard UI or automatic source-quality scoring is included; the source-review and graph/report functions are exposed as MCP tools for an agent or future dashboard backend. A future hard pre-fetch approval gate must be implemented in ResearchFacade before describing candidate approval as a crawl gate.
- Graph nodes/edges are currently curated through MCP calls. Automatic entity extraction, wallet attribution, alias resolution, and confidence calibration need a separately validated enrichment pipeline.
- LLM reports are optional and require operator-supplied endpoint/model credentials. They are evidence-grounded drafts, not independent verification or financial advice.
- Production deployment, live daily collection, alert delivery, and operational SLOs still require environment-specific setup and an explicit rollout.
