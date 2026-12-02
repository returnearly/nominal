#!/bin/sh

wait_for_database() {
    i=0
    until nominal migrate:status --no-interaction >/dev/null 2>&1; do
        i=$((i + 1))
        if [ "$i" -gt 90 ]; then
            echo "Timed out waiting for the database." >&2
            exit 1
        fi
        sleep 2
    done
}

wait_for_probes() {
    wait_for_database
}
