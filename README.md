# Rust MCP Server

Production-ready Rust MCP (Model Context Protocol) server template using rmcp and Axum.

## Features

- **MCP Protocol**: Full support for tools, resources, and prompts via rmcp
- **Streamable HTTP Transport**: HTTP-based MCP transport at `/mcp`
- **Weather API Integration**: Example tools using WeatherAPI
- **Observability**: Prometheus metrics, OpenTelemetry tracing, structured logging
- **Resilience**: Retry with exponential backoff, timeouts, circuit breaker patterns
- **Health Checks**: Kubernetes-compatible liveness and readiness probes
- **Graceful Shutdown**: Clean shutdown with hook support

## Quick Start

```bash
# Set your WeatherAPI key
export WEATHER_API_KEY=your-key-here

# Run in development mode
cargo run

# Server starts at http://localhost:8181
```

## Endpoints

| Endpoint | Description |
|----------|-------------|
| `/mcp` | MCP protocol endpoint |
| `/health` | Basic health check |
| `/health/live` | Liveness probe |
| `/health/ready` | Readiness probe (checks external dependencies) |
| `/health/started` | Startup probe (for Kubernetes) |
| `/metrics` | Prometheus metrics |

## MCP Tools

| Tool | Description |
|------|-------------|
| `get_current_weather` | Get current weather for a city |
| `get_forecast` | Get weather forecast (1-7 days) |
| `search_locations` | Search for cities |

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

## Configuration

Configuration uses layered TOML files in `config/`:

```
config/
├── default.toml      # Base configuration
├── development.toml  # Dev overrides
└── production.toml   # Prod overrides
```

Environment variables override config values:

```bash
# Override server port
export APP_SERVER_PORT=9000

# Set API key
export WEATHER_API_KEY=your-key

# Set run mode
export RUN_MODE=production
```

## Testing

```bash
# Run all tests
cargo test

# Run with logging
RUST_LOG=debug cargo test -- --nocapture

# Test MCP with inspector
npx @modelcontextprotocol/inspector --url http://localhost:8181/mcp
```

## Docker

```bash
# Build
docker build -f docker/Dockerfile -t rust-mcp-server .

# Run
docker run -p 8181:8181 -e WEATHER_API_KEY=your-key rust-mcp-server

# Alpine variant (smaller)
docker build -f docker/Dockerfile.alpine -t rust-mcp-server:alpine .
```

## Kubernetes

```bash
# Create secret
kubectl create secret generic rust-mcp-server-secrets \
  --from-literal=weather-api-key=your-key

# Deploy
kubectl apply -f k8s/base/

# Production with HPA
kubectl apply -f k8s/overlays/prod/
```

## Project Structure

```
src/
├── main.rs              # Entry point
├── lib.rs               # Library exports
├── config.rs            # Configuration
├── tool/                # MCP tools
├── client/              # REST clients
├── resource/            # MCP resources
├── prompt/              # MCP prompts
├── common/              # Shared types
├── health/              # Health checks
├── observability/       # Metrics, tracing
└── lifecycle/           # Shutdown handling
```

## License

MIT
