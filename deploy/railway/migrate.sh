#!/bin/sh
set -eu

cd "${APP_BASE_PATH:-/app}"

if [ -z "${APP_KEY:-}" ] && [ -n "${NOMINAL_APP_KEY_FILE:-}" ] && [ ! -s "$NOMINAL_APP_KEY_FILE" ]; then
    umask 077
    printf 'base64:%s\n' "$(head -c 32 /dev/urandom | base64)" > "$NOMINAL_APP_KEY_FILE.tmp"
    mv "$NOMINAL_APP_KEY_FILE.tmp" "$NOMINAL_APP_KEY_FILE"
    umask 022
    echo "Generated an APP_KEY in $NOMINAL_APP_KEY_FILE."
fi

. ./deploy/railway/wait-for-database.sh
wait_for_database

nominal migrate --force --no-interaction
nominal db:seed default_probe --force --no-interaction
