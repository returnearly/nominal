#!/bin/sh
set -eu

case "${NOMINAL_PROCESS:-web}" in
    web)
        curl -fsS "http://127.0.0.1:${SERVER_PORT:-8080}${HEALTHCHECK_PATH:-/up}" >/dev/null
        ;;
    worker|scheduler|reverb)
        # Non-HTTP processes are considered healthy when the binary is present and runnable.
        command -v nominal >/dev/null
        ;;
    *)
        echo "Unknown NOMINAL_PROCESS: ${NOMINAL_PROCESS}" >&2
        exit 1
        ;;
esac
