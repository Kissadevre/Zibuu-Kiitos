#!/usr/bin/env bash
# Runs the Docker-backed integration tests (ignored by default) and cleans up.
set -euo pipefail
cd "$(dirname "$0")/.."
project="${COMPOSE_PROJECT_NAME:-kiitos-it-$$}"
compose=(docker compose -f tests/docker/compose.yaml --project-name "$project")
cleanup() { "${compose[@]}" down --remove-orphans --rmi local >/dev/null 2>&1 || true; }
trap cleanup EXIT
"${compose[@]}" up -d --build --wait >/dev/null
port="$("${compose[@]}" port bastion 22 | awk -F: '{print $NF}')"
for _ in $(seq 1 30); do
  (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null && break
  sleep 1
done
export KIITOS_TEST_SSH="127.0.0.1:$port"
p() { "${compose[@]}" port "$1" "$2" | awk -F: '{print $NF}'; }
export KIITOS_TEST_MARIADB="mysql://kiitos@127.0.0.1:$(p mariadb 3306)/kiitos"
export KIITOS_TEST_POSTGRES="postgres://kiitos@127.0.0.1:$(p postgres 5432)/kiitos"
export KIITOS_TEST_REDIS="redis://127.0.0.1:$(p redis 6379)"
export KIITOS_TEST_SSH_TARGET="target:22"
export KIITOS_TEST_VNC="127.0.0.1:$(p vnc 5901)"
export KIITOS_TEST_VNC_OPEN="127.0.0.1:$(p vnc 5902)"
if [ "$#" -gt 0 ]; then cargo test --locked "$@" -- --ignored; else cargo test --workspace --locked -- --ignored; fi
