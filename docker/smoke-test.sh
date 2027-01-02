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
    docker rm -f nominal-quick-start >/dev/null 2>&1 || true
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

# Start commands and settings from the PHP image keep working.
docker compose exec -T app sh /var/www/html/deploy/railway/migrate.sh </dev/null
docker compose exec -T app php artisan db:seed --class='Database\Seeders\DefaultProbeSeeder' --force --no-interaction </dev/null
docker compose exec -T app php artisan queue:work --queue=checks.local,default --sleep=1 --tries=1 --stop-when-empty </dev/null
docker compose exec -T app healthcheck-octane </dev/null
docker compose exec -T -e DATABASE_URL= -e DB_CONNECTION=sqlite -e DB_DATABASE=/var/www/html/database/database.sqlite \
    -e LOG_CHANNEL=stack -e LOG_STACK=single,stderr app php artisan db:table probes --json --no-interaction </dev/null

# The image's default command prepares an empty database by itself.
docker run -d --name nominal-quick-start -e APP_KEY="base64:$(head -c 32 /dev/urandom | base64)" \
    -e DB_CONNECTION=sqlite -e DB_DATABASE=/app/database/quick.sqlite -e CACHE_STORE=database \
    -e QUEUE_CONNECTION=database -e BROADCAST_CONNECTION=log -e INTERFACE_AUTH=none \
    "${NOMINAL_IMAGE:-returnearly/nominal:local}" >/dev/null
i=0
until docker exec nominal-quick-start healthcheck-octane 2>/dev/null; do
    i=$((i + 1))
    if [ "$i" -gt 30 ]; then
        docker logs nominal-quick-start
        echo "The default command did not start the app." >&2
        exit 1
    fi
    sleep 2
done
docker exec nominal-quick-start nominal nominal:ready --no-interaction
docker exec nominal-quick-start curl -fsSL -o /dev/null http://127.0.0.1:8080/admin/monitors
token="$(docker exec nominal-quick-start nominal nominal:token operator@nominal.local | tr -d '\r')"
docker exec nominal-quick-start curl -fsS http://127.0.0.1:8080/graphql -H "Authorization: Bearer $token" \
    -H 'Content-Type: application/json' -d '{"query":"{ probes { slug } }"}' | grep -q '"slug":"local"'

echo "Compose smoke test passed."
