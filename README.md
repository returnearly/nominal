![Nominal](public/images/logo.png)

# Nominal

Database-backed endpoint monitoring. Gatus-shaped conditions, a built-in admin, GraphQL mutations, Prometheus metrics, Reverb live events.

**[Documentation](https://staynominal.com/docs)**

![Nominal — Modern self-hosted monitoring](public/images/og.jpg)

## Stack

- Rust with [Laravel for Rust](https://laravel.com/rust/docs), an Inertia and React admin, async-graphql, Sanctum-compatible API tokens, and Reverb
- Docker: one Debian image with a single `nominal` binary for the web server, workers, scheduler, and Reverb
- Monitors: HTTP/HTTPS, GraphQL, ICMP ping, TCP, DNS, TLS, heartbeat, UDP, WebSocket, MySQL, Redis, and PostgreSQL
- Proxies: per-monitor HTTP/SOCKS URL for HTTP, GraphQL, TCP, TLS, WebSocket, and Redis; `HTTP_PROXY` / `ALL_PROXY` for HTTP checks and notification webhooks
- Conditions: `[STATUS]`, `[BODY]`, `[REDIRECT]`, `[RESPONSE_TIME]`, `[IP]`, `[CONNECTED]`, `[CERTIFICATE_EXPIRATION]`, `[DOMAIN_EXPIRATION]`, `[DNS_RCODE]`
- Notifications: mail, Slack, Teams, Discord webhook, generic webhook, PagerDuty, browser (Web Push)
- Public status pages: multiple branded pages, custom domains, incidents, optional password
- Terraform provider: [`returnearly/terraform-provider-nominal`](https://github.com/returnearly/terraform-provider-nominal)
- Laravel client: [`returnearly/laravel-nominal`](https://github.com/returnearly/laravel-nominal) (queue heartbeats + `Schedule::monitorWithNominal()`)

## Quick start

You need Rust 1.99 or newer, Node 24, and the OpenSSL development headers.

```bash
cp .env.example .env
npm install
cargo run -- key:generate
cargo run -- migrate --seed
cargo run -- nominal:ensure-admin
npm run dev
```

`nominal:ensure-admin` creates `admin@nominal.local` and prints its password once. `npm run dev` starts the server, a queue worker, and Vite.

Admin: [http://localhost:8000/admin](http://localhost:8000/admin)

Notification channels, probes, users, and API tokens live under **Settings**.

Create a GraphQL/Terraform token from Settings → API Tokens, or:

```bash
cargo run -- nominal:token admin@nominal.local
```

To run checks on their schedule and get live updates, start the scheduler and Reverb in other terminals:

```bash
cargo run -- schedule:work
cargo run -- reverb:start
```

To dispatch due checks once, run `cargo run -- nominal:dispatch-due-checks`.

## Interface auth

`INTERFACE_AUTH` controls the admin only. GraphQL always uses API tokens.

| Value | Behavior |
| --- | --- |
| `login` | Email and password (default). `nominal:ensure-admin` creates the first login. |
| `none` | No login page. Visitors are signed in as `operator@nominal.local` (created on first visit). |
| `cloudflare` | [Cloudflare Access](https://developers.cloudflare.com/cloudflare-one/policies/access/). Every request needs a valid user JWT, and SSO users are created on first request. Service tokens are rejected. |

Cloudflare Access:

```env
INTERFACE_AUTH=cloudflare
CLOUDFLARE_ZERO_TRUST_ENABLED=true
CLOUDFLARE_TEAM_DOMAIN=https://returnearly.cloudflareaccess.com
CLOUDFLARE_ADMIN_AUD=your-application-aud-tag
```

The origin must sit behind Cloudflare Tunnel (or equivalent). A valid Access JWT is a bearer credential.

## Reverse proxies

Nominal trusts `X-Forwarded-*` headers from loopback, private, and shared (`100.64.0.0/10`) networks. That covers Docker, Railway, and a proxy on the same host. If your proxy connects from a public address, set `TRUSTED_PROXIES` to its addresses or CIDR ranges. `*` trusts every caller and `none` trusts nobody. Login throttling uses the client IP these headers report. Custom status page domains that arrive only in `X-Forwarded-Host` also depend on it.

## API-managed resources

`NOMINAL_API_MANAGED=true` locks monitor and notification-channel create, edit, and delete in the admin. GraphQL and API tokens stay available so Terraform can manage those records. Pause, resume, and maintenance stay available in the admin.

## GraphQL

`POST /graphql` with a bearer token (`nominal nominal:token you@example.com`). Tokens issued by Sanctum in the PHP version keep working.

```graphql
mutation {
  createMonitor(input: {
    name: "API"
    type: Http
    target: "https://example.com/health"
    conditions: ["[STATUS] == 200"]
  }) { id }
}
```

`[BODY] == pat(*healthy*)` matches a substring in the raw response. `[REDIRECT]` is the `Location` header when follow redirects is off, or the final URL when it is on:

```graphql
mutation {
  createMonitor(input: {
    name: "Login redirect"
    type: Http
    target: "https://example.com/login"
    followRedirects: false
    conditions: ["[STATUS] == 302", "[REDIRECT] == pat(https://example.com/app/*)"]
  }) { id }
}
```

GraphQL monitors wrap `requestBody` as `{"query": "..."}` and default to POST:

```graphql
mutation {
  createMonitor(input: {
    name: "Countries"
    type: GraphQL
    target: "https://countries.trevorblades.com/"
    requestBody: "{ __typename }"
    conditions: ["[STATUS] == 200", "has([BODY].errors) == false"]
  }) { id }
}
```

Unauthenticated clients receive GraphQL `errors[]`. HTTP status is still 200 — Terraform maps those errors as failed applies.

A query may nest 15 levels and select 5,000 fields, and one batched request may carry 50 operations.

Database monitors take a connection URL, log in, and run a version/status query (`SHOW TABLES` / public tables / Redis `INFO` and `DBSIZE`). Optional `requestBody` is custom SQL or a Redis command:

```graphql
mutation {
  createMonitor(input: {
    name: "Primary Postgres"
    type: Postgres
    target: "postgres://monitor:secret@db.example.com:5432/app"
    conditions: ["[CONNECTED] == true", "has([BODY].version) == true"]
  }) { id }
}
```

Notification channels take `name`, `type`, and the nested input for that type (`mail`, `slack`, `microsoftTeams`, `discord`, `webhook`, `pagerduty`):

```graphql
mutation {
  createNotificationChannel(input: {
    name: "Ops Slack"
    type: Slack
    slack: { webhookUrl: "https://hooks.slack.com/services/T/B/xxx" }
  }) {
    id
    slack { webhookUrl }
  }
}
```

## Monitors and alerts

**Alert policies.** Each channel attached to a monitor has its own policy, editable on the monitor form or through GraphQL. By default a channel alerts after 3 failed checks and recovers after 2 successes. Heartbeat monitors use 1 for both, so a single `/error` ping or missed heartbeat alerts.

```graphql
mutation {
  updateAlertPolicy(monitorId: "…", channelId: "…", input: {
    failureThreshold: 2
    successThreshold: 1
    sendOnResolved: true
    reminderIntervalSeconds: 3600
  }) { failure_threshold reminder_interval_seconds }
}
```

Read policies from `monitor { alertPolicies { … } }`. Attach the channel with `syncMonitorChannels` first. `reminderIntervalSeconds: null` or `0` turns reminders off.

**Heartbeat grace period.** `heartbeatGraceSeconds` adds time to the interval before a heartbeat counts as missed. Deleting a monitor frees its slug.

**Conditions.** Expressions are validated when a monitor is saved. The admin's builder supports `has()` and `len()`, and any condition can be edited as text. JSON replies from HTTP, TCP, TLS, UDP, and WebSocket checks are decoded, so `[BODY].status` works on all of them.

**STARTTLS.** TLS checks negotiate STARTTLS on ports 5432 (PostgreSQL), 25 and 587 (SMTP), 143 (IMAP), and 110 (POP3). Set `starttls` to `Postgres`, `Smtp`, `Imap`, or `Pop3` for another port, or `None` for direct TLS.

**Binary UDP payloads.** Set `requestBodyEncoding` to `Hex` or `Base64` to send binary data. `[BODY]` then holds the reply in the same encoding. A UDP monitor on port 123 with no payload sends an NTP request and waits for the reply.

**Retention.** `retentionDays` applies to individual check results. Hourly aggregates are kept for at least 91 days and daily aggregates for at least 366, or longer when `retentionDays` is higher. The history of deleted monitors is removed by the hourly prune.

**Private certificate authorities.** Checks trust the system trust store alongside the public roots. Set `NOMINAL_CA_BUNDLE` to the path of a PEM file to add more. Set it for workers as well as the web server.

## Status pages

Nominal’s dashboard is admin-only. Publish one or more public status pages (Uptime Kuma-style) instead of using the dashboard as the status page (Gatus-style).

Each page can:

- List a subset of monitors, with optional public names (targets hidden by default)
- Optionally show check details (`showCheckDetails`), monitor tags and grouping by tag (`showTags`), and maintenance window titles and messages (`showMaintenanceDetails`). All three are off by default.
- Use a custom domain, logo, favicon, theme, footer, and CSS
- Optionally require a password (10 attempts per minute per client)
- Show incidents and scheduled maintenance with a public timeline

Path URL: `/status/{slug}`. Custom domain: CNAME the hostname to Nominal; the page is served at `/` on that host.

GraphQL: `createStatusPage`, `createIncident`, `addIncidentUpdate`.

## Reverb

The admin subscribes to live events over Reverb and refreshes when a check finishes. It polls every 10s if the WebSocket is down.

The server passes Reverb settings to the browser at runtime. When the app publishes to an internal `REVERB_HOST`, set `REVERB_CLIENT_HOST`, `REVERB_CLIENT_PORT`, and `REVERB_CLIENT_SCHEME` to the public address.

Live events are broadcast on:

- `private-monitors`
- `private-monitors.{uuid}`

Payloads: `MonitorStatusUpdated`, `CheckCompleted`. Authenticate `/broadcasting/auth` with the admin session or the same bearer token used for GraphQL. Requests with a bearer token need no CSRF token.

Public status pages keep a meta refresh (`refresh_seconds`) — they are unauthenticated, so they do not use the private monitor channels.

Reverb through Cloudflare needs extra setup; GraphQL HTTP does not.

## Prometheus

`GET /metrics` — Redis/cache-backed counters and gauges, prefix `nominal_`. Labels: `monitor`, `type`, `success`, `region`.

Scrapers send a bearer token. Use `NOMINAL_METRICS_TOKEN`, which only opens `/metrics`, or an API token. `NOMINAL_METRICS_PUBLIC=true` serves metrics without a token.

```yaml
scrape_configs:
  - job_name: nominal
    authorization:
      credentials: your-metrics-token
    static_configs:
      - targets: ['nominal.example.com']
```

## Badges

Public SVG and JSON badges for each monitor — the same first-class integration Gatus, Healthchecks, and Uptime Kuma expose. Served from `/embed` so they can be allowlisted independently of `/api` (e.g. through a firewall).

```
GET /embed/badges/{id}/status.svg
GET /embed/badges/{id}/status.json
GET /embed/badges/{id}/uptime/{period}/badge.svg
GET /embed/badges/{id}/uptime/{period}
GET /embed/badges/{id}/latency/{period}/badge.svg
GET /embed/badges/{id}/latency/{period}
```

Periods: `1h`, `24h`, `7d`, `30d` (any `{n}h` / `{n}d` up to 90 days). Omit the period to default to `24h`. JSON is [Shields.io endpoint](https://shields.io/badges/endpoint-badge) compatible (`schemaVersion`, `label`, `message`, `color`).

```md
![status](https://nominal.example/embed/badges/{id}/status.svg)
```

Copy URLs and markdown from the monitor page.

## Workers and queues

`deploy/railway/worker.sh` listens to `heartbeats`, `alerts`, `checks.$PROBE_REGION`, and `default`, in that order. It runs `NOMINAL_WORKER_CONCURRENCY` jobs at once (20 by default) and raises `DB_MAX_CONNECTIONS` to match unless you set it. `NOMINAL_WORKER_QUEUES` replaces the list. Keep at least one worker on `heartbeats` and `alerts`.

Each monitor and probe has at most one check queued or running. Checks wait at most 120 seconds per step even when a longer timeout is stored, and checks read the first 10 MiB of a response body. Alerts go out as separate jobs and retry up to three times.

## Multi-region workers

Each probe has a queue such as `checks.us-east`. Workers set `PROBE_REGION=us-east` and listen to `checks.us-east`. SQLite is single-node only; use MySQL or Postgres for multiple writers.

ICMP inside Docker needs `cap_add: [NET_RAW]`. Ping falls back to TCP 443/80 when ICMP is blocked.

## Error reporting

[Sentry](https://docs.sentry.io/platforms/rust/) reports unhandled errors and panics from the web app, queue workers, scheduler, and Reverb process when `SENTRY_LARAVEL_DSN` is set. Leave it unset and Sentry stays off, including in local development and tests.

```env
SENTRY_LARAVEL_DSN=https://<key>@o<orgId>.ingest.sentry.io/<projectId>
```

Tracing stays off until `SENTRY_TRACES_SAMPLE_RATE` is set. `SENTRY_SEND_DEFAULT_PII` defaults to false. `nominal sentry:test` sends a test error.

## Docker

```bash
docker compose up --build
```

The admin is on [http://localhost:8000](http://localhost:8000) (container port 8080) with `INTERFACE_AUTH=none`. A one-off `migrate` service prepares the SQLite database and generates an `APP_KEY` in the `sqlite-data` volume. Set `APP_KEY` and `INTERFACE_AUTH` in your shell to override them.

The worker, scheduler, and Reverb use the same image with different scripts from `deploy/railway/`. Set `NOMINAL_PROCESS` to `web`, `worker`, `scheduler`, or `reverb` so the health check fits the process. Extra regional workers copy `worker` and change `PROBE_REGION`.

Started with its default command, the image migrates the database and seeds the default probe when none exists. Set `AUTORUN_ENABLED=false` to skip that.

Production images (`linux/amd64` and `linux/arm64`) are published to the GitHub Container Registry on every push to `master` and on version tags:

```bash
docker pull ghcr.io/returnearly/nominal:next
```

Upgrading from the PHP image can't be reversed, so pushes to `master` publish `next` and `sha-*` tags only. `latest` and `master` keep pointing at the PHP image until the `NOMINAL_PUBLISH_LATEST` Actions variable is set to `true` and the `docker` workflow runs again.

The package is public. If the first publish lands as private, set visibility to **Public** once under the repo's Packages settings.

## Railway

`.railway/railway.ts` is the project template: web, check worker, scheduler, Reverb, Postgres, and Redis. Apply it from a checkout of this repo:

```bash
npm install
railway login
railway init --name nominal
railway config plan
railway config apply
```

Railway clones this repo at `master` and builds `docker/Dockerfile` for each app service. The web service migrates and ensures the default `checks.local` probe before it serves traffic. The first time it boots, it creates `admin@nominal.local` and prints the password in the web service logs. Later boots leave that login alone.

Ping checks fall back to TCP. Railway containers have no raw ICMP socket.

## Upgrading from the PHP version

The Rust app runs on an existing PostgreSQL, MySQL, or SQLite database. Users, passwords, API tokens, monitors, and encrypted settings carry over.

1. Back up the database. The migration can't be reversed.
2. Stop the PHP workers and scheduler.
3. Keep the same `APP_KEY`, which decrypts stored headers and channel settings.
4. Start the new image, or run `nominal migrate --force` outside Docker.

Existing settings and start commands keep working:

- `DB_URL`, or `DB_CONNECTION` with `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`, `DB_PASSWORD`, `DB_SSLMODE`, and `DB_SOCKET`, is used when `DATABASE_URL` is unset. A SQLite file must already exist.
- `REDIS_HOST`, `REDIS_PORT`, `REDIS_USERNAME`, and `REDIS_PASSWORD` are used when `REDIS_URL` is unset.
- `LOG_CHANNEL=stack` expands `LOG_STACK`. `single` logs to daily files, and channels such as `syslog` or `slack` log to stderr.
- `CACHE_STORE` and `SESSION_DRIVER` still default to `database`.
- `/var/www/html` points at `/app`, and `php artisan` runs the matching `nominal` command. A `php artisan queue:work` command that listens to a `checks.*` queue also takes `heartbeats` and `alerts`. The image's default command and `php artisan octane:start` migrate before the web server starts unless `AUTORUN_ENABLED=false`.

Move to `DATABASE_URL`, `REDIS_URL`, and the scripts in `/app/deploy/railway/` when convenient. On Railway, reapply `.railway/railway.ts`.

The migration recreates the queue, cache, and session tables, so queued jobs, failed jobs, cached values, and sessions are dropped and everyone signs in again.

Behavior that changes on upgrade:

- `/metrics` requires a token. See [Prometheus](#prometheus).
- Status pages hide check details, tags, and maintenance window text until you turn them on for each page.
- Heartbeat monitors alert on the first failure. Existing heartbeat links on the default thresholds move to 1.
- Alerts mask credentials in targets and error messages.
- The next prune removes the check history of monitors that were already deleted.
- New conditions with invalid syntax are rejected. Conditions already stored on a monitor are kept.
- TLS checks on ports 5432, 25, 587, 143, and 110 negotiate STARTTLS, and UDP checks on port 123 without a payload send an NTP request.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
DATABASE_URL=postgres://postgres:password@127.0.0.1:5432/laravel cargo test
DATABASE_URL=mysql://root:password@127.0.0.1:3306/laravel cargo test
npm run types:check
npm run check
npm run build
```

The test user needs permission to create databases, because the concurrency and upgrade tests use their own. `docker/smoke-test.sh` boots Compose from a prebuilt `returnearly/nominal:local` image and waits for a monitor to be checked.

## License

Copyright © 2026 Return Early.

Nominal is licensed under the [Elastic License 2.0](LICENSE) (source-available, not OSI open source). You may self-host it and run it for your own business, including for-profit internal use. You may not offer Nominal to third parties as a hosted or managed service.
