#!/usr/bin/env bash
# Runs the Zabbix client against a real Zabbix 7.0 (Docker) and cleans up.
# The database uses tmpfs, so no volume is left behind.
set -euo pipefail
cd "$(dirname "$0")/.."
project="${COMPOSE_PROJECT_NAME:-kiitos-zbx-$$}"
compose=(docker compose -f tests/docker/zabbix.yaml --project-name "$project")
cleanup() { "${compose[@]}" down --remove-orphans >/dev/null 2>&1 || true; }
trap cleanup EXIT
"${compose[@]}" up -d >/dev/null
port="$("${compose[@]}" port web 8080 | awk -F: '{print $NF}')"
url="http://127.0.0.1:$port"
rpc() { curl -fsS -H 'Content-Type: application/json-rpc' -d "$1" "$url/api_jsonrpc.php"; }
token=""
for _ in $(seq 1 150); do
  token="$(rpc '{"jsonrpc":"2.0","method":"user.login","params":{"username":"Admin","password":"zabbix"},"id":1}' 2>/dev/null | sed -n 's/.*"result":"\([^"]*\)".*/\1/p')" || true
  [ -n "$token" ] && break
  sleep 2
done
export KIITOS_TEST_ZABBIX_URL="$url" KIITOS_TEST_ZABBIX_TOKEN="$token"
cargo test --locked -p kiitos-zabbix --test docker_zabbix -- --ignored
