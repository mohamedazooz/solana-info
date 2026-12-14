import os
import sqlite3

p = "/app/.data/solana-intelligence.sqlite3"
c = sqlite3.connect(p)
print("INTEGRITY", c.execute("PRAGMA integrity_check").fetchone()[0])
for table in (
    "sources",
    "evidence",
    "claims",
    "kg_entities",
    "kg_relations",
    "intelligence_reports",
    "solana_daily_runs",
    "solana_findings",
):
    try:
        print(table.upper(), c.execute("SELECT COUNT(*) FROM " + table).fetchone()[0])
    except sqlite3.OperationalError:
        print(table.upper(), "NOT_INITIALIZED")
print("DB_BYTES", os.path.getsize(p))
