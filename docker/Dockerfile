# syntax=docker/dockerfile:1

FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS assets

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY vite.config.ts tsconfig.json ./
COPY resources ./resources
COPY public ./public

RUN npm run build

FROM rust:1.100-bookworm AS builder

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

ENV CARGO_BUILD_BUILD_DIR=/app/target
# CI builds with the faster `dev` profile; published images keep `release`.
ARG CARGO_PROFILE=release

# Build dependencies in their own layer so source changes reuse them.
COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
RUN mkdir src \
    && echo 'fn main() {}' | tee src/main.rs > build.rs \
    && touch src/lib.rs \
    && cargo build --locked --profile "$CARGO_PROFILE" \
    && rm -rf src build.rs

COPY rustfmt.toml build.rs ./
COPY src ./src
COPY database ./database
COPY graphql ./graphql

RUN touch src/main.rs src/lib.rs build.rs \
    && cargo build --locked --profile "$CARGO_PROFILE" \
    && cp "$(find /app/target -maxdepth 2 -name nominal -type f)" /nominal

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        iputils-ping \
        libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 --shell /usr/sbin/nologin nominal

WORKDIR /app

COPY --from=builder /nominal /usr/local/bin/nominal
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY deploy ./deploy

# /var/www/html and `php artisan` keep start commands from the PHP image working.
RUN chmod +x /usr/local/bin/nominal deploy/artisan.sh deploy/railway/*.sh \
    && mkdir -p /var/www \
    && ln -s /app /var/www/html \
    && for name in php healthcheck-octane healthcheck-queue healthcheck-schedule healthcheck-reverb; do \
        ln -s /app/deploy/artisan.sh "/usr/local/bin/$name"; \
    done \
    && mkdir -p storage/framework/cache storage/framework/sessions storage/framework/views storage/logs database \
    && chown -R nominal:nominal /app

USER nominal

ENV APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    HEALTHCHECK_PATH=/up \
    APP_BASE_PATH=/app

EXPOSE 8080
# One image runs the web, worker, scheduler, and Reverb processes.
# NOMINAL_PROCESS selects which health check to use.
HEALTHCHECK --interval=10s --timeout=3s --start-period=180s --retries=3 \
    CMD ["sh", "/app/deploy/railway/healthcheck.sh"]

# Serves the web app, migrating first when `AUTORUN_ENABLED=true` as the PHP image did.
CMD ["sh", "/app/deploy/artisan.sh", "artisan", "serve"]

FROM runtime AS development

ENV APP_ENV=local \
    APP_DEBUG=true

FROM runtime AS production

ENV LOG_CHANNEL=stderr
