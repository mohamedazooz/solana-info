"""Stdlib-only harness audit for this workspace.

Checks (names/paths only, never secret values):
1. The principal-rule pointer skill dir exists or is reported missing.
2. The MCP envFile (if present on disk) has no duplicate keys and no
   LIVE/MAINNET execution flags leaking into the search repo.
3. Every repo path cited in the root AGENTS.md exists.
4. Project skill frontmatter in ~/.cursor/skills parses (name+description).

Exit 1 only on hard failures in a checkout where the relevant files
exist; missing optional files (e.g. .env in CI) are warnings, not errors.
No subprocess, no network.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FAILURES: list[str] = []
WARNINGS: list[str] = []


def check_my_skill() -> None:
    skill_dir = Path.home() / ".cursor" / "skills" / "my-skill"
    if not (skill_dir / "SKILL.md").is_file():
        WARNINGS.append(f"missing skill pointer target: {skill_dir}")


def env_keys(path: Path) -> list[str]:
    keys: list[str] = []
    for line in path.read_text(encoding="utf-8", errors="ignore").splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#") or "=" not in stripped:
            continue
        keys.append(stripped.split("=", 1)[0].strip())
    return keys


def check_mcp_envfile() -> None:
    mcp_path = ROOT / ".cursor" / "mcp.json"
    if not mcp_path.is_file():
        WARNINGS.append("no .cursor/mcp.json")
        return
    try:
        data = json.loads(mcp_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        WARNINGS.append(f"unparsable mcp.json: {exc}")
        return
    servers = data.get("mcpServers", {}) if isinstance(data, dict) else {}
    for name, cfg in servers.items():
        if not isinstance(cfg, dict):
            continue
        env_file = cfg.get("envFile")
        if not env_file:
            continue
        path = Path(str(env_file).replace("${workspaceFolder}", str(ROOT)))
        if not path.is_file():
            WARNINGS.append(f"mcp '{name}' envFile missing on disk: {path.name}")
            continue
        keys = env_keys(path)
        dupes = sorted({k for k in keys if keys.count(k) > 1})
        if dupes:
            FAILURES.append(f"mcp '{name}' envFile duplicate keys: {dupes}")
        live = sorted(k for k in set(keys) if "LIVE" in k.upper() or "MAINNET" in k.upper())
        live = [
            k
            for k in live
            if k != "SOLANA_LIVE_EXECUTION_DISABLED" and not k.endswith(("_PUBLIC_WS", "_URL"))
        ]
        if live:
            FAILURES.append(f"mcp '{name}' envFile contains execution flags: {live}")


def check_agents_md_paths() -> None:
    agents = ROOT / "AGENTS.md"
    if not agents.is_file():
        WARNINGS.append("no root AGENTS.md")
        return
    text = agents.read_text(encoding="utf-8", errors="ignore")
    for raw in re.findall(r"`([^`]+)`", text):
        candidate = raw.strip()
        if "/" not in candidate or candidate.startswith(("http", "<")):
            continue
        if "*" in candidate or "SOLANA-HFT" in candidate:
            continue
        if not (ROOT / candidate).exists():
            WARNINGS.append(f"AGENTS.md cites missing path: {candidate}")


def check_skill_frontmatter() -> None:
    skills_dir = Path.home() / ".cursor" / "skills"
    if not skills_dir.is_dir():
        WARNINGS.append("no ~/.cursor/skills directory")
        return
    for skill_md in sorted(skills_dir.glob("*/SKILL.md")):
        head = skill_md.read_text(encoding="utf-8", errors="ignore")[:2000]
        if "name:" not in head or "description:" not in head:
            WARNINGS.append(f"skill frontmatter incomplete: {skill_md.parent.name}")


def main() -> int:
    check_my_skill()
    check_mcp_envfile()
    check_agents_md_paths()
    check_skill_frontmatter()
    for warning in WARNINGS:
        print(f"WARN: {warning}")
    for failure in FAILURES:
        print(f"FAIL: {failure}")
    print(f"harness_audit: {len(FAILURES)} failure(s), {len(WARNINGS)} warning(s)")
    return 1 if FAILURES else 0


if __name__ == "__main__":
    sys.exit(main())
