# syntax=docker/dockerfile:1
# Minimal Rust MCP Server Docker Image

# Build stage
FROM rust:1-alpine AS builder

WORKDIR /build

# Install musl build dependencies
RUN apk add --no-cache musl-dev openssl-dev openssl-libs-static pkgconfig

# Copy manifests first for dependency caching
COPY Cargo.toml Cargo.lock ./

# Cache dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Build actual binary
COPY src ./src
RUN touch src/main.rs && \
    cargo build --release && \
    strip /build/target/release/rust-mcp-server

# Runtime stage - minimal alpine
FROM alpine:3.21

# Only ca-certificates needed for HTTPS
RUN apk add --no-cache ca-certificates && \
    adduser -D -u 1001 app

# Copy binary
COPY --from=builder /build/target/release/rust-mcp-server /app/server

# Copy config
COPY config /app/config

WORKDIR /app
USER app

ENV CONFIG_DIR=/app/config \
    RUN_MODE=production \
    RUST_LOG=info

EXPOSE 8181

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=2 \
    CMD wget -qO- http://localhost:8181/health/live || exit 1

ENTRYPOINT ["/app/server"]
