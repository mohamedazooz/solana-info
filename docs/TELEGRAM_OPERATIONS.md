# Telegram operations

The Telegram control plane is an optional Docker Compose service in the `telegram`
profile. It uses long polling through the platform egress proxy and shares the same
SQLite database, Redis rate limiter, and robots cache as the worker.

## Required environment

Add these keys to the deployment environment file (never commit that file):

- `TELEGRAM_BOT_TOKEN`: the token issued by BotFather.
- `TELEGRAM_ALLOWED_USER_IDS`: comma-separated numeric Telegram user IDs authorized
  to control the platform.

The bot accepts private chats only. It ignores group updates and all commands from
users outside the allowlist. Before an owner ID is configured, the only permitted
command is `/id`, which returns the sender's own Telegram user ID so the operator can
add it to the allowlist. Restart the service after changing the environment.

## Start

```sh
docker compose --env-file .env --profile telegram up -d --build telegram-bot
docker compose --env-file .env --profile telegram logs -f telegram-bot
```

## Menu capabilities

- Platform/database status and latest daily cycle
- Trigger a bounded Solana intelligence cycle
- List registered sources and pending source candidates
- Approve or reject discovered source candidates
- View the latest daily report
- Search the Solana ecosystem
- Submit a public HTTP(S) URL for capture, extraction, deduplication, and related research

URL intake follows the same public-network, egress-proxy, redirect, response-size, and
robots.txt policies as the rest of the platform. CAPTCHA or access challenges are not
bypassed. Retrieved content is untrusted evidence, not an automatically verified claim.

## Security notes

Do not send the bot token in chat or commit it to Git. Keep the allowlist restricted to
the operator. If the token is exposed, revoke it in BotFather and replace it in the
deployment environment before restarting the bot.
