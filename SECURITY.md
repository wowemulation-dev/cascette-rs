# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.2.x   | Yes       |
| < 0.2   | No        |

The project is pre-1.0. Security fixes land on the latest release line.

## Reporting a Vulnerability

Report vulnerabilities through GitHub private vulnerability reporting on the
repository Security tab:

<https://github.com/wowemulation-dev/cascette-rs/security/advisories/new>

Include the affected crate, a description of the issue, and steps to reproduce.
Do not open a public issue for an unpatched vulnerability.

## Security Model

- `cascette-agent` binds to `127.0.0.1` by default. When bound to a loopback
  address it rejects non-loopback `Host` headers and restricts CORS to exact
  loopback origins. The `authorization` token returned by `GET /agent` is
  generated per process but is not enforced by HTTP handlers. Do not bind the
  agent to a non-loopback address without adding network access control.
- Compatibility endpoints `/admin`, `/admin_command`, `/gce_state`, and
  `/createshortcut` are no-op stubs. `/admin_command` is only registered when
  `--allowcommands` is set.
- CDN and Ribbit clients use rustls with the `ring` provider. TLS verification
  is enabled by default.
- TACT keys are handled in `cascette-crypto` and are not written to logs.
- `cascette-containerless` database encryption uses Salsa20 over the database
  file. It provides confidentiality for the stored file but has no
  authentication tag; do not treat it as tamper detection.
- Windows shared memory support in `cascette-client-storage` is not
  implemented. The Unix implementation maps shared memory for local trusted
  processes.
- Tests are run on Linux in CI. Windows and macOS code paths are not covered by
  the default test matrix.

## Dependency Advisories

`cargo deny check` runs in CI. Current ignores are documented in `deny.toml`.
The `rsa` timing advisory (`RUSTSEC-2023-0071`) is accepted because the crate
only verifies signatures and does not perform key generation or private-key
operations.
