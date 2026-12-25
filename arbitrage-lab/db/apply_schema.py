#!/usr/bin/env python3
"""Apply the arbitrage-lab SQLite schema (idempotent).

Usage:
    python3 arbitrage-lab/db/apply_schema.py [--db PATH]

Default DB path: <repo>/data/arbitrage.db (override with --db or ARB_DB_PATH).
Only stdlib sqlite3 is used. No secrets are read or stored.
"""

import argparse
import pathlib
import sqlite3
import sys


def main() -> int:
    parser = argparse.ArgumentParser(description="Apply arbitrage-lab DB schema")
    parser.add_argument("--db", default=None, help="SQLite DB path")
    args = parser.parse_args()

    here = pathlib.Path(__file__).resolve().parent
    repo_root = here.parents[1]
    db_path = (
        pathlib.Path(args.db)
        if args.db
        else pathlib.Path(
            __import__("os").environ.get("ARB_DB_PATH", str(repo_root / "data" / "arbitrage.db"))
        )
    )
    schema_sql = (here / "schema.sql").read_text(encoding="utf-8")

    db_path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute("PRAGMA foreign_keys = ON")
        conn.executescript(schema_sql)
        conn.commit()
        tables = [
            r[0]
            for r in conn.execute(
                "SELECT name FROM sqlite_master WHERE type='table' "
                "AND name NOT LIKE 'sqlite_%' ORDER BY name"
            )
        ]
        print(f"DB_READY path={db_path} tables={len(tables)}")
        for name in tables:
            count = conn.execute(f"SELECT COUNT(*) FROM {name}").fetchone()[0]
            print(f"  {name}: {count} rows")
    finally:
        conn.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
