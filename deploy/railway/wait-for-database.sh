#!/bin/sh

# Compose keeps a generated key beside the SQLite database so every process shares it.
if [ -z "${APP_KEY:-}" ] && [ -n "${NOMINAL_APP_KEY_FILE:-}" ] && [ -s "$NOMINAL_APP_KEY_FILE" ]; then
    APP_KEY="$(cat "$NOMINAL_APP_KEY_FILE")"
    export APP_KEY
fi

wait_for_database() {
    i=0
    until nominal migrate:status --no-interaction >/dev/null 2>&1; do
        i=$((i + 1))
        if [ "$i" -gt 90 ]; then
            echo "Timed out waiting for the database." >&2
            nominal migrate:status --no-interaction >&2 || true
            exit 1
        fi
        sleep 2
    done
}

# Workers and schedulers wait until the web service's pre-deploy step has migrated.
wait_for_migrations() {
    i=0
    until nominal nominal:ready --no-interaction >/dev/null 2>&1; do
        i=$((i + 1))
        if [ "$i" -gt 150 ]; then
            echo "Timed out waiting for migrations." >&2
            nominal nominal:ready --no-interaction >&2 || true
            exit 1
        fi
        sleep 2
    done
}

# The name the PHP app's scripts used.
wait_for_probes() {
    wait_for_migrations
}
