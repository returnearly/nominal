#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"
. ./deploy/railway/wait-for-database.sh

nominal nominal:ensure-admin --no-interaction

exec nominal
