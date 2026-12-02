#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"
. ./deploy/railway/wait-for-database.sh
wait_for_probes

region="${PROBE_REGION:-local}"
exec nominal queue:work --queue="checks.${region},default" --sleep=1 --tries=1
