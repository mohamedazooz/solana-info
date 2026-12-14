"""Topical relevance gate for Solana-only research discovery and refresh.

Search engines routinely return unrelated pages for broad queries (banks,
office suites, astrology, generic file-sharing sites).  This module keeps the
pipeline focused on Solana and its ecosystem by requiring at least one
Solana-specific term in the result title, snippet or URL.

The term list is deliberately operator-configurable.  Matching uses token
boundaries so short terms such as ``amm`` do not match inside ordinary words.
"""

from __future__ import annotations

import re

from intiligence_mcp.config import settings

DEFAULT_TERMS: tuple[str, ...] = (
    "solana",
    "solana labs",
    "anza",
    "solana foundation",
    "simd",
    "anchor",
    "coral-xyz",
    "agave",
    "firedancer",
    "jito",
    "meteora",
    "kamino",
    "raydium",
    "orca-so",
    "orca.so",
    "whirlpools",
    "drift protocol",
    "drift labs",
    "driftprotocol",
    "marginfi",
    "jupiter exchange",
    "jupiter aggregator",
    "jup-ag",
    "phoenix dex",
    "ellipsis labs",
    "lifinity",
    "openbook",
    "saros",
    "goosefx",
    "crema finance",
    "solend",
    "solendprotocol",
    "save finance",
    "mango markets",
    "mango v4",
    "port finance",
    "zeta markets",
    "zetamarkets",
    "saber-hq",
    "saber.so",
    "flash loan",
    "flashloan",
    "pyth network",
    "switchboard",
    "marinade",
    "sanctum",
    "tensor",
    "magic eden",
    "phantom wallet",
    "solflare",
    "backpack wallet",
    "helius",
    "triton",
    "syndica",
    "birdeye",
    "dexscreener",
    "defillama",
    "dlmm",
    "damm",
    "spl token",
    "wrapped sol",
    "wsol",
)

_TOKEN_CACHE: dict[str, re.Pattern[str]] = {}
_SEPARATOR_RE = re.compile(r"[-_]+")


def _normalize(value: str) -> str:
    return _SEPARATOR_RE.sub(" ", value.lower())


def _pattern(term: str) -> re.Pattern[str]:
    normalized = _normalize(term)
    pattern = _TOKEN_CACHE.get(normalized)
    if pattern is None:
        escaped = re.escape(normalized)
        pattern = re.compile(rf"(?<![a-z0-9]){escaped}(?![a-z0-9])")
        _TOKEN_CACHE[normalized] = pattern
    return pattern


def configured_terms() -> tuple[str, ...]:
    raw = settings.solana_relevance_terms.strip()
    if not raw:
        return DEFAULT_TERMS
    terms = tuple(item.strip().lower() for item in raw.split(",") if item.strip())
    return terms or DEFAULT_TERMS


def is_relevant(*parts: str, terms: tuple[str, ...] | None = None) -> bool:
    """Return True when any configured Solana term occurs in the given text."""
    if not settings.solana_relevance_filter_enabled:
        return True
    candidates = terms if terms is not None else configured_terms()
    return matches_terms(*parts, terms=candidates)


def matches_terms(*parts: str, terms: tuple[str, ...]) -> bool:
    """Return True when any of the given terms occurs in the text."""
    haystack = " ".join(str(part or "") for part in parts).lower()
    if not haystack.strip():
        return False
    haystack = _normalize(haystack)
    return any(_pattern(term).search(haystack) for term in terms)
