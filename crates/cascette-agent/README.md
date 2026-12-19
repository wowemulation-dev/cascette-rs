# cascette-agent

Local HTTP agent service compatible with the Blizzard Agent protocol.

Provides a REST API on port 1120 for managing game product installations,
updates, repairs, and verification.

## Usage

```bash
# Start with default settings (port 1120)
cascette-agent

# Custom port
cascette-agent --port=8080

# Custom database path
cascette-agent --db-path=/path/to/agent.db

# Debug logging
cascette-agent --loglevel=debug
```

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/agent` | Agent info |
| GET | `/game` | List products |
| GET | `/game/{product}` | Product details |
| POST | `/install/{product}` | Start installation |
| POST | `/update/{product}` | Start update |
| POST | `/repair/{product}` | Start repair |
| POST | `/uninstall/{product}` | Start uninstall |
| POST | `/backfill/{product}` | Start backfill |
| GET | `/version` | Version info |
| GET | `/hardware` | System info |
| GET/POST | `/gamesession/{product}` | Game sessions |
| GET/POST | `/download` | Download config |
| GET/POST | `/option` | Product options |
| GET | `/size_estimate` | Install size |
| GET/POST | `/agent/override` | CDN and version-service overrides |
| POST | `/register` | Register a product |
| POST | `/extract/{product}` | Extract files from local CASC storage |
| GET | `/health` | Health check |
| GET | `/metrics` | Prometheus metrics |

Compatibility stubs: `/admin`, `/admin_command` (registered only when
`--allowcommands` is set), `/gce_state`, and `/createshortcut` return HTTP 200
with `{}` and perform no side effects.

## Status

The install, update, repair, uninstall, backfill, extract, and operation queue
paths are implemented. CI runs a mock-Ribbit lifecycle test that drives HTTP
request -> queue -> operation runner -> executor. Full installs against a live
CDN are verified with manual examples.

### Local Security

The agent binds to `127.0.0.1` by default. When bound to a loopback address:

- Requests with a non-loopback `Host` header are rejected with HTTP 403.
- CORS allows only exact `http` or `https` loopback origins
  (`localhost`, `127.0.0.1`, `[::1]`). Substring lookalikes such as
  `localhost.attacker.example` are rejected.
- `GET /agent` returns a per-process `authorization` token. The HTTP handlers
  do not require or verify this token; access control depends on the loopback
  bind and the Host/CORS checks above.

Binding a non-loopback address (for example `0.0.0.0`) disables the Host header
restriction and exposes the API to the network. Add your own network access
control if you do that.

## Configuration

All configuration is passed via environment variables or CLI flags. The flags
mirror the Blizzard Agent command-line interface.

### CLI Flags

| Flag | Default | Description |
|------|---------|-------------|
| `--port` | `1120` | HTTP listen port (fallback: 6881–6883) |
| `--db-path` | platform data dir | Path to the SQLite state database |
| `--bind-addr` | `127.0.0.1` | HTTP bind address |
| `--loglevel` | `info` | Log level (`trace`, `debug`, `info`, `warn`, `error`) |
| `--locale` | `enUS` | Default locale for installations |
| `--patchfreq` | `300` | Patch check interval in seconds |
| `--max-concurrent-operations` | `1` | Maximum concurrent operations |
| `--request-timeout-secs` | `30` | HTTP request timeout in seconds |
| `--version-server-url` | - | Version server URL override |
| `--cdn-hosts` | - | CDN host override, comma-separated |
| `--cdn-path-override` | - | CDN path override |
| `--session` | - | Session ID for launcher communication |
| `--show` | `false` | Show agent window (Windows) |
| `--allowcommands` | `false` | Register `/admin_command` endpoint |
| `--skipupdate` | `false` | Skip self-update check |

### Environment Variables

| Variable | Description |
|----------|-------------|
| `CASCETTE_AGENT_PORT` | HTTP listen port |
| `CASCETTE_AGENT_DB_PATH` | SQLite state database path |
| `CASCETTE_AGENT_BIND_ADDR` | HTTP bind address |
| `CASCETTE_AGENT_LOCALE` | Default locale |
| `CASCETTE_AGENT_LOG_LEVEL` | Log level |
| `CASCETTE_AGENT_PATCH_FREQ` | Patch check interval in seconds |
| `CASCETTE_AGENT_MAX_CONCURRENT` | Maximum concurrent operations |
| `CASCETTE_AGENT_REQUEST_TIMEOUT` | HTTP request timeout in seconds |
| `CASCETTE_AGENT_VERSION_SERVER_URL` | Version server URL override |
| `CASCETTE_AGENT_CDN_HOSTS` | Comma-separated list of CDN host overrides (e.g. `localhost:8000,mirror.example.com`) |
| `CASCETTE_AGENT_CDN_PATH` | CDN base path (default: `tpr/wow`). Override when serving a product with a different path. |
| `CASCETTE_CACHE_DIR` | Directory for protocol metadata cache (Ribbit responses, build/CDN configs). Does **not** cache game archive data. |

> **Note**: `CASCETTE_CACHE_DIR` caches protocol-level metadata only. It does
> not redirect where game archive data is fetched from. To use a local copy of
> game data, see [Local CDN Mirror](#local-cdn-mirror) below.

## Local CDN Mirror

If you have a local copy of CDN data (e.g. on an external drive), you can point
the agent at it using `CASCETTE_AGENT_CDN_HOSTS`. The agent fetches game data
via standard TACT HTTP requests, so any HTTP file server that exposes the flat
TACT directory layout works as a local mirror.

### Mirror Layout

TACT CDN data uses a flat two-level directory structure:

```text
<cdn_path>/
  config/<aa>/<bb>/<hash>
  data/<aa>/<bb>/<hash>
  patch/<aa>/<bb>/<hash>
```

For WoW products the default `cdn_path` is `tpr/wow`. A drive mirror at
`/run/media/user/NGDP/mirrors/cdn.blizzard.com/` would contain:

```text
/run/media/user/NGDP/mirrors/cdn.blizzard.com/tpr/wow/data/00/01/<hash>
/run/media/user/NGDP/mirrors/cdn.blizzard.com/tpr/wow/config/2c/91/<hash>
...
```

### Serving the Mirror

Serve the mirror root with any HTTP file server. Example using Python:

```bash
cd /run/media/user/NGDP/mirrors/cdn.blizzard.com
python3 -m http.server 8000
```

Then start the agent with the mirror as the CDN host:

```bash
CASCETTE_AGENT_CDN_HOSTS=localhost:8000 cascette-agent
```

### Multiple Hosts

Specify multiple hosts as a comma-separated list. The agent tries them left to
right for each request:

```bash
CASCETTE_AGENT_CDN_HOSTS=localhost:8000,cdn.arctium.tools cascette-agent
```

### Fallback Behavior

Override hosts are **prepended** to the Ribbit-advertised endpoint list for both
standard and historical installs. If a file is missing from your local mirror,
the agent automatically falls back to community mirrors and the official Blizzard
CDN. A partial local mirror works without any additional configuration.

### Historical Installs

When installing a specific build by passing `build_config` and `cdn_config` to
`/install/{product}`, the override hosts are also prepended before the community
mirror and official CDN fallback list:

```bash
CASCETTE_AGENT_CDN_HOSTS=localhost:8000 cascette-agent
# POST /install/wow_classic {"build_config": "2c91...", "cdn_config": "c54b..."}
# -> tries localhost:8000 first, falls back to casc.wago.tools, cdn.arctium.tools, official CDN
```

### Non-WoW Products

For products with a different CDN path (e.g. `tpr/bnt001` for the Blizzard
launcher), override the path as well:

```bash
CASCETTE_AGENT_CDN_HOSTS=localhost:8000 \
CASCETTE_AGENT_CDN_PATH=tpr/bnt001 \
cascette-agent
```
