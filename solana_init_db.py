import os

from intiligence_mcp.storage.source_registry import SourceRegistry

p = "/app/.data/solana-intelligence.sqlite3"
r = SourceRegistry(p)
seeds = [
    ("https://solana.com/", "Solana official website"),
    ("https://solana.com/docs", "Solana documentation"),
    ("https://solana.com/developers", "Solana developer portal"),
    ("https://github.com/solana-labs", "Solana Labs GitHub"),
    ("https://github.com/anza-xyz", "Anza GitHub"),
    (
        "https://github.com/solana-foundation/solana-improvement-documents",
        "Solana SIMD governance repository",
    ),
    ("https://status.solana.com/", "Solana network status"),
    ("https://www.jito.wtf/", "Jito official website"),
    ("https://github.com/jito-foundation", "Jito Foundation GitHub"),
    ("https://www.anchor-lang.com/", "Anchor documentation"),
    ("https://github.com/coral-xyz/anchor", "Anchor GitHub"),
    ("https://docs.meteora.ag/", "Meteora documentation"),
    ("https://github.com/MeteoraAg", "Meteora GitHub organization"),
    ("https://github.com/MeteoraAg/dlmm-sdk", "Meteora DLMM SDK"),
    ("https://github.com/MeteoraAg/dynamic-amm", "Meteora Dynamic AMM program"),
]
for url, title in seeds:
    r.add(url, title)
print("DB_READY", os.path.exists(p), "SOURCES", len(seeds))
