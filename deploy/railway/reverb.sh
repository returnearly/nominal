#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"
. ./deploy/railway/wait-for-database.sh

exec nominal reverb:start --host="${REVERB_SERVER_HOST:-0.0.0.0}" --port="${REVERB_SERVER_PORT:-8080}"
