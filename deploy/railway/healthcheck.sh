#!/bin/sh
set -eu

case "${NOMINAL_PROCESS:-web}" in
    web)
        curl -fsS "http://127.0.0.1:${SERVER_PORT:-8080}${HEALTHCHECK_PATH:-/up}" >/dev/null
        ;;
    reverb)
        # Any HTTP answer means the WebSocket server is listening.
        curl -sS -o /dev/null "http://127.0.0.1:${REVERB_SERVER_PORT:-8080}/up"
        ;;
    worker|scheduler)
        # The start scripts exec the binary, so it is PID 1 once migrations are done.
        [ "$(cat /proc/1/comm)" = "nominal" ]
        ;;
    *)
        echo "Unknown NOMINAL_PROCESS: ${NOMINAL_PROCESS}" >&2
        exit 1
        ;;
esac
