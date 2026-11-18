# AGENTS.md

Guide for coding agents working in the cascette-rs codebase. Follows the
[agents.md](https://agents.md/) convention: a single Markdown file with the
context an autonomous or assistive coding agent needs to be productive here.
Tool-agnostic; nothing in this file assumes a specific agent runtime.

## Mission

cascette-rs enables consuming and creating builds for World of Warcraft Classic
game clients to allow modding with custom content.

All work must support this goal. Work that does not support this goal is work we
do not perform.

## Project Overview

cascette-rs is a Rust workspace implementing Blizzard's NGDP (Next Generation
Distribution Pipeline) and CASC (Content Addressable Storage Container)
systems. It provides binary format parsers/builders, cryptographic operations,
caching, protocol clients, and a Ribbit server.

- **Rust Version**: 1.98 (MSRV)
- **Edition**: 2024
- **License**: MIT OR Apache-2.0
- **Version**: 0.2.0

## Workspace Structure

```text
crates/
  cascette-crypto          # MD5, Jenkins96, Salsa20, ARC4, TACT key management
  cascette-formats         # Binary format parsers/builders (14 formats) using binrw
  cascette-cache           # Multi-layer caching (memory, disk, WASM)
  cascette-protocol        # Unified TACT/Ribbit/CDN client
  cascette-ribbit          # Ribbit server (HTTP/TCP) - binary crate
  cascette-client-storage  # Local CASC storage (containers, IDX/KMT, LRU, shmem, segments)
  cascette-import          # Community data sources (wago.tools, listfile, TACT keys)
  cascette-metadata        # FileDataID resolution, content categorization, TACT key orchestration
  cascette-installation    # Install, verify, repair pipelines with CDN source
  cascette-maintenance     # Preservation, GC, compaction, repair orchestration
  cascette-containerless   # Turso-backed containerless storage for modern titles
  cascette-proto           # Prost-generated protobuf types for product.db
  cascette-agent           # HTTP REST service on port 1120 - binary crate (WIP)
```

## Core Development Philosophy

### Rust Principles

- **Ownership & Borrowing First**: Use Rust's ownership system for memory safety
- **Zero-Cost Abstractions**: High-level constructs compile to machine code
  without runtime overhead
- **KISS**: Start with simple solutions, optimize when profiling shows need
- **YAGNI**: Don't implement features until needed

### NGDP/CASC Specific Principles

- **Zero-Copy Parsing**: Parse binary formats without unnecessary allocations
- **Stream Processing**: Handle large archives without loading entirely into memory
- **Type Safety**: Use Rust's type system to enforce CASC invariants
- **Async I/O**: Network operations should be async for concurrent downloads

### Supported Product Families

Two product families are relevant for NGDP/CASC operations. All WoW products
share CDN path `tpr/wow`.

**World of Warcraft** (`tpr/wow`):

| Product Code | Description |
|---|---|
| `wow` | Retail (live servers) |
| `wowz` | Retail submission/internal |
| `wow_classic` | Classic progressive (re-runs expansions: TBC, WotLK, Cata, etc.) |
| `wow_classic_era` | Classic Era (stays on original WoW, pre-Burning Crusade) |
| `wow_classic_titan` | Classic WotLK for China (all content tuned for level 80) |
| `wow_anniversary` | Progresses through all Classic releases at a faster pace |
| `wowf` | World of Warcraft: Forever |

**Battle.net**:

| Product Code | CDN Path | Description |
|---|---|---|
| `agent` | `tpr/bnt001` | Battle.net Agent (background updater) |
| `bna` | `tpr/bnt002` | Battle.net Desktop Launcher |
| `bts` | `tpr/bnt004` | Bootstrapper (launcher binary distribution) |

See `docs/src/products.md` for product families, bts resolution, and CDN paths.

## Parallelism

When subtasks are independent, run them concurrently rather than sequentially.
Examples: code review and testing, multiple unrelated bug fixes, documentation
work alongside implementation, parallel research queries. Sequential execution
when parallel is possible wastes wall-clock time.

## Essential Commands

### Quality Gates (REQUIRED before commits)

These commands exactly match the CI workflow in `.github/workflows/ci.yml`.
CI sets `RUSTFLAGS="-D warnings"` globally so that any rustc warning fails
the build. **Always run these locally with the same flags.** Running without
`RUSTFLAGS="-D warnings"` will miss warnings that fail CI.

```bash
# 1. Format check
cargo fmt --all -- --check

# 2. Compilation check (matches CI quick-checks job)
RUSTFLAGS="-D warnings" cargo check --workspace --all-targets

# 3. Clippy (matches CI quick-checks job, no --all-features)
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets

# 4. Tests with default features (matches CI test job)
RUSTFLAGS="-D warnings" cargo nextest run --profile ci --workspace

# 5. Tests with no default features (matches CI test job)
RUSTFLAGS="-D warnings" cargo nextest run --profile ci --no-default-features --workspace

# 6. Documentation build (matches CI docs job)
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# 7. WASM compilation (matches CI wasm job)
RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p cascette-crypto -p cascette-formats
```

Additional checks not in the main CI pipeline:

```bash
# Full quality check including documentation linting
mise run quality

# Dependency audit (separate CI job)
cargo deny check --all-features

# Lint documentation and GitHub Actions
mise run lint
```

**GitHub Actions workflows**: When committing changes to `.github/workflows/`, run `jactionlint` and ensure it passes without warnings or errors. The tool is managed by mise (`jactionlint` on the PATH, or `mise exec -- jactionlint`). It lints the workflows in `.github/workflows/`, composite actions, and `.github/dependabot.yml`.

### Cargo Aliases (defined in .cargo/config.toml)

```bash
cargo fmt-check        # Format check without changes
cargo lint             # Clippy on workspace with all features
cargo test-all         # All tests with all features (uses cargo test)
cargo test-lib         # Library unit tests only (faster)
cargo test-doc         # Doc tests only
cargo docs             # Build documentation
cargo check-all        # Type checking for all targets
cargo build-release    # Release build for workspace

# Nextest test runner (faster than cargo test)
cargo nextest-all      # All tests with all features
cargo nextest-lib       # Library unit tests only
cargo nextest-ci        # CI-optimized test run
cargo nextest-release   # Release-mode testing
cargo nextest-unit      # Unit tests only
cargo nextest-integration # Integration tests only
```

### Profiling and Performance Analysis

```bash
# Install flamegraph tool (managed by mise)
mise use flamegraph
# or: cargo install flamegraph

# Generate flamegraph for benchmarks
cargo flamegraph --bench throughput --output target/flamegraphs/flamegraph.svg -- --bench

# Generate flamegraph for tests
cargo flamegraph --test integration --output target/flamegraphs/flamegraph.svg

# Generate flamegraph for binary
cargo flamegraph --bin cascette-ribbit --output target/flamegraphs/flamegraph.svg -- --help

# Flamegraph outputs are written to target/flamegraphs/
# Open in browser: xdg-open target/flamegraphs/flamegraph.svg
```

### Code Coverage

```bash
# Generate coverage report (lcov format for CI)
cargo llvm-cov nextest --workspace --lcov --output-path lcov.info

# Generate and open HTML coverage report locally
cargo llvm-cov nextest --workspace --html --open
```

**Note**:
Flamegraph outputs are stored in `target/flamegraphs/` and ignored by git.
The workflow uses this stable path for artifact uploads and PR comments.

**Profiling Workflow**:

- Flamegraphs are automatically generated on PRs when commit message contains `[perf]`
- Run profiling manually via: GitHub Actions -> Profiling -> Run workflow
- Benchmark regression detection runs on main branch pushes
- Benchmark results are uploaded as artifacts and compared against baseline

### Running the Ribbit Server

```bash
# Build and run (from project root)
cargo run -p cascette-ribbit

# With TLS support
cargo run -p cascette-ribbit --features tls

# Run benchmarks
cargo bench -p cascette-ribbit
```

### Documentation

```bash
# Build mdBook documentation
mdbook build docs

# Serve locally at http://localhost:3000
mdbook serve docs
```

## Code Conventions

### Error Handling

- **Library crates** (`cascette-crypto`, `cascette-formats`, `cascette-cache`,
  `cascette-protocol`): Use `thiserror` for error types. Never panic.
- **Binary crates** (`cascette-ribbit`): Use `anyhow` for convenience.
- Always provide operation context in errors.

Example error type (from cascette-crypto):

```rust
#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("Invalid key size: expected {expected}, got {actual}")]
    InvalidKeySize { expected: usize, actual: usize },
}
```

### Binary Format Parsing

Use `binrw` crate for all binary formats:

- Parser: `#[derive(BinRead)]` with `#[br(big)]` for big-endian fields
- Builder: `#[derive(BinWrite)]` with `#[bw(big)]` for big-endian fields
- All formats must support round-trip: `parse(build(data)) == data`

Every format needs:

1. Parser (BinRead) - reads binary to Rust structs
2. Builder (BinWrite) - creates binary from Rust structs
3. Round-trip tests - verify parse(build(data)) == data

Example from archive/index.rs:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub encoding_key: Vec<u8>,
    pub size: u32,
    pub offset: u64,
    pub archive_index: Option<u16>,
}
```

### Module Organization

Each crate follows this pattern:

```text
src/
  lib.rs           # Crate root with module declarations and re-exports
  error.rs         # Error types (thiserror for libraries)
  mod.rs           # Module index for subdirectories
  ...
```

### Lint Configuration

Workspace lints in root `Cargo.toml`:

- Clippy groups: `all`, `pedantic`, `nursery`, `cargo` at warn level
- Safety lints: `unwrap_used`, `panic`, `todo`, `unimplemented`, `expect_used`
  at warn with priority 2
- 13 specific allows for practical reasons (binary format casts, async patterns)

### Testing

- Unit tests in `#[cfg(test)]` modules within source files
- Integration tests in `tests/` directories
- Property-based testing with `proptest`
- Benchmarks with `criterion`

## Critical Implementation Details

### NGDP/CASC Uses Big-Endian

Unlike MPQ, NGDP/CASC uses big-endian byte order. Always specify
`#[br(big)]` / `#[bw(big)]` in binrw structs.

### Archive Index Distinction

Three different index formats exist - NEVER confuse them:

1. **CDN archive indices** (`.index` from CDN): Variable-length keys (footer's
   `key_bytes`), 4-byte offsets
2. **Archive-groups** (6-byte offsets): Downloaded from CDN, combines multiple
   indices, uses `offset_bytes == 6` detection
3. **Local storage indices** (`.idx` in Data/): 9-byte truncated keys, 4-byte
   offsets

### CDN URL Pattern

```text
https://cdn.arctium.tools/tpr/wow/{type}/{hash[:2]}/{hash[2:4]}/{hash}
```

Types: `config`, `data` (with `.index` extension for indices), `patch`

**CRITICAL RULE**: If cdn.arctium.tools returns 404, assume the code is wrong,
NOT that the file is missing. The Arctium CDN mirror contains ALL historic
CASC data from WoW 6.x onwards.

If you get 404, check:

1. Hash format (lowercase hex)
2. URL structure (note hash[:2] and hash[2:4] subdirectories)
3. File extension (.index for indices, no extension for data)

### WASM Compatibility

- `cascette-crypto` and `cascette-formats` compile to `wasm32-unknown-unknown`
  and are tested in CI
- WASM target requires: `--cfg getrandom_backend="wasm_js"` (configured in
  `.cargo/config.toml`)
- `cascette-cache` and `cascette-protocol` have WASM-specific dependencies but
  are not yet CI-tested

## Dependencies

### Key Workspace Dependencies

| Dependency | Version | Purpose |
|------------|---------|---------|
| binrw | 0.15 | Binary format parsing/building |
| tokio | 1.49 | Async runtime (full on native, sync on WASM) |
| reqwest | 0.13 | HTTP client (rustls on native, Fetch API on WASM) |
| axum | 0.8 | HTTP server framework (cascette-ribbit) |
| clap | 4.5 | CLI argument parsing (binary crates) |
| anyhow | 1.0 | Application error handling (binary crates) |
| thiserror | 2.0 | Error handling in library crates |
| serde | 1.0 | Serialization with derive |
| flate2 | 1.1 | DEFLATE/zlib compression |
| lz4_flex | 0.12 | LZ4 compression (pure Rust, WASM compatible) |
| prometheus | 0.14 | Metrics (push gateway disabled) |
| tracing | 0.1 | Observability/logging |
| dashmap | 6.1 | Concurrent hashmap |
| rsa | 0.9 | RSA signature verification |
| cms | 0.2 | PKCS#7/CMS signature parsing |

### Test Dependencies

proptest 1.10, criterion 0.8, wiremock 0.6, pretty_assertions 1.4, tempfile
3.24, walkdir 2.5

### Banned Dependencies

From `deny.toml`:

- `openssl`, `openssl-sys` - Use rustls instead
- `aws-lc-rs`, `aws-lc-sys` - Use ring for pure-Rust crypto

### Crate Features

- **cascette-cache**: `metrics` (prometheus), `tracing` (tracing). No defaults.
- **cascette-client-storage**: `local-install` (enables example binaries). No defaults.
- **cascette-containerless**: No feature flags.
- **cascette-crypto**: No feature flags.
- **cascette-formats**: No feature flags.
- **cascette-installation**: `local-install` (enables example binaries). No defaults.
- **cascette-maintenance**: `local-install` (enables example binaries). No defaults.
- **cascette-metadata**: `import` (cascette-import integration). Default: `import`.
- **cascette-proto**: No feature flags.
- **cascette-protocol**: `streaming` (binrw for CDN streaming). No defaults.
- **cascette-ribbit**: `tls` (axum-server, rustls, tokio-rustls). No defaults.

## CI Workflow

7 jobs in `.github/workflows/ci.yml`:

1. **changed-files**: Detects which crates changed
2. **quick-checks**: Format, compilation, clippy
3. **deny**: Dependency security/license audit
4. **test**: MSRV and stable tests (changed crates only)
5. **wasm**: WASM compilation check
6. **docs**: Documentation build with `RUSTDOCFLAGS=-D warnings`
7. **coverage**: Code coverage (non-blocking)

All jobs except coverage must pass for PRs to merge. PRs that fail CI will not
be merged.

## Critical Guidelines

### MUST Follow

1. Handle errors explicitly - No `unwrap()` in library code
2. Run `cargo fmt --all` before committing
3. Fix all clippy warnings - Workspace lints are strict
4. Document public APIs with examples
5. Test binary format edge cases
6. Use semantic versioning
7. Implement both parser and builder for every file format
8. Update `docs/` when changing APIs - Any API change in any crate MUST include
   corresponding updates to `docs/src/`. Code and documentation must stay in sync.

### Forbidden Practices

1. NEVER use `unsafe` without documentation
2. NEVER use `grep` or `find` - Use `rg`
3. NEVER panic in library code - Return Result
4. NEVER log sensitive key data
5. NEVER load entire archives into memory

## Task Completion Checklist

Before marking any task complete, run all Quality Gates from the
"Essential Commands" section above. The minimum set:

1. `cargo fmt --all -- --check`
2. `RUSTFLAGS="-D warnings" cargo check --workspace --all-targets`
3. `RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets`
4. `RUSTFLAGS="-D warnings" cargo nextest run --profile ci --workspace`
5. `RUSTFLAGS="-D warnings" cargo nextest run --profile ci --no-default-features --workspace`
6. `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
7. `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p cascette-crypto -p cascette-formats`
8. API changes documented in `docs/src/`
9. Edge cases documented
10. Decisions recorded with rationale

## Communication and Writing Guidelines

Use Markdown, no emojis.

These guidelines apply to all communication: conversations, documentation,
commit messages, changelogs, and code comments.

### Honesty and Accuracy

All statements must be realistic and factual. Provide honest assessments rather
than making things sound like achievements. Prefer simple factual statements
over posturing.

- Do not glorify, overstate, or exaggerate capabilities
- Describe what actually exists and works, not what might work or is planned
- Avoid "complete" unless every feature is implemented and tested
- Use accurate terms: "working", "functional", "pending", or "planned"
- Clearly state when you do not know something
- Say when you consider something a bad plan rather than avoiding the topic
- Be the devil's advocate when appropriate

### Language Style

- Use simple, direct language
- Write short sentences that state facts
- Remove filler words and subjective qualifiers
- Every sentence should convey necessary information

### KISS and DRY in Documentation and Comments

Apply "Keep It Simple" and "Don't Repeat Yourself" to all written content:

- **One concept, one place**: State each fact once in the most relevant
  location. Cross-reference instead of restating.
- **No synonym lists**: Do not pad bullet lists with items that restate the
  same idea in different words. If two bullets merge into one sentence
  without losing information, they are redundant.
- **No filler sections**: Do not add "Security Considerations", "Future Work",
  or "Conclusion" sections that restate what the document already says
  with generic advice. Only include these if they add information not
  covered elsewhere.
- **Code comments explain why, not what**: Comment on reasoning and
  non-obvious decisions. Do not describe what the code literally does.
- **Prose over bullet lists**: When a section has fewer than 4 items, use a
  sentence or short paragraph instead of a bullet list.

### Avoid These Words in Prose

These restrictions apply to documentation, commit messages, comments, and
conversation. They do not apply when the words are used as programming
language keywords or identifiers.

- Quality descriptors: "robust", "excellent", "comprehensive", "powerful"
- Subjective terms: "clean", "safe", "elegant", "beautiful"
- Unnecessary modifiers: "very", "really", "quite", "extremely"
- Marketing language: "cutting-edge", "state-of-the-art", "modern"

### Git Commits and Tags

Follow the
[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
specification. Apply the same honesty and language rules to commit messages
and tag annotations.

### CASC/NGDP Specific Documentation

When documenting binary formats:

- State exact byte sizes and offsets
- Use hexadecimal for binary values (0x1234)
- Specify endianness (big-endian is NGDP default, note any exceptions)
- Include format version information

### API Documentation

Document public APIs with:

- Brief description of function purpose
- Arguments with their meanings
- Return values and their significance
- Possible errors and when they occur
- Examples for complex usage

## Development Workflow

**New components**:

1. Check reference implementations and docs for related work
2. Planning -> Implementation -> Testing -> Review -> Optimization -> Documentation
3. Record learnings

**Bug fixes**:

1. Check for similar known issues
2. Implementation -> Testing -> Review
3. Record solution

**Quality gate**: All phases complete and cargo checks pass.

## Reference Resources

### Python Reference Implementation

The cascette-py project provides Python reference implementations:

- GitHub: <https://github.com/wowemulation-dev/cascette-py>
- Local: `~/Repos/github.com/wowemulation-dev/cascette-py`

Use for cross-checking Rust implementation behavior and testing edge cases.

### Test Installations

WoW Classic installations at `~/Downloads/battle.net/wow_classic/`:

- 1.13.2.31650, 1.14.2.42597, 1.15.7.63696, 2.5.3.42328, 3.4.3.53788

### Reference Implementations

Local reference projects in `~/Repos/github.com/`. Use these as authoritative
references when implementing CASC/TACT functionality.

**Core CASC Libraries** (format parsing, file extraction):

- `ladislav-zezula/CascLib` - C++ reference implementation. Use for: binary
  format details, algorithm verification, edge cases
- `Marlamin/CascLib` - C# fork with WoW-specific enhancements. Use for:
  encryption keys, root handlers, CDN index parsing, BLTE decoding
- `heksesang/CascLib` - C++17 header-only library. Use for: streaming API design
- `wowdev/TACTSharp` - C# memory-mapped implementation. Use for: performance
  patterns, zero-copy techniques, CDN optimization

**Rust References**:

- `ferronn-dev/rustycasc` - Rust CASC types. Use for: Rust type definitions,
  archive index parsing (note: hardcodes 4-byte offsets)
- `ohchase/blizztools` - Rust CLI for NGDP/TACT. Use for: Ribbit protocol,
  install manifest parsing, async download patterns

**CDN and Distribution Tools**:

- `danielsreichenbach/BuildBackup` - C# CDN backup tool (maintained fork). Use
  for: mirror command reference, CDN failover patterns, parallel downloads,
  archive size caching, resume support
- `Warpten/tactmon` - C++ CDN tracker with Ribbit. Use for: Ribbit protocol
  implementation, CDN monitoring, product tracking
- `WowDevTools/CASCHost` - Local CASC server for modding. Use for: CASC
  building, CDN structure generation

**Data and Export Tools**:

- `wowdev/DBCD` - C# DB2/DBC database reader
- `Kruithne/wow.export` - Node.js/TypeScript export toolkit
- `Marlamin/wow.tools.local` - Local wow.tools implementation

## Search Commands

Always use `rg` (ripgrep), never `grep` or `find`:

```bash
rg "ContentKey"              # Search for symbol
rg --files -g "*.rs"         # List Rust files
rg -g "*.toml" "binrw"       # Search in TOML files
```

## Project Wiki

A MediaWiki instance at `https://wowwiki.k8s.kogito.corp/` is available for
documenting Blizzard NGDP technical details and World of Warcraft Classic
content.

### Accounts

| Account | Username | Password | Purpose |
|---------|----------|----------|---------|
| Admin | `admin` | `Yna8JQnPNvLc` | MediaWiki configuration, skins, extensions |
| Editor | `Danielsreichenbach` | `3wLLUMzResUWE8HWBDcZ` | Content editing (Daniel S. Reichenbach) |

Use the `Danielsreichenbach` account for all content editing. Use `admin` only
for MediaWiki system configuration (skins, extensions, settings).

## Documentation Resources

The `docs/` directory uses mdBook and contains 30 pages about Blizzard's NGDP system:

- `formats/` (12 pages) - encoding, root, install, download, size-manifest, archives,
  archive-groups, tvfs, config-formats, patches, bpsv, format-transitions
- `compression/` (2 pages) - blte, espec
- `encryption/` (1 page) - salsa20
- `protocols/` (3 pages) - cdn, ribbit, ribbit-server
- `client/` (3 pages) - agent, local-storage, caching
- `operations/` (3 pages) - mirroring, launcher-install, references
- `development/` (3 pages) - setup, testing, coding-standards
- `products.md` - supported product families and bts resolution
- `glossary.md` - NGDP/CASC terminology

**Load documentation when:**

- Implementing binary format parsers/builders
- Working with network protocols (Ribbit, CDN)
- Dealing with compression or encryption
- Needing format specifications
- Debugging format compatibility issues

## CDN Mirror Synchronization

The local CDN mirror at `/run/media/danielsreichenbach/NGDP/mirrors/cdn.blizzard.com/`
is populated over HTTPS from `https://tactic.wowemu.dev` by `tools/mirror-tact-from-cdn.sh`.

Workflow:

1. `tools/generate_wow_paths.sh` produces one path list per build in `paths/`,
   named `<product>_<version>_<buildconfig>.txt`. `<buildconfig>` is the first
   8 hex characters of the build config. The build list and config hashes come
   from the cascette-py `wago_builds.db` database; the `build_file_tree` example
   emits the path lists.
2. `tools/mirror-tact-from-cdn.sh` reads every path list, skips files already
   present in the mirror, and downloads the rest in parallel to `.part` files
   that are renamed only after a complete response.

Lines in the path lists that start with `http` (product configs served from
`tpr/configs/data` on the official CDN) are fetched from their own URL and
stored under the URL's path portion.

```bash
# Generate path lists (requires built build_file_tree example)
cargo build --release --example build_file_tree -p cascette-protocol
./tools/generate_wow_paths.sh

# Mirror missing files (16 parallel workers)
./tools/mirror-tact-from-cdn.sh 16
```

Failed downloads are logged to `tools/missing.log`, completed downloads to
`tools/downloaded.log`, and already-present files to `tools/skipped.log`.

## Future Work

### HTTP caching middleware for CDN client

The `cascette-protocol` CDN client has a hand-rolled file cache for individual
config/data downloads, but `download_range()` (used for archive byte-range
fetches) bypasses the cache entirely. This means archive data is re-fetched
from the network on every install run.

Evaluate [`http-cache-reqwest`](https://github.com/06chaynes/http-cache) as a
transparent reqwest middleware replacement. It implements standard HTTP caching
semantics (Cache-Control, ETag, Range/206) and would cover all request types
including byte-range fetches. This would enable offline installs from a warm
cache without a running HTTP server.

## Tooling Configuration

| File | Purpose |
|------|---------|
| `Cargo.toml` | Workspace config, dependencies, lints |
| `Cargo.lock` | Dependency lock file |
| `rust-toolchain.toml` | Rust 1.98, components: rustfmt, clippy, rust-src, rust-analyzer |
| `.cargo/config.toml` | Cargo aliases, rustflags `-D warnings`, WASM getrandom backend cfg |
| `deny.toml` | cargo-deny security/license checks for 6 targets |
| `.mise.toml` | Tool management (actionlint, cargo-deny, cargo-llvm-cov, cargo-nextest, flamegraph, mado, mdbook, rust) |
| `.github/workflows/ci.yml` | CI pipeline (7 jobs) |
| `.github/workflows/profiling.yml` | Profiling and benchmarking workflows |
