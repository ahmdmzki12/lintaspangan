# ==============================================================================
# Single-container production build for Lintas Pangan
# Bundles React/Vite SPA + Rust/Axum API (+ migrate & seed binaries)
# ==============================================================================

# 1. Build Frontend SPA
FROM node:20-alpine AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# 2. Build Rust Backend (API + migrate + seed)
FROM rust:1-bookworm AS backend-builder
WORKDIR /app/backend
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/src ./src
COPY backend/migrations ./migrations
COPY backend/seeds ./seeds
RUN cargo build --release --bin aco-backend --bin migrate --bin seed

# 3. Minimal Hardened Runtime Image
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 1001 appuser

COPY --from=backend-builder --chown=appuser:appuser /app/backend/target/release/aco-backend /app/aco-backend
COPY --from=backend-builder --chown=appuser:appuser /app/backend/target/release/migrate /app/migrate
COPY --from=backend-builder --chown=appuser:appuser /app/backend/target/release/seed /app/seed
COPY --from=frontend-builder --chown=appuser:appuser /app/frontend/dist /app/static

USER appuser

ENV PORT=8080
ENV STATIC_DIR=/app/static
ENV BMKG_LIVE=true
ENV WEATHER_LIVE=true
ENV DEMO_MODE=false

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
  CMD curl -fsS "http://127.0.0.1:${PORT:-8080}/healthz" || exit 1

CMD ["/app/aco-backend"]
