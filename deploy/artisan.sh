#!/bin/sh
# Runs the `php artisan` commands that deployments of the PHP app still start with.
set -eu

case "${0##*/}" in
    healthcheck-octane) NOMINAL_PROCESS=web exec sh "${APP_BASE_PATH:-/app}/deploy/railway/healthcheck.sh" ;;
    healthcheck-queue) NOMINAL_PROCESS=worker exec sh "${APP_BASE_PATH:-/app}/deploy/railway/healthcheck.sh" ;;
    healthcheck-schedule) NOMINAL_PROCESS=scheduler exec sh "${APP_BASE_PATH:-/app}/deploy/railway/healthcheck.sh" ;;
    healthcheck-reverb) NOMINAL_PROCESS=reverb exec sh "${APP_BASE_PATH:-/app}/deploy/railway/healthcheck.sh" ;;
esac

case "${1:-}" in
    artisan|*/artisan) shift ;;
    *)
        echo "This image runs Nominal's Rust binary. Use \`nominal <command>\`." >&2
        exit 1
        ;;
esac

command="${1:-list}"
[ "$#" -gt 0 ] && shift

case "$command" in
    octane:start|serve)
        for arg in "$@"; do
            case "$arg" in
                --host=*) export SERVER_HOST="${arg#*=}" ;;
                --port=*) export SERVER_PORT="${arg#*=}" ;;
            esac
        done
        # Migrate and seed the default probe before serving, unless AUTORUN_ENABLED=false.
        if [ "${AUTORUN_ENABLED:-true}" = "true" ]; then
            if [ -z "${DATABASE_URL:-}${DB_URL:-}" ] && [ "${DB_CONNECTION:-}" = "sqlite" ]; then
                touch "${DB_DATABASE:-database/database.sqlite}"
            fi
            . "${APP_BASE_PATH:-/app}/deploy/railway/wait-for-database.sh"
            wait_for_database
            nominal migrate --force --no-interaction
            if [ "${AUTORUN_LARAVEL_MIGRATION_SEED:-true}" = "true" ]; then
                nominal db:seed first_probe --force --no-interaction
            fi
        fi
        exec nominal
        ;;
    queue:work|queue:listen)
        queues=""
        concurrency="${NOMINAL_WORKER_CONCURRENCY:-20}"
        count=$#
        while [ "$count" -gt 0 ]; do
            arg="$1"
            shift
            count=$((count - 1))
            case "$arg" in
                --queue=*) queues="${arg#*=}" ;;
                --concurrency=*) concurrency="${arg#*=}" ;;
                --once) set -- "$@" --max-jobs=1 --stop-when-empty ;;
                --sleep=*|--max-jobs=*|--max-time=*|--stop-when-empty|--quiet|--no-interaction|-v|-vv|-vvv) set -- "$@" "$arg" ;;
                --*) ;;
                *) set -- "$@" "$arg" ;;
            esac
        done
        # PHP delivered alerts and heartbeat checks on its check queues.
        case ",$queues," in
            *",checks."*)
                case ",$queues," in *,alerts,*) ;; *) queues="alerts,$queues" ;; esac
                case ",$queues," in *,heartbeats,*) ;; *) queues="heartbeats,$queues" ;; esac
                ;;
        esac
        [ -n "$queues" ] && set -- "$@" "--queue=$queues"
        export DB_MAX_CONNECTIONS="${DB_MAX_CONNECTIONS:-$((concurrency > 8 ? concurrency + 4 : 10))}"
        exec nominal queue:work "$@" --concurrency="$concurrency"
        ;;
    db:show)
        exec nominal migrate:status --no-interaction
        ;;
    db:table)
        exec nominal nominal:ready --no-interaction
        ;;
    optimize|optimize:clear|config:cache|config:clear|route:cache|route:clear|view:cache|view:clear|event:cache|event:clear|storage:link)
        echo "Nominal doesn't need \`$command\`."
        ;;
    db:seed)
        exec nominal db:seed default_probe --force --no-interaction
        ;;
    *)
        exec nominal "$command" "$@"
        ;;
esac
