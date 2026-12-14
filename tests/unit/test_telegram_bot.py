from intiligence_mcp import telegram_bot


def test_telegram_message_requires_allowlisted_user(monkeypatch):
    monkeypatch.setattr(telegram_bot, "ALLOWED_USERS", {"12345"})
    assert telegram_bot._authorized(
        {"message": {"from": {"id": 12345}, "chat": {"type": "private"}, "text": "/status"}}
    )
    assert not telegram_bot._authorized(
        {"message": {"from": {"id": 99999}, "chat": {"type": "private"}, "text": "/status"}}
    )


def test_telegram_callback_requires_allowlisted_user(monkeypatch):
    monkeypatch.setattr(telegram_bot, "ALLOWED_USERS", {"12345"})
    assert telegram_bot._authorized(
        {
            "callback_query": {
                "from": {"id": 12345},
                "message": {"chat": {"type": "private"}},
                "data": "menu:status",
            }
        }
    )
    assert not telegram_bot._authorized(
        {
            "callback_query": {
                "from": {"id": 99999},
                "message": {"chat": {"type": "private"}},
                "data": "menu:status",
            }
        }
    )


def test_url_detection_supports_plain_http_and_https():
    assert telegram_bot.URL_RE.search("حلل https://solana.com/docs")
    assert telegram_bot.URL_RE.search("http://example.org/path")
    assert not telegram_bot.URL_RE.search("solana.com")
