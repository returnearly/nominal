#!/bin/sh
# Boots the Compose stack from a prebuilt image and checks that a monitor gets checked.
set -eu

base="http://localhost:${EMDASH_PORT:-8000}"

cleanup() {
    status=$?
    if [ "$status" -ne 0 ]; then
        docker compose ps -a
        docker compose logs --no-color --tail=80 migrate app worker scheduler reverb
    fi
    docker compose down -v --remove-orphans
    exit "$status"
}
trap cleanup EXIT

docker compose up -d --no-build --wait --wait-timeout 180

curl -fsS -o /dev/null "$base/up"
page="$(curl -fsSL "$base/admin/monitors")"
case "$page" in *Monitors*Index*) ;; *) echo "The admin did not render." >&2; exit 1 ;; esac

token="$(docker compose exec -T app sh -c '. ./deploy/railway/wait-for-database.sh && nominal nominal:token admin@nominal.local' </dev/null | tr -d '\r')"

graphql() {
    curl -fsS "$base/graphql" -H "Authorization: Bearer $token" -H 'Content-Type: application/json' -d "$1"
}

created="$(graphql '{"query":"mutation { createMonitor(input: { name: \"Smoke\", type: Http, target: \"http://app:8080/up\", intervalSeconds: 10 }) { id } }"}')"
echo "$created"
echo "$created" | grep -q '"id"'

i=0
until graphql '{"query":"{ monitors { status last_checked_at } }"}' | grep -q '"status":"Up"'; do
    i=$((i + 1))
    if [ "$i" -gt 30 ]; then
        graphql '{"query":"{ monitors { status last_checked_at } }"}'
        echo "The monitor was never checked successfully." >&2
        exit 1
    fi
    sleep 2
done

echo "Compose smoke test passed."
