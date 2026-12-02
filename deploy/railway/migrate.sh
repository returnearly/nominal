#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"
. ./deploy/railway/wait-for-database.sh
wait_for_database

nominal migrate --force --no-interaction
nominal db:seed --force --no-interaction
