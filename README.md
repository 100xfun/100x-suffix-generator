# Suffix Address Generator - Solana Custom Suffix Address Generator

A high-performance Rust web service that generates Solana addresses whose Base58 representation **ends with a specified suffix**. Built on the Axum framework, it automatically maintains an address pool for each configured suffix.

## Features

- **Configurable suffix generation**: Suffixes are read from `config.toml`, supporting multiple suffixes simultaneously (e.g., `x1oo`, `x2oo`)
- **Per-suffix pools**: Pre-generates a batch of addresses for each configured suffix; clients consume addresses on demand by suffix
- **Auto-refill**: Background task automatically refills a pool when it drops below the target size
- **CPU throttling (VM-friendly)**: Serial generation with a forced sleep after each successful hit, preventing sustained CPU saturation
- **Persistent storage**: Uses the sled embedded database with keys partitioned by suffix
- **REST API**: Simple HTTP interface
- **Swagger UI**: Built-in API documentation

## Quick Start

### Prerequisites

- Rust 1.70+
- Cargo

### Install & Run

```bash
git clone <repository-url>
cd 100x-suffix-generator

# Run the service
cargo run
```

The service starts at `http://localhost:5057`

## Getting Addresses

### Fetch one address for a given suffix

The `suffix` parameter is **required** and must be in the configured suffix list, otherwise `400` is returned:

```bash
curl "http://localhost:5057/api/v1/suffix/address?suffix=x1oo"
```

**Response:**
```json
{
  "code": 200,
  "message": "success",
  "data": {
    "id": 1,
    "suffix": "x1oo",
    "public_key": "AGm9DpEaQYHxLKy98WGGoqErJEML9Pf5HySA1ox1oo",
    "private_key": "24vtL5hidJdxFhXPg3M6taaETDwwscLBLBjvoHDdSk4d...",
    "address": "AGm9DpEaQYHxLKy98WGGoqErJEML9Pf5HySA1ox1oo",
    "created_at": "2025-09-18T18:22:27.560460384+00:00"
  },
  "timestamp": 1758220011
}
```

### Query generation status

Returns the available count for each suffix pool:

```bash
curl http://localhost:5057/api/v1/suffix/status
```

**Response:**
```json
{
  "code": 200,
  "message": "success",
  "data": {
    "pool_size": 100,
    "suffixes": [
      { "suffix": "x1oo", "available": 42 },
      { "suffix": "x2oo", "available": 38 }
    ]
  },
  "timestamp": 1758220047
}
```

## API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/v1/suffix/address?suffix=x1oo` | GET | Fetch one pre-generated address for the given suffix (`suffix` missing or not in config → 400) |
| `/api/v1/suffix/status` | GET | Query available count and pool size per suffix |
| `/health` | GET | Health check |
| `/swagger-ui` | GET | API documentation |

## Configuration

Configuration is managed via `config.toml`:

```toml
[server]
host = "0.0.0.0"
port = 5057

[suffix_generator]
# Number of addresses to pre-generate per suffix
pool_size = 100
# Number of addresses to generate per batch
batch_size = 10
# sled database path
db_path = "./data/suffix_addresses.db"
# List of suffixes to pre-generate; add or remove freely
suffixes = ["x1oo", "x2oo"]
# CPU throttle: milliseconds to sleep after each successful address hit (0 = no sleep, full speed)
sleep_ms_after_each = 2000

[rate_limit]
max_requests_per_minute = 10
window_seconds = 60
```

> **Suffixes must use valid Base58 characters** (Base58 excludes `0`, `O`, `I`, `l`). Suffixes containing invalid characters can never match and will cause a startup error.
>
> **Difficulty note**: Each additional Base58 character reduces the hit probability by ~1/58. A 4-character suffix (e.g., `x1oo`) requires roughly 3.4 million attempts on average; the `MAX_ATTEMPTS` cap is 10 million.

## How It Works

1. **Background serial generation**: A maintenance loop is started for each configured suffix, generating keypairs serially
2. **Suffix matching**: Only keypairs whose Base58 address ends with the target suffix are kept
3. **CPU throttling**: After each successful hit, the loop sleeps for `sleep_ms_after_each` ms so the CPU runs intermittently rather than continuously at full load
4. **Auto-refill**: Each suffix pool refills when it drops below `pool_size`; once full, the loop idles
5. **Atomic consumption**: Each address is returned exactly once and removed from the pool on retrieval

## Architecture

- **Layered design**: Clear separation of concerns
- **Async runtime**: Built on Tokio
- **Embedded database**: sled for fast local storage with per-suffix key partitioning
- **RESTful API**: Standard HTTP + JSON
- **OpenAPI docs**: Auto-generated Swagger UI

## Development

```bash
# Check code
cargo check

# Run tests
cargo test

# Format
cargo fmt

# Lint
cargo clippy
```

## License

MIT License - see [LICENSE](LICENSE).
