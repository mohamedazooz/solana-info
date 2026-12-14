#!/usr/bin/env bash
set -euo pipefail
STACK=/opt/solana-info-stack
mkdir -p "$STACK"
cp /home/machsol/compose.docker-only.yaml "$STACK/compose.yaml"
cp /home/machsol/solana-info-platform/deploy/searxng/settings.yml "$STACK/settings.yml"
chmod 644 "$STACK/compose.yaml" "$STACK/settings.yml"
if [ ! -f "$STACK/.env" ]; then
  printf 'SEARXNG_SECRET=%s\n' "$(openssl rand -hex 32)" > "$STACK/.env"
fi
chmod 600 "$STACK/.env"
docker rm -f solana-info-searxng >/dev/null 2>&1 || true
cd "$STACK"
docker compose config -q
docker compose up -d egress-proxy redis searxng
docker run --rm --entrypoint python solana-info-platform:main -c 'import intiligence_mcp.server, intiligence_mcp.worker; print("APP_IMPORT_OK")'
docker compose ps
