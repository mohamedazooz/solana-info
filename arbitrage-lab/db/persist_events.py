#!/usr/bin/env python3
"""Commit JSONL events emitted by live-probe (--persist-db) into SQLite.

Usage:
    python3 db/persist_events.py <events.jsonl> [--db PATH]

Event format (one JSON object per line):
    {"kind": "evaluation",   "fields": {...route_evaluations columns...}}
    {"kind": "optimization", "evaluation_index": N, "fields": {...}}
    {"kind": "simulation",   "evaluation_index": N|null, "fields": {...}}

evaluation_index is the 0-based order of evaluation events in the file;
the inserter maps it to the rowid assigned on insert (within this run,
offset by pre-existing rows). Unknown columns are rejected; unknown fee
amounts stay NULL (never coerced to 0). Only tables/columns present in
schema.sql are writable.
"""

import argparse
import json
import pathlib
import sqlite3
import sys

ALLOWED = {
    "route_evaluations": "evaluation",
    "optimizations": "optimization",
    "simulations": "simulation",
}


def table_columns(conn: sqlite3.Connection, table: str) -> set[str]:
    return {r[1] for r in conn.execute(f"PRAGMA table_info({table})")}


def insert_filtered(conn, table, fields):
    cols = table_columns(conn, table)
    unknown = set(fields) - cols
    if unknown:
        raise ValueError(f"unknown columns for {table}: {sorted(unknown)}")
    names = [c for c in fields if fields[c] is not None or c in cols]
    # Keep explicit NULLs only where the caller set them deliberately via
    # keys present in fields; sqlite3 binds None as NULL either way.
    names = list(fields.keys())
    if not names:
        cur = conn.execute(f"INSERT INTO {table} DEFAULT VALUES")
    else:
        placeholders = ",".join("?" for _ in names)
        cur = conn.execute(
            f"INSERT INTO {table} ({','.join(names)}) VALUES ({placeholders})",
            [fields[n] for n in names],
        )
    return cur.lastrowid


def main() -> int:
    parser = argparse.ArgumentParser(description="Persist live-probe JSONL events to SQLite")
    parser.add_argument("events", help="JSONL events file written by live-probe --persist-db")
    parser.add_argument(
        "--db", default=None, help="SQLite DB path (default: <repo>/data/arbitrage.db)"
    )
    args = parser.parse_args()

    here = pathlib.Path(__file__).resolve().parent
    repo_root = here.parents[1]
    db_path = pathlib.Path(args.db) if args.db else repo_root / "data" / "arbitrage.db"
    events_path = pathlib.Path(args.events)

    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute("PRAGMA foreign_keys = ON")
        eval_ids: list[int] = []
        counts = {"evaluation": 0, "optimization": 0, "simulation": 0}
        with conn:
            for line_no, line in enumerate(events_path.read_text(encoding="utf-8").splitlines(), 1):
                line = line.strip()
                if not line:
                    continue
                event = json.loads(line)
                kind = event.get("kind")
                fields = dict(event.get("fields") or {})
                if kind == "evaluation":
                    rowid = insert_filtered(conn, "route_evaluations", fields)
                    eval_ids.append(rowid)
                elif kind == "optimization":
                    idx = event.get("evaluation_index")
                    if idx is None or idx < 0 or idx >= len(eval_ids):
                        raise ValueError(f"line {line_no}: bad evaluation_index {idx!r}")
                    fields["evaluation_id"] = eval_ids[idx]
                    insert_filtered(conn, "optimizations", fields)
                elif kind == "simulation":
                    idx = event.get("evaluation_index")
                    if idx is not None:
                        if idx < 0 or idx >= len(eval_ids):
                            raise ValueError(f"line {line_no}: bad evaluation_index {idx!r}")
                        fields["evaluation_id"] = eval_ids[idx]
                    insert_filtered(conn, "simulations", fields)
                else:
                    raise ValueError(f"line {line_no}: unknown kind {kind!r}")
                counts[kind] += 1
        print(
            f"PERSISTED db={db_path} evaluations={counts['evaluation']} "
            f"optimizations={counts['optimization']} simulations={counts['simulation']}"
        )
    finally:
        conn.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
