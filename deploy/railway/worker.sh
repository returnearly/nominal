#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"
. ./deploy/railway/wait-for-database.sh
wait_for_migrations

region="${PROBE_REGION:-local}"
concurrency="${NOMINAL_WORKER_CONCURRENCY:-20}"
export DB_MAX_CONNECTIONS="${DB_MAX_CONNECTIONS:-$((concurrency > 8 ? concurrency + 4 : 10))}"

exec nominal queue:work --queue="${NOMINAL_WORKER_QUEUES:-heartbeats,alerts,checks.${region},default}" --sleep=1 --concurrency="$concurrency"
