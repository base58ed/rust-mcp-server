# Build stage
FROM rust:1.84-slim AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && \
    apt-get install -y pkg-config libssl-dev && \
    rm -rf /var/lib/apt/lists/*

# Copy manifests
COPY Cargo.toml Cargo.lock ./

# Create dummy src to cache dependencies
RUN mkdir src && \
    echo "fn main() {}" > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy actual source
COPY src ./src

# Build for release
RUN touch src/main.rs && cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && \
    apt-get install -y ca-certificates && \
    rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -r -u 1001 -g root appuser

# Copy binary
COPY --from=builder /app/target/release/rust-mcp-server /usr/local/bin/

# Copy config
COPY config /etc/rust-mcp-server/config

# Set environment
ENV CONFIG_DIR=/etc/rust-mcp-server/config
ENV RUN_MODE=production
ENV RUST_LOG=info

# Switch to non-root user
USER appuser

# Expose port
EXPOSE 8181

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8181/health/live || exit 1

# Run
CMD ["rust-mcp-server"]
