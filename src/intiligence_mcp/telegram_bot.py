"""Owner-restricted Telegram control plane for the Solana intelligence worker.

The bot uses Telegram's HTTPS Bot API through the configured egress proxy. It never
logs the bot token, and every update is authorized against an explicit user allowlist.
"""

from __future__ import annotations

import asyncio
import json
import logging
import os
import re
import sqlite3
import time
from typing import Any

import aiohttp

from intiligence_mcp.acquisition.captcha.detector import detect_challenge
from intiligence_mcp.acquisition.http import AcquisitionPolicyDenied, fetch_response_details
from intiligence_mcp.config import settings
from intiligence_mcp.extraction.trafilatura_adapter import extract_main_text
from intiligence_mcp.policy.robots import robots_policy
from intiligence_mcp.research.facade import ResearchFacade
from intiligence_mcp.research.knowledge_base import KnowledgeBase
from intiligence_mcp.research.refresh import RefreshService
from intiligence_mcp.research.solana_intelligence import SolanaIntelligenceService
from intiligence_mcp.security.url_policy import validate_url
from intiligence_mcp.storage.challenges import AccessChallengeStore
from intiligence_mcp.storage.evidence import EvidenceStore
from intiligence_mcp.storage.freshness import FreshnessStore
from intiligence_mcp.storage.intelligence import IntelligenceStore
from intiligence_mcp.storage.source_registry import SourceRegistry

logging.basicConfig(
    level=os.getenv("LOG_LEVEL", "INFO").upper(),
    format="%(asctime)s %(levelname)s %(name)s %(message)s",
)
log = logging.getLogger("intiligence.telegram")
URL_RE = re.compile(r"https?://[^\s<>]+", re.IGNORECASE)
DB_PATH = settings.source_registry_path
TOKEN = os.getenv("TELEGRAM_BOT_TOKEN", "").strip()
ALLOWED_USERS = {
    item.strip()
    for item in os.getenv("TELEGRAM_ALLOWED_USER_IDS", "").split(",")
    if item.strip().isdigit()
}
API_ROOT = "https://api.telegram.org/bot" + TOKEN
PROXY = settings.egress_proxy_url.strip() or None

sources = SourceRegistry(DB_PATH)
evidence = EvidenceStore(DB_PATH)
freshness = FreshnessStore(DB_PATH)
challenges = AccessChallengeStore(DB_PATH)
intelligence = IntelligenceStore(DB_PATH)
refresh_service = RefreshService(sources, evidence, freshness, challenges)
research = ResearchFacade(sources, evidence, freshness, refresh_service)
knowledge = (
    KnowledgeBase(
        settings.knowledge_dir,
        evidence,
        max_page_chars=settings.knowledge_max_page_chars,
    )
    if settings.knowledge_write_enabled
    else None
)
solana = SolanaIntelligenceService(research, DB_PATH, knowledge=knowledge)
run_lock = asyncio.Lock()


def _db_counts() -> dict[str, int]:
    db = sqlite3.connect(DB_PATH, timeout=10)
    try:
        names = (
            "sources",
            "source_candidates",
            "evidence",
            "intelligence_reports",
            "solana_daily_runs",
            "solana_findings",
        )
        result: dict[str, int] = {}
        existing = {
            row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type='table'")
        }
        for name in names:
            if name in existing:
                result[name] = int(db.execute(f"SELECT COUNT(*) FROM {name}").fetchone()[0])
        return result
    finally:
        db.close()


def _menu() -> dict[str, Any]:
    return {
        "inline_keyboard": [
            [
                {"text": "📊 حالة المنظومة", "callback_data": "menu:status"},
                {"text": "🚀 تشغيل دورة الآن", "callback_data": "menu:run"},
            ],
            [
                {"text": "🗂 المصادر", "callback_data": "menu:sources"},
                {"text": "🧪 مراجعة مصادر جديدة", "callback_data": "menu:candidates"},
            ],
            [
                {"text": "🧠 آخر تقرير", "callback_data": "menu:report"},
                {"text": "🔎 بحث Solana", "callback_data": "menu:search"},
            ],
            [{"text": "❓ المساعدة", "callback_data": "menu:help"}],
        ]
    }


async def _api(session: aiohttp.ClientSession, method: str, payload: dict[str, Any]) -> Any:
    # Do not log URL or payload: the Bot API URL contains the credential.
    async with session.post(f"{API_ROOT}/{method}", json=payload, proxy=PROXY) as response:
        if response.status != 200:
            raise RuntimeError(f"Telegram API returned HTTP {response.status}")
        body = await response.json(content_type=None)
        if not body.get("ok"):
            raise RuntimeError("Telegram API rejected the request")
        return body.get("result")


async def _send(
    session: aiohttp.ClientSession, chat_id: int, text: str, keyboard: dict[str, Any] | None = None
) -> None:
    payload: dict[str, Any] = {
        "chat_id": chat_id,
        "text": text[:4000],
        "disable_web_page_preview": True,
    }
    if keyboard:
        payload["reply_markup"] = keyboard
    await _api(session, "sendMessage", payload)


def _authorized(update: dict[str, Any]) -> bool:
    message = update.get("message") or update.get("callback_query", {}).get("message") or {}
    if message.get("chat", {}).get("type") != "private":
        return False
    user = (
        update.get("message", {}).get("from") or update.get("callback_query", {}).get("from") or {}
    )
    return str(user.get("id", "")) in ALLOWED_USERS


def _candidate_by_prefix(prefix: str) -> dict[str, Any] | None:
    db = sqlite3.connect(DB_PATH, timeout=10)
    db.row_factory = sqlite3.Row
    try:
        rows = db.execute(
            "SELECT * FROM source_candidates WHERE candidate_id LIKE ? LIMIT 2",
            (prefix + "%",),
        ).fetchall()
        return dict(rows[0]) if len(rows) == 1 else None
    finally:
        db.close()


async def _status(session: aiohttp.ClientSession, chat_id: int) -> None:
    counts = _db_counts()
    lines = ["📊 حالة Solana Intelligence"]
    db = sqlite3.connect(DB_PATH, timeout=10)
    try:
        latest = db.execute(
            "SELECT completed_at,status FROM solana_daily_runs ORDER BY completed_at DESC LIMIT 1"
        ).fetchone()
    finally:
        db.close()
    if latest:
        lines.append(f"آخر دورة: {latest[0]} ({latest[1]})")
    else:
        lines.append("لم تُسجل دورة تحليل بعد.")
    labels = {
        "sources": "مصادر مسجلة",
        "source_candidates": "مصادر قيد المراجعة",
        "evidence": "أدلة محفوظة",
        "intelligence_reports": "تقارير",
        "solana_daily_runs": "دورات تحليل",
        "solana_findings": "نتائج فريدة",
    }
    lines.extend(f"{labels.get(k, k)}: {v}" for k, v in counts.items())
    await _send(session, chat_id, "\n".join(lines), _menu())


async def _sources(session: aiohttp.ClientSession, chat_id: int) -> None:
    db = sqlite3.connect(DB_PATH, timeout=10)
    try:
        rows = db.execute(
            "SELECT title,url,host FROM sources ORDER BY first_seen_at DESC LIMIT 15"
        ).fetchall()
    finally:
        db.close()
    if not rows:
        await _send(session, chat_id, "لا توجد مصادر مسجلة بعد.", _menu())
        return
    lines = ["🗂 أحدث المصادر المسجلة:"]
    for title, url, host in rows:
        lines.append(f"• {title or host}\n{url}")
    await _send(session, chat_id, "\n".join(lines), _menu())


async def _candidates(session: aiohttp.ClientSession, chat_id: int) -> None:
    items = intelligence.list_source_candidates("pending", 8)
    if not items:
        await _send(session, chat_id, "لا توجد مصادر جديدة تنتظر المراجعة.", _menu())
        return
    for item in items:
        prefix = item["candidate_id"][:10]
        text = f"مصدر مقترح: {item.get('title') or item['url']}\n{item['url']}\nالسبب: {item.get('rationale', '')[:500]}"
        keyboard = {
            "inline_keyboard": [
                [
                    {"text": "اعتماد", "callback_data": f"cand:a:{prefix}"},
                    {"text": "رفض", "callback_data": f"cand:r:{prefix}"},
                ]
            ]
        }
        await _send(session, chat_id, text, keyboard)


async def _latest_report(session: aiohttp.ClientSession, chat_id: int) -> None:
    db = sqlite3.connect(DB_PATH, timeout=10)
    db.row_factory = sqlite3.Row
    try:
        row = db.execute(
            "SELECT completed_at,status,report_json FROM solana_daily_runs "
            "ORDER BY completed_at DESC LIMIT 1"
        ).fetchone()
    finally:
        db.close()
    if not row:
        await _send(session, chat_id, "لم يتم إنشاء تقرير يومي حتى الآن.", _menu())
        return
    report = json.loads(row["report_json"])
    lines = [
        f"🧠 آخر تقرير — {row['completed_at']}",
        f"الحالة: {row['status']}",
        f"الموضوعات: {report.get('topics_scanned', 0)}",
        f"الأدلة: {report.get('evidence_count', 0)}",
        f"الجديد: {report.get('new_evidence_count', 0)}",
    ]
    for topic in report.get("topics", [])[:12]:
        lines.append(
            f"• {topic.get('label', topic.get('topic'))}: {topic.get('evidence_count', 0)}"
        )
    await _send(session, chat_id, "\n".join(lines), _menu())


async def _run_now(session: aiohttp.ClientSession, chat_id: int) -> None:
    if run_lock.locked():
        await _send(session, chat_id, "هناك دورة تحليل قيد التشغيل بالفعل.", _menu())
        return
    async with run_lock:
        await _send(session, chat_id, "بدأت دورة البحث والتحليل. سأرسل النتيجة عند الانتهاء.")
        try:
            await refresh_service.refresh_due(settings.refresh_worker_batch_size)
            report = await solana.run_daily(
                max_sources_per_topic=settings.solana_daily_max_sources_per_topic
            )
            await _send(
                session,
                chat_id,
                f"انتهت الدورة: {report['status']}\n"
                f"الموضوعات: {report['topics_scanned']}\n"
                f"الأدلة: {report['evidence_count']}\n"
                f"الجديد: {report['new_evidence_count']}",
                _menu(),
            )
        except Exception as exc:  # keep errors sanitized; never return credentials.
            log.exception("manual intelligence run failed")
            await _send(session, chat_id, f"تعذر إكمال الدورة ({type(exc).__name__}).", _menu())


async def _ingest_url(session: aiohttp.ClientSession, chat_id: int, url: str) -> None:
    await _send(
        session, chat_id, f"بدأ فحص الرابط: {url[:350]}\nسأحترم قيود الوصول وسياسة robots.txt."
    )
    try:
        validate_url(
            url,
            allow_private=settings.allow_private_networks,
            allowlist=settings.domains(settings.domain_allowlist),
            denylist=settings.domains(settings.domain_denylist),
            allow_temporary_dns_failure=settings.require_egress_proxy and bool(PROXY),
        )
        response = await fetch_response_details(url, policy_check=robots_policy.can_fetch)
        if response.status < 200 or response.status >= 300:
            await _send(session, chat_id, f"تعذر جلب الصفحة: HTTP {response.status}", _menu())
            return
        challenge = detect_challenge(response.text)
        if challenge.detected:
            await _send(
                session, chat_id, "الصفحة تعرض اختبار وصول أو CAPTCHA؛ لم أحاول تجاوزه.", _menu()
            )
            return
        source = sources.add(response.final_url)
        text = extract_main_text(response.text, response.final_url)
        if not text.strip():
            await _send(session, chat_id, "تم الوصول للرابط لكن لم أستطع استخراج نص مفيد.", _menu())
            return
        capture = evidence.capture(
            source.source_id,
            response.body,
            text,
            media_type=response.media_type,
            http_status=response.status,
            final_url=response.final_url,
            response_headers=response.response_headers,
            redirect_chain=list(response.redirect_chain),
            extractor_name="trafilatura",
            extractor_version="2.3.1",
        )
        freshness.mark_verified(
            source.source_id,
            raw_sha256=capture.raw_sha256,
            http_status=response.status,
            etag=response.response_headers.get("etag"),
            last_modified=response.response_headers.get("last-modified"),
        )
        try:
            related = await research.research(
                f"Solana context and related public information for {response.final_url}",
                max_sources=3,
                freshness_mode="balanced",
                include_specialist_databases=False,
            )
        except Exception as exc:  # noqa: BLE001 - the direct capture remains useful on enrichment failure.
            log.warning("URL enrichment failed: %s", type(exc).__name__)
            related = {"evidence": []}
        await _send(
            session,
            chat_id,
            f"✅ تم حفظ الرابط\nالعنوان: {source.title or source.host}\n"
            f"المصدر: {source.url}\nEvidence ID: {capture.evidence_id}\n"
            f"النص المستخرج: {len(text)} حرف\n"
            f"مصادر إثراء إضافية: {len(related.get('evidence', []))}\n"
            "المحتوى محفوظ كدليل غير موثق نهائيًا ويحتاج مراجعة.",
            _menu(),
        )
    except AcquisitionPolicyDenied:
        await _send(
            session, chat_id, "الرابط غير مسموح وفق سياسة robots.txt؛ لم أتجاوز المنع.", _menu()
        )
    except Exception as exc:  # noqa: BLE001
        log.warning("URL intake failed: %s", type(exc).__name__)
        await _send(session, chat_id, f"تعذر معالجة الرابط ({type(exc).__name__}).", _menu())


async def _search(session: aiohttp.ClientSession, chat_id: int, query: str) -> None:
    await _send(session, chat_id, f"أبحث عن: {query[:300]}")
    try:
        packet = await research.research(
            query,
            max_sources=5,
            freshness_mode="balanced",
            include_specialist_databases=False,
        )
        items = packet.get("evidence", [])
        lines = [f"نتيجة البحث: {packet.get('status', 'unknown')}", f"عدد الأدلة: {len(items)}"]
        for item in items[:8]:
            lines.append(f"• {item.get('title') or 'بدون عنوان'}\n{item.get('url', '')}")
        await _send(session, chat_id, "\n".join(lines), _menu())
    except Exception as exc:  # noqa: BLE001
        log.warning("Telegram search failed: %s", type(exc).__name__)
        await _send(session, chat_id, f"فشل البحث ({type(exc).__name__}).", _menu())


async def _handle_message(session: aiohttp.ClientSession, message: dict[str, Any]) -> None:
    chat_id = int(message.get("chat", {}).get("id", 0))
    text = str(message.get("text", "")).strip()
    if not chat_id or not text:
        return
    if text.startswith("/id"):
        await _send(
            session,
            chat_id,
            f"Telegram user ID: {message.get('from', {}).get('id')}\n"
            "أضف هذا الرقم إلى TELEGRAM_ALLOWED_USER_IDS في ملف البيئة.",
        )
        return
    if text.startswith(("/start", "/menu")):
        await _send(
            session,
            chat_id,
            "أهلاً بك في Solana Intelligence. اختر إجراءً أو أرسل رابطًا عامًا.",
            _menu(),
        )
        return
    if text.startswith("/help"):
        await _send(
            session,
            chat_id,
            "الأوامر: /menu /status /run /sources /candidates /report\n"
            "أرسل أي رابط HTTP(S) عام لتحليله، أو اكتب سؤال بحث عن Solana.",
            _menu(),
        )
        return
    if text.startswith("/status"):
        await _status(session, chat_id)
    elif text.startswith("/run"):
        await _run_now(session, chat_id)
    elif text.startswith("/sources"):
        await _sources(session, chat_id)
    elif text.startswith("/candidates"):
        await _candidates(session, chat_id)
    elif text.startswith("/report"):
        await _latest_report(session, chat_id)
    else:
        match = URL_RE.search(text)
        if match:
            url = match.group(0).rstrip(".,);]")
            await _ingest_url(session, chat_id, url)
        else:
            await _search(session, chat_id, text)


async def _handle_callback(session: aiohttp.ClientSession, callback: dict[str, Any]) -> None:
    chat_id = int(callback.get("message", {}).get("chat", {}).get("id", 0))
    callback_id = str(callback.get("id", ""))
    data = str(callback.get("data", ""))
    await _api(session, "answerCallbackQuery", {"callback_query_id": callback_id})
    if data == "menu:status":
        await _status(session, chat_id)
    elif data == "menu:run":
        await _run_now(session, chat_id)
    elif data == "menu:sources":
        await _sources(session, chat_id)
    elif data == "menu:candidates":
        await _candidates(session, chat_id)
    elif data == "menu:report":
        await _latest_report(session, chat_id)
    elif data == "menu:search":
        await _send(session, chat_id, "اكتب سؤال البحث في رسالة جديدة.", _menu())
    elif data == "menu:help":
        await _send(
            session,
            chat_id,
            "أرسل رابطًا عامًا لتحليله، أو سؤالًا للبحث. استخدم القائمة للتحكم في الجمع والمصادر والتقارير.",
            _menu(),
        )
    elif data.startswith(("cand:a:", "cand:r:")):
        action, prefix = data.split(":")[1:]
        item = _candidate_by_prefix(prefix)
        if not item:
            await _send(session, chat_id, "لم أجد المصدر أو أن معرفه غير فريد.", _menu())
            return
        status = "approved" if action == "a" else "rejected"
        if status == "approved":
            try:
                validate_url(
                    item["url"],
                    allow_private=settings.allow_private_networks,
                    allowlist=settings.domains(settings.domain_allowlist),
                    denylist=settings.domains(settings.domain_denylist),
                    allow_temporary_dns_failure=settings.require_egress_proxy and bool(PROXY),
                )
            except ValueError:
                await _send(
                    session, chat_id, "المصدر لا يجتاز سياسة أمان الروابط؛ لم يتم اعتماده.", _menu()
                )
                return
        reviewer = "telegram:" + str(callback.get("from", {}).get("id", "owner"))
        reviewed = intelligence.review_source(
            item["candidate_id"],
            status,
            reviewer,
            "Reviewed by the authorized Telegram operator.",
        )
        if reviewed and status == "approved":
            record = sources.add(item["url"], item.get("title"))
            freshness.ensure(record.source_id)
        await _send(session, chat_id, f"تمت مراجعة المصدر: {status}\n{item['url']}", _menu())


async def _run() -> None:
    if not TOKEN:
        raise RuntimeError("TELEGRAM_BOT_TOKEN is not configured")
    timeout = aiohttp.ClientTimeout(total=40, connect=10)
    connector = aiohttp.TCPConnector(limit=10, ttl_dns_cache=60)
    async with aiohttp.ClientSession(timeout=timeout, connector=connector) as session:
        me = await _api(session, "getMe", {})
        await _api(
            session,
            "setMyCommands",
            {
                "commands": [
                    {"command": "start", "description": "فتح القائمة الرئيسية"},
                    {"command": "menu", "description": "عرض كل الإجراءات"},
                    {"command": "id", "description": "عرض رقم حسابك لإضافته لقائمة المالك"},
                    {"command": "status", "description": "حالة قاعدة البيانات والجمع"},
                    {"command": "run", "description": "تشغيل دورة بحث الآن"},
                    {"command": "sources", "description": "عرض المصادر المسجلة"},
                    {"command": "candidates", "description": "مراجعة المصادر المقترحة"},
                    {"command": "report", "description": "عرض آخر تقرير"},
                    {"command": "help", "description": "المساعدة"},
                ]
            },
        )
        log.info(
            "Telegram control plane started for bot username @%s; allowlisted_users=%d",
            me.get("username", "bot"),
            len(ALLOWED_USERS),
        )
        offset = 0
        poll_timeout = 25
        # Telegram keeps a getUpdates lock for at least the long-poll timeout,
        # so never start a new request before that window has elapsed.
        next_poll_at = 0.0
        while True:
            try:
                now = time.monotonic()
                wait = next_poll_at - now
                if wait > 0:
                    await asyncio.sleep(wait)
                next_poll_at = time.monotonic() + poll_timeout
                updates = await _api(
                    session,
                    "getUpdates",
                    {
                        "offset": offset,
                        "timeout": poll_timeout,
                        "allowed_updates": ["message", "callback_query"],
                    },
                )
                for update in updates or []:
                    offset = max(offset, int(update.get("update_id", 0)) + 1)
                    if not _authorized(update):
                        message = update.get("message", {})
                        if message.get("chat", {}).get("type") == "private" and str(
                            message.get("text", "")
                        ).strip().startswith("/id"):
                            sender = message.get("from", {})
                            chat = message.get("chat", {})
                            await _send(
                                session,
                                int(chat.get("id", 0)),
                                f"Telegram user ID: {sender.get('id')}\n"
                                "أضف هذا الرقم إلى TELEGRAM_ALLOWED_USER_IDS في ملف البيئة، ثم أعد تشغيل خدمة البوت.",
                            )
                        continue
                    if update.get("callback_query"):
                        await _handle_callback(session, update["callback_query"])
                    elif update.get("message"):
                        await _handle_message(session, update["message"])
            except asyncio.CancelledError:
                raise
            except Exception as exc:  # noqa: BLE001 - keep polling resilient without leaking credentials.
                log.warning("Telegram polling error: %s: %s", type(exc).__name__, exc)
                await asyncio.sleep(5)


def main() -> None:
    asyncio.run(_run())


if __name__ == "__main__":
    main()
