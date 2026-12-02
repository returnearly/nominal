# syntax=docker/dockerfile:1

FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS assets

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY vite.config.ts tsconfig.json ./
COPY resources ./resources
COPY public ./public

RUN npm run build

FROM --platform=$BUILDPLATFORM rust:1.100-bookworm AS builder

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock rustfmt.toml build.rs ./
COPY .cargo ./.cargo
COPY src ./src
COPY database ./database
COPY graphql ./graphql
COPY resources ./resources
COPY public ./public

COPY --from=assets /app/public/build ./public/build

ENV CARGO_BUILD_BUILD_DIR=/app/target
RUN cargo build --release \
    && test -x /app/target/release/nominal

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

COPY --from=builder /app/target/release/nominal /usr/local/bin/nominal
COPY --from=builder /app/public ./public
COPY --from=builder /app/resources/views ./resources/views
COPY deploy ./deploy

RUN chmod +x /usr/local/bin/nominal deploy/railway/*.sh \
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
HEALTHCHECK --interval=10s --timeout=3s --start-period=20s --retries=3 \
    CMD curl -fsS "http://127.0.0.1:${SERVER_PORT}${HEALTHCHECK_PATH}" >/dev/null || exit 1

CMD ["nominal"]

FROM runtime AS development

ENV APP_ENV=local \
    APP_DEBUG=true

FROM runtime AS production

ENV LOG_CHANNEL=stderr

# One image runs the web, worker, scheduler, and Reverb processes.
# NOMINAL_PROCESS selects which health check path to use.
HEALTHCHECK --interval=10s --timeout=3s --start-period=180s --retries=3 \
    CMD ["sh", "/app/deploy/railway/healthcheck.sh"]
