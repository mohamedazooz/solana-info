"""Self-test for the Telegram control plane.

Run this script inside a container that has the intiligence package installed
(for example the solana-intelligence-worker container):

    Get-Content scripts/telegram_bot_selftest.py | docker exec -i <container> python -

The script stubs the Telegram Bot API with a local HTTP server, then drives
the bot handlers with authorized scripted updates: /start, /status and /run.
The /run update triggers the bounded cycle (source refresh + Solana daily
sweep) and every sendMessage payload is printed. It reuses the configured
registry path when available (running inside the worker container), so the
cycle is tested against the real shared database.

Set TELEGRAM_ALLOWED_USER_IDS to override the default allowlisted user id.
"""

from __future__ import annotations

import asyncio
import json
import os
import sqlite3
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from typing import Any

# Reuse the configured registry path when available (running inside the
# worker container); otherwise isolate this self-test on a fresh database
# under /tmp (the container filesystem is read-only except for tmpfs).
if "INTILIGENCE_SOURCE_REGISTRY_PATH" not in os.environ:
    os.environ["INTILIGENCE_SOURCE_REGISTRY_PATH"] = (
        f"/tmp/telegram_bot_selftest_{os.getpid()}.sqlite3"
    )

import aiohttp

from intiligence_mcp import telegram_bot
from intiligence_mcp.config import settings

PORT = 8765
DEFAULT_ALLOWED_USER_ID = "8152061798"

UPDATES: list[dict[str, Any]] = [
    {
        "update_id": 1,
        "message": {
            "message_id": 101,
            "from": {"id": int(DEFAULT_ALLOWED_USER_ID), "is_bot": False, "first_name": "Test"},
            "chat": {"id": int(DEFAULT_ALLOWED_USER_ID), "type": "private"},
            "date": 1796859367,
            "text": "/start",
        },
    },
    {
        "update_id": 2,
        "message": {
            "message_id": 102,
            "from": {"id": int(DEFAULT_ALLOWED_USER_ID), "is_bot": False, "first_name": "Test"},
            "chat": {"id": int(DEFAULT_ALLOWED_USER_ID), "type": "private"},
            "date": 1796859367,
            "text": "/status",
        },
    },
    {
        "update_id": 3,
        "message": {
            "message_id": 103,
            "from": {"id": int(DEFAULT_ALLOWED_USER_ID), "is_bot": False, "first_name": "Test"},
            "chat": {"id": int(DEFAULT_ALLOWED_USER_ID), "type": "private"},
            "date": 1796859367,
            "text": "/run",
        },
    },
]

sent: list[dict[str, Any]] = []


class FakeTelegramAPI(BaseHTTPRequestHandler):
    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length") or 0)
        payload = json.loads(self.rfile.read(length) or b"{}")
        method = self.path.rsplit("/", 1)[-1]
        if method == "sendMessage":
            sent.append(payload)
            result: Any = {"message_id": len(sent)}
        else:
            result = {}
        body = json.dumps({"ok": True, "result": result}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args: Any) -> None:
        pass


def start_fake_api() -> None:
    server = HTTPServer(("127.0.0.1", PORT), FakeTelegramAPI)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def configure_bot() -> None:
    allowed = os.getenv("TELEGRAM_ALLOWED_USER_IDS", DEFAULT_ALLOWED_USER_ID)
    telegram_bot.ALLOWED_USERS = {
        item.strip() for item in allowed.split(",") if item.strip().isdigit()
    }
    telegram_bot.API_ROOT = f"http://127.0.0.1:{PORT}/bot"
    telegram_bot.PROXY = None


async def drive() -> None:
    async with aiohttp.ClientSession() as session:
        for update in UPDATES:
            await telegram_bot._handle_message(session, update["message"])


def print_latest_cycle() -> None:
    db_path = settings.source_registry_path
    db = sqlite3.connect(db_path, timeout=10)
    try:
        rows = db.execute(
            "SELECT run_id,status,topic_count,evidence_count,new_evidence_count "
            "FROM solana_daily_runs ORDER BY started_at DESC LIMIT 1"
        ).fetchall()
    finally:
        db.close()
    if rows:
        print(f"latest cycle row: {rows[0]}")
    else:
        print("latest cycle row: none")


def main() -> None:
    configure_bot()
    start_fake_api()
    asyncio.run(drive())
    print("=== captured sendMessage payloads ===")
    for index, item in enumerate(sent, 1):
        text = str(item.get("text", ""))
        print(f"[{index}] chat_id={item.get('chat_id')} text={text[:300]}")
    print_latest_cycle()


if __name__ == "__main__":
    main()
