# Rust MCP Server

Production-ready Rust MCP (Model Context Protocol) server using rmcp and Axum. Features weather tools, circuit breaker resilience, Prometheus metrics, and OpenTelemetry tracing.

## Quick Start

```bash
# 1. Get a free API key from https://www.weatherapi.com/
export WEATHER_API_KEY=your-key-here

# 2. Run the server
cargo run

# 3. Server starts at http://localhost:8181
```

## Prerequisites

- Rust 1.75+ (install via [rustup](https://rustup.rs/))
- [WeatherAPI](https://www.weatherapi.com/) account (free tier available)

## API Key Setup

1. Sign up at [weatherapi.com](https://www.weatherapi.com/signup.aspx)
2. Copy your API key from the dashboard
3. Set it as an environment variable:
   ```bash
   export WEATHER_API_KEY=your-api-key
   ```

## Endpoints

| Endpoint | Description |
|----------|-------------|
| `POST /mcp` | MCP protocol endpoint (Streamable HTTP transport) |
| `GET /health` | Overall health check |
| `GET /health/live` | Liveness probe (is the process running?) |
| `GET /health/ready` | Readiness probe (can it handle requests?) |
| `GET /health/started` | Startup probe (has initialization completed?) |
| `GET /metrics` | Prometheus metrics |

## MCP Tools

| Tool | Description |
|------|-------------|
| `get_current_weather` | Get current weather conditions for a city |
| `get_forecast` | Get weather forecast (1-7 days) |
| `search_locations` | Search for cities matching a query |

### Tool Design Principles

1. **Validation First**: All inputs are validated before API calls
2. **Structured Errors**: Clear error messages for debugging
3. **Idempotent**: Safe to retry on failure
4. **Observable**: Every call is metered and traced

## MCP Resources

| URI | Description |
|-----|-------------|
| `config://server-info` | Server metadata and capabilities |
| `docs://tools` | Tool documentation |
| `config://api-endpoints` | API endpoint registry |

## MCP Prompts

| Prompt | Description |
|--------|-------------|
| `code_review` | Review code for quality and security |
| `explain_code` | Explain code in plain language |
| `debug_help` | Help debug code issues |
| `write_tests` | Generate unit tests |

## Testing

### Unit Tests

```bash
# Run all tests
cargo test

# Run with logging
RUST_LOG=debug cargo test -- --nocapture

# Run specific test
cargo test circuit_breaker
```

### Smoke Tests

```bash
# Start the server
cargo run &

# Run smoke tests
./scripts/smoke_test.sh

# Or with custom URL
BASE_URL=http://localhost:9000 ./scripts/smoke_test.sh
```

### Manual Testing with curl

```bash
# Health check
curl http://localhost:8181/health

# MCP Initialize
curl -X POST http://localhost:8181/mcp \
  -H "Content-Type: application/json" \
  -H "Accept: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {
      "protocolVersion": "2024-11-05",
      "capabilities": {},
      "clientInfo": {"name": "curl", "version": "1.0"}
    }
  }'

# List tools
curl -X POST http://localhost:8181/mcp \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'

# Call a tool
curl -X POST http://localhost:8181/mcp \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "id": 3,
    "method": "tools/call",
    "params": {
      "name": "get_current_weather",
      "arguments": {"city": "London"}
    }
  }'
```

### MCP Inspector

```bash
npx @modelcontextprotocol/inspector --url http://localhost:8181/mcp
```

## Docker

### Build and Run

```bash
# Build (~30MB image)
docker build -f docker/Dockerfile -t rust-mcp-server .

# Run
docker run -p 8181:8181 -e WEATHER_API_KEY=your-key rust-mcp-server

# Check health
curl http://localhost:8181/health
```

### Docker Compose (with Prometheus)

```yaml
version: '3.8'
services:
  mcp-server:
    build:
      context: .
      dockerfile: docker/Dockerfile
    ports:
      - "8181:8181"
    environment:
      - WEATHER_API_KEY=${WEATHER_API_KEY}
      - RUST_LOG=info
    healthcheck:
      test: ["CMD", "wget", "-qO-", "http://localhost:8181/health/live"]
      interval: 30s
      timeout: 3s
      retries: 2

  prometheus:
    image: prom/prometheus:latest
    ports:
      - "9090:9090"
    volumes:
      - ./prometheus.yml:/etc/prometheus/prometheus.yml
```

## AI Client Integration

### Claude Code / Claude Desktop

Add to your Claude config (`~/.claude.json` or Claude Desktop settings):

```json
{
  "mcpServers": {
    "weather": {
      "url": "http://localhost:8181/mcp",
      "transport": "streamable-http"
    }
  }
}
```

### JetBrains AI Assistant

1. Open Settings → Tools → AI Assistant → Model Context Protocol
2. Add server with URL: `http://localhost:8181/mcp`
3. Select transport: Streamable HTTP

### Cursor

Add to `.cursor/mcp.json`:

```json
{
  "servers": {
    "weather": {
      "url": "http://localhost:8181/mcp"
    }
  }
}
```

## Configuration

Configuration uses layered TOML files with environment variable overrides.

### Config Files

```
config/
├── default.toml      # Base configuration
├── development.toml  # Development overrides
└── production.toml   # Production overrides
```

### Key Settings

```toml
[server]
host = "0.0.0.0"
port = 8181

[weather]
base_url = "https://api.weatherapi.com/v1"
timeout_secs = 10
max_retries = 3

[weather.circuit_breaker]
enabled = true
request_volume_threshold = 10  # Min requests before evaluation
failure_ratio = 0.5            # 50% failures to open
delay_ms = 30000               # 30s in open state
half_open_requests = 3         # Test requests in half-open

[observability]
log_level = "info"
log_format = "json"            # json or pretty
otel_enabled = false
metrics_enabled = true
```

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `WEATHER_API_KEY` | WeatherAPI.com API key | (required) |
| `RUN_MODE` | Config mode: development, production | development |
| `RUST_LOG` | Log level: trace, debug, info, warn, error | info |
| `APP_SERVER_PORT` | Override server port | 8181 |

## Observability

### Prometheus Metrics

Available at `/metrics` in Prometheus exposition format.

| Metric | Type | Labels | Description |
|--------|------|--------|-------------|
| `mcp_tool_calls_total` | Counter | `tool`, `status` | Total tool invocations |
| `mcp_tool_duration_seconds` | Histogram | `tool` | Tool execution latency |
| `mcp_tool_errors_total` | Counter | `tool`, `error_type` | Tool errors by type |
| `mcp_tool_payload_bytes_total` | Counter | `tool`, `direction` | Request/response payload sizes |

### Useful Prometheus Queries

```promql
# Tool call rate (per minute)
rate(mcp_tool_calls_total[1m])

# Tool success rate
sum(rate(mcp_tool_calls_total{status="success"}[5m])) /
sum(rate(mcp_tool_calls_total[5m]))

# P99 latency by tool
histogram_quantile(0.99, rate(mcp_tool_duration_seconds_bucket[5m]))

# Error rate by tool
sum by (tool) (rate(mcp_tool_errors_total[5m]))

# Payload throughput (bytes/sec)
sum(rate(mcp_tool_payload_bytes_total[1m]))
```

### Alerting Rules

```yaml
groups:
  - name: mcp-server
    rules:
      - alert: HighErrorRate
        expr: |
          sum(rate(mcp_tool_errors_total[5m])) /
          sum(rate(mcp_tool_calls_total[5m])) > 0.1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "MCP server error rate > 10%"

      - alert: HighLatency
        expr: |
          histogram_quantile(0.95, rate(mcp_tool_duration_seconds_bucket[5m])) > 2
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "MCP P95 latency > 2s"

      - alert: CircuitBreakerOpen
        expr: mcp_circuit_breaker_state == 1
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Circuit breaker is open"
```

### Token Consumption Estimation

The `mcp_tool_payload_bytes_total` metric provides a proxy for token consumption:

```promql
# Approximate tokens (assuming ~4 bytes per token)
sum(rate(mcp_tool_payload_bytes_total[1h])) / 4

# Top tools by payload size
topk(5, sum by (tool) (rate(mcp_tool_payload_bytes_total[1h])))
```

### OpenTelemetry Tracing

Enable OTLP export in configuration:

```toml
[observability]
otel_enabled = true
otel_endpoint = "http://jaeger:4317"
```

## Circuit Breaker

The circuit breaker protects against cascading failures when the weather API is unavailable.

### States

1. **CLOSED** (normal): Requests flow through, failures are counted
2. **OPEN** (failing): Requests fail fast, no API calls made
3. **HALF-OPEN** (testing): Limited requests allowed to test recovery

### Configuration

```toml
[weather.circuit_breaker]
enabled = true
request_volume_threshold = 10  # Min requests before tripping
failure_ratio = 0.5            # 50% failure rate to open
delay_ms = 30000               # Time before half-open (30s)
half_open_requests = 3         # Test requests in half-open
```

### Behavior

- Circuit opens when failure ratio exceeds threshold (after minimum volume)
- In OPEN state, requests fail immediately with "circuit breaker open" error
- After delay, circuit enters HALF-OPEN and allows limited test requests
- If test requests succeed, circuit closes; if they fail, circuit re-opens

## Kubernetes

### Deploy

```bash
# Create secret
kubectl create secret generic rust-mcp-server-secrets \
  --from-literal=weather-api-key=your-key

# Deploy base
kubectl apply -f k8s/base/

# Or production with HPA
kubectl apply -f k8s/overlays/prod/
```

### Health Probes

The K8s deployment uses all three probe types:

```yaml
startupProbe:
  httpGet:
    path: /health/started
    port: 8181
  initialDelaySeconds: 5
  periodSeconds: 5
  failureThreshold: 30

livenessProbe:
  httpGet:
    path: /health/live
    port: 8181
  periodSeconds: 10

readinessProbe:
  httpGet:
    path: /health/ready
    port: 8181
  periodSeconds: 5
```

## Project Structure

```
src/
├── main.rs              # Entry point
├── lib.rs               # Library exports
├── app.rs               # Application setup, router
├── config.rs            # Configuration structs
├── tool/                # MCP tools
│   ├── mod.rs
│   └── weather.rs       # Weather tools implementation
├── client/              # HTTP clients
│   └── weather_client.rs
├── resource/            # MCP resources
├── prompt/              # MCP prompts
├── common/              # Shared types
│   └── circuit_breaker.rs
├── health/              # Health check handlers
├── observability/       # Metrics, tracing
│   ├── metrics.rs       # Prometheus metrics
│   ├── tracing.rs       # OpenTelemetry setup
│   └── correlation.rs   # Correlation ID middleware
└── lifecycle/           # Graceful shutdown
```

## Development

### Code Quality

```bash
# Format
cargo fmt

# Lint
cargo clippy -- -D warnings

# Check for security issues
cargo audit
```

### Adding a New Tool

1. Add the tool method with `#[tool]` macro in `src/tool/weather.rs`:

```rust
#[tool(description = "Description of what the tool does")]
async fn my_new_tool(&self, param: String) -> Result<CallToolResult, McpError> {
    // Validate input
    if param.is_empty() {
        return Ok(CallToolResult::error(vec![TextContent::new("param required").into()]));
    }

    // Call external API with metrics
    let result = self.metrics.timed_async("my_new_tool", async {
        self.client.my_api_call(&param).await
    }).await;

    // Return result
    match result {
        Ok(data) => Ok(CallToolResult::success(vec![TextContent::new(data).into()])),
        Err(e) => Ok(CallToolResult::error(vec![TextContent::new(e.to_string()).into()])),
    }
}
```

2. Add tests in `src/tool/weather.rs` test module
3. Update smoke test if needed

## License

MIT
