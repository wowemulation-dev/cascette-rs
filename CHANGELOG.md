# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/)
and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.1] - 2026-12-27

### Fixed

- clippy errors from lints newly enabled in Rust 1.101: missing `since`
  versions on deprecated TVFS items, empty-collection reassignment in the
  encoding builder, items placed after the test module in BLTE
  compression, an `if` expression expressible as a logical `&&` in the
  cache memory monitor, and an eager function call inside `unwrap_or` in
  maintenance repair
- rustdoc redundant explicit link in the size manifest module docs

### Changed

- `cascette-ribbit` and `cascette-agent` set `publish = false`; they are
  distributed as GitHub release binaries instead of crates.io
- tools: build lists resynced; `make_wow_prefix.sh` added; range server
  fixes and the legacy Ribbit option ported from cascette-py;
  `SYNC_BUILDS_PROMPT.md` removed

## [0.3.0] - 2026-12-20

### Added

- ci: release workflow (`.github/workflows/release.yml`) builds
  `cascette-ribbit` and `cascette-agent` archives for Linux x86_64, macOS
  aarch64, and Windows x86_64 on `v*` tags and uploads them to a draft GitHub
  release

- cascette-agent: `GET /agent` returns a per-process UUID `authorization`
  token instead of an empty string

- cascette-client-storage: `validate_indices` example validates every local
  `.idx` file against the hardened V7 reader and round-trips it through the
  builder, verifying that each file keeps its own segment size

- cascette-protocol, cascette-import, cascette-agent: support for the `wowf`
  (World of Warcraft: Forever) product code. `wowf` maps to the `wow` product
  tag, the BlizzTrack provider fetches its builds, and process detection uses
  `Wow.exe` (Windows) / `WoW` (macOS) / `WoW-x86_64` (Linux)

- cascette-installation: `geolocation` module — derives ISO 3166-1 country codes
  and Blizzard CDN region from the OS timezone via `iana-time-zone` and `isocountry`
  crates. Populates `acct-{alpha3}` and `geoip-{alpha2}` tags in `.build.info`
  without network-based GeoIP lookups

- cascette-installation: `TagQuery::apply_geo_defaults()` fills missing
  `account_country` and `geo_ip_country` from timezone detection. Launcher
  overrides take precedence when present

- cascette-agent: install and update pipelines call `apply_geo_defaults()` so
  `.build.info` Tags column includes country segments by default

- cascette-agent: concurrent launcher binary installation during install and
  backfill operations. Resolves `bts` (bootstrapper) product metadata and
  spawns a separate install pipeline for the launcher, sharing the CASC
  container with the game content install

- cascette-protocol: `product_config` module — fetches and parses per-product
  JSON configuration from CDN. Extracts `launcher_install_info` for bootstrapper
  resolution and provides `fallback_product_tag()` for older builds without
  a `ProductConfig` column

- cascette-protocol: `CdnClient::http_client()` accessor for operations outside
  the standard CDN content type URL scheme

- cascette-agent: `resolve_bootstrapper_metadata()` in executor helpers — queries
  `bts/versions` by product tag and `bts/cdns` by geographic region

- cascette-agent: `build_launcher_install_config()` — constructs `InstallConfig`
  for the launcher with `game_subfolder: None` and `"launcher"` extra tag

- cascette-installation: `TagQuery::extra_tags` field for additional manifest
  filter tags beyond platform, architecture, and locale

- cascette-agent: schema v7 migration adds `product_config_hash` column to
  products table

- cascette-installation: `TagQuery` struct for structured tag filtering — replaces
  flat `platform_tags: Vec<String>` + `locale: String` with typed fields for
  platform, architecture, locale, region, speech, and text. `tag_names()` returns
  manifest filter tags; `build_info_tags()` generates the `.build.info` Tags column
  format with `?` group delimiters and `:` config separators matching Blizzard Agent

- cascette-installation: `tag_matched` field on `ArtifactSet` tracks how many
  entries matched the tag query before dedup against local keys

- cascette-installation: `ProgressEvent` variants — `ManifestDownloading`,
  `ManifestComplete`, `LooseFilePhaseStarted`, `LooseFilePhaseComplete`,
  `LayoutWritten` for per-phase progress tracking

- cascette-agent: CDN override environment variables (`CASCETTE_AGENT_CDN_HOSTS`,
  `CASCETTE_AGENT_CDN_PATH`) logged at startup and at metadata resolution time

- cascette-crypto: `salsa20_vector` example — emits a Salsa20 test vector from
  cascette-rs for cross-verification with the C++ `Salsa20Cipher`

- cascette-formats: BLTE cross-verification examples for interop with C++ CascLib —
  `gen_lz4_cross` and `decode_lz4_cross` (LZ4 via lz4_flex both directions),
  `gen_encrypted_blte` and `decode_enc` (encrypted 'E' blocks), and `encrypt_vector`
  (raw Salsa20-encrypted chunk emission)

- cascette-protocol: `build_file_tree` example — walks a CASC build's file tree
  from a build config hash and CDN config hash. Supports local mirror mode
  (`/path/to/mirror tpr/wow`) and online CDN mode (`https://host tpr/wow`).
  `--paths` flag emits one CDN path per tracked file for piping. Archive index
  scanning runs concurrently via `futures::join_all`.

- cascette-formats: size manifest rewrite — dedicated header, entry, builder,
  and error modules replace the previous single-file implementation. Binary
  layout matches wowdev.wiki DS format: 15-byte header, optional tag bitfields,
  9-byte ekey + 4-byte esize entries.

- cascette-agent: README sections for configuration, CLI flags, environment
  variables, local CDN mirror setup, mirror directory layout, fallback behavior,
  historical installs, and non-WoW product path overrides

- cascette-proto: new crate — prost-generated protobuf types from
  `proto_database.proto` matching the Blizzard Agent `product.db` binary format.
  Messages: `Database`, `ProductInstall`, `ProductConfig`, `ProductLanguage`,
  `ProductSettings`, `PatchManifest`, `Uid`. Integration tests against 3 real
  WoW Classic `.product.db` fixtures (1.13.2, 1.14.0, 1.15.2 macOS)

- cascette-containerless: new crate — containerless storage backend for modern
  Blizzard titles. Stores content as loose files with Turso-backed encrypted
  SQLite metadata. Components: `ContainerlessDb`, `loose`, `sparse`, `bgdl`,
  `block_mover`, `eheader`, `product_db`, `residency`, `ContainerlessStorage`

- cascette-import: new crate — importers for community NGDP/CASC reference
  data. Providers: BlizzTrack API, wago.tools TACT keys, WoWDev/TACTKeys text
  format, community FileDataID listfiles. `ImportManager` coordinates all
  providers with configurable refresh schedules

- cascette-installation: new crate — CASC installation, verification, repair,
  and update pipeline. Pipeline stages: classify, download, install, metadata,
  manifests, loose, update (with leeching, patch resolution). Patch application:
  ZBSDIFF1, block-patch, BLTE re-encode. Supporting: CDN source, checkpoint,
  endpoint scorer, layout parsers, community mirror list

- cascette-maintenance: new crate — storage maintenance for local CASC
  installations. GC, compaction (defrag, fill-holes, merger, mover),
  preservation, and repair (data, loose files, KMT markers)

- cascette-metadata: new crate — FileDataID resolution and content
  categorization. `FileDataIdResolver`, `ContentCategorizer`,
  `MetadataOrchestrator` for the installation pipeline

- cascette-agent: new crate — HTTP REST service on port 1120 compatible with
  the Blizzard Agent API. Full axum route table covering all known endpoints.
  State: `InstallationDb` (SQLite), `OperationQueue`, `ProductRegistry`,
  `SizeCache`. Binary: `cascette-agent` with clap CLI

- cascette-crypto: `murmur3_fmix64` for residency fast-path hashing

- cascette-crypto: `armadillo` module for reading Agent.exe Armadillo key files

- cascette-crypto: `generate` module: `generate_tact_key()`,
  `generate_salsa20_iv()` via OS CSPRNG (`getrandom`)

- cascette-crypto: `ChainedKeyProvider` — chain-of-responsibility lookup across
  multiple `TactKeyProvider` backends, matching Agent.exe `KeyGetter::LookupKey`

- cascette-ribbit: `watch` module — file watcher for hot-reload of
  `builds.json` without server restart

- cascette-ribbit: `start_tls_server()` — HTTPS server via `axum_server` with
  ring-backed rustls; `Tls(String)` error variant added to `ServerError`

- cascette-protocol: `download_from_endpoints()` — CDN endpoint failover,
  tries each host in order on failure

- cascette-client-storage: `UpdateSection` — LSM-tree L0 write path for KMT
  with 24-byte `UpdateEntry`, 512-byte `UpdatePage`, and merge-sort flush

- cascette-cache: examples for memory cache, multi-layer cache, and verification

- cascette-formats: `patch_chain` module and `patch_archive/location` module;
  7 format examples (`parse_build_config`, `blte_encoding`, `manifests`,
  `encoding_table`, `root_file`, `archive_index`, `binary_patches`)

- cascette-protocol: examples `cdn_protocol_verification`, `cdn_chain_verification`

- cascette-crypto: examples `crypto_primitives`, `salsa20_encryption`,
  `tact_keyring`, `armadillo_keys`

- cascette-client-storage: `local_verification` example

- docs: Agent HTTP API reference (`client/agent.md`) expanded from stub to full
  endpoint documentation with request/response shapes

- cascette-client-storage: KMT update section for LSM-tree L0 writes
  - 24-byte `UpdateEntry` with hash guard, status byte, and delete markers
  - 512-byte `UpdatePage` (21 entries max) with 4KB sync every 8th page
  - `UpdateSection` with linear search (newest wins), merge-sort flush to
    sorted section via atomic file replacement
  - Lookup searches update section first, then sorted section

- cascette-client-storage: Residency container with KMT V8 file-backed storage
  - 40-byte `ResidencyEntry` with MurmurHash3 fast-path for `is_resident()`
  - Two-pass `scan_keys()` (count then populate) across 16 buckets
  - Batch delete with 10K threshold switching to batch path
  - `mark_span_non_resident(key, offset, length)` for truncation tracking

- cascette-client-storage: Hard link container with TrieDirectory and FD cache
  - `format_content_key_path(ekey)` -> `XX/YY/ZZZZ...ZZZZ` trie path layout
  - LRU FD cache with doubly-linked list eviction
  - Two-phase delete (collect entries with nlink <= 1, then remove)
  - `compact_directory()` validates trie at each depth, removes orphans
  - `query()` returns actual trie lookup result

- cascette-client-storage: Segment allocator for write path
  - Per-bucket `RwLock` array for concurrent KMT access
  - `allocate(size)` tries thawed segments first, creates new if full
  - Freeze/thaw state transitions with MAX_SEGMENTS (0x3FF) enforcement
  - `DynamicContainerBuilder` for configuring containers without breaking API

- cascette-client-storage: Two-phase compaction pipeline
  - Archive merge (between segments) and extract-compact (in-place) modes
  - `CompactionFileMover` with buffered I/O (`min(total >> 17, 16)` buffers)
  - `ExtractorCompactorBackup` crash recovery file (append-only segment list)
  - `validate_spans()` detects overlapping data ranges
  - `plan_archive_merge()` identifies low-utilization frozen segments

- cascette-client-storage: LRU cache shmem integration and eviction
  - `evict_to_target(target_bytes)` evicts from tail until target freed
  - `scan_directory()` removes stale `.lru` files from old generations
  - `for_each_entry(callback)` walks linked list for size accounting
  - `run_cycle()` and `shutdown()` matching Agent.exe `LRUManager::Run`
  - DynamicContainer touches LRU on `read()` and `write()`

- cascette-client-storage: Platform shared memory implementations
  - Unix: `shm_open`/`mmap` with owner-only permissions (0600), `flock`-based
    lock files with 100s timeout, `statfs` network drive detection
  - Windows: Type stubs with path normalization (lowercase, forward slashes,
    resolve `.`/`..`, max 248 bytes)
  - Control block `from_mapped()`/`to_mapped()` serialization for v4/v5
  - PID tracking serialization with slot management

- cascette-client-storage: Truncation tracking wired to residency and index
  - Truncated reads mark affected span non-resident via residency container
  - KMT entry status updated to DATA_NON_RESIDENT (7) via update section
  - Missing archive triggers key removal from container index

- docs: Agent container storage architecture documentation

- docs: Agent IDX/KMT file format documentation

- docs: Agent maintenance operations documentation

- cascette-client-storage crate: Local CASC storage for game installations
  - Bucket-based .idx index files with 18-byte entries, big-endian 9-byte
    truncated encoding keys, and archive location bit-packing
  - Memory-mapped .data archive files with BLTE compression (none, zlib, lz4)
    and compaction support
  - Content resolution pipeline: path/FileDataID -> ContentKey -> EncodingKey
    -> archive location, with DashMap-based caching
  - `Installation` async API for reading and writing files with 30-byte local
    archive header parsing
  - `Storage` multi-installation management with CASC directory structure
    validation (indices, data, config, shmem directories)
  - Shared memory IPC with binrw-serialized messages, platform-specific
    implementations (Windows `CreateFileMapping`, Unix `shm_open`), connection
    tracking, and CASC-compatible shmem file format
  - `BinaryFormatValidator` trait for round-trip testing with batch validation
    runner and property-based testing utilities

- Workspace dependencies: parking_lot 0.12, memmap2 0.9

- cascette-formats: Size manifest format parser and builder
  - Version 1 and 2 support with `SizeManifest`, `SizeManifestHeader`
    `SizeManifestEntry` types
  - Round-trip binary parsing and building via binrw
  - Version 2 adds 40-bit total size field per entry
  - Checksum verification using truncated MD5
  - docs: Added Size manifest documentation (`formats/size-manifest.md`)

- cascette-ribbit crate: Ribbit protocol server
  - HTTP server (axum) with `/{product}/versions`, `/{product}/cdns`
    `/{product}/bgdl` endpoints
  - TCP server with Ribbit v1 (MIME-wrapped with SHA-256 checksums) and v2
    (raw BPSV) protocol support
  - `v1/summary` endpoint listing all available products
  - JSON-based build database with MD5 hash validation
  - Multi-region BPSV response generation (us, eu, cn, kr, tw, sg, xx)
  - CDN configuration with per-region resolution
  - CLI binary (`cascette-ribbit`) with clap argument parsing and env var support
  - Optional TLS support behind `tls` feature flag
  - Contract tests verifying cascette-protocol client compatibility
  - Integration tests for HTTP, TCP v1, and TCP v2 protocols
  - Throughput benchmarks for BPSV generation

- docs: Added Ribbit Server documentation page (`protocols/ribbit-server.md`)

- Workspace dependencies: axum 0.8, tower-http 0.6, axum-server 0.7
  tokio-rustls 0.26, clap 4.5, anyhow 1.0, tracing-subscriber 0.3

- README: Added development section with mise tool version management

- docs: Added `wow_classic_titan` and `wow_anniversary` product codes with
  verified format details from live TACT data

- cascette-protocol crate: NGDP/CASC protocol implementation
  - Unified `RibbitTactClient` with automatic fallback (TACT HTTPS -> HTTP -> Ribbit TCP)
  - TACT client for HTTPS/HTTP queries to `us.version.battle.net`
  - Ribbit TCP client for direct protocol connections on port 1119
  - CDN client for content downloads with range requests and progress tracking
  - CDN streaming module behind `streaming` feature flag with BLTE
    decompression, concurrent chunk downloads, connection pooling with health
    checks, range request optimization, server failover with circuit breakers
    and Prometheus metrics
  - Protocol response caching with configurable TTLs
  - V1 MIME format support with PKCS#7 signature verification
  - Connection pooling and HTTP/2 support via reqwest with rustls
  - Retry policies with exponential backoff and jitter
  - Thread-local buffers and string interning for performance

- cascette-client-storage: Segment reconstruction header support
  - 480-byte header parsed as 16 x 30-byte `LocalHeader` entries (one per
    KMT bucket)
  - Segment header key generation with bucket hash targeting
  - `bucket_hash` function: XOR 9 bytes, `((xor>>4)^xor+seed) & 0xF`
  - Data file path generation (`data.NNN`) and filename parsing
  - `SegmentInfo` with frozen/thawed state tracking and space accounting
  - Segment size constant (1 GiB) and max segment count (1023)

- cascette-client-storage: `StaticContainer` read-only archive container
  - `IndexManager` + `ArchiveManager` for read-only key lookups and data reads
  - Batch `state_lookup` returning `KeyState { has_data, is_resident }` per key
  - Zero-key filtering

- cascette-client-storage: `ResidencyContainer` download tracking
  - In-memory key-level residency tracking (mark/unmark/query/scan)
  - `.residency` token file creation
  - Scanner API for iterating resident keys
  - Empty-product fallback

- cascette-client-storage: `HardLinkContainer` filesystem hard links
  - `test_support` filesystem probe using `casc_hard_link_test_file`
  - `create_link` with 3-retry delete
  - `.trie_directory` token file
  - Zero-key rejection
  - Silent success on file-not-found during remove

- cascette-client-storage: `DynamicContainer` read-write CASC archive container
  - Coordinates `IndexManager` (KMT) and `ArchiveManager` for read/write/remove/query
  - `open` async method loads indices and opens archive data files
  - Truncation detection converts archive bounds errors to `TruncatedRead`
  - `remove_span` with +0x1E offset adjustment

- cascette-client-storage: `.build.info` parser
  - BPSV file parser using `cascette-formats::bpsv` for installation metadata
  - Typed accessors for product, branch, build key, CDN key, version, CDN
    hosts/servers, install key, tags, and Armadillo key
  - Active entry detection via `Active` column

- cascette-client-storage: LRU cache with flat-file doubly-linked list
  - 28-byte header (version, MD5 hash, MRU head/LRU tail indices) and 20-byte
    entries (prev/next index, 9-byte ekey, flags)
  - O(1) touch/evict via hash map + doubly-linked list in flat array
  - Generation-based `.lru` file persistence with MD5 integrity check
  - File naming: 16 hex chars (big-endian 64-bit generation) + `.lru`

- cascette-client-storage: Shmem v4/v5 control block protocol
  - Version 4 (16-byte alignment, 0x150 header) and version 5 (page alignment
    0x154/0x258 header) layout constants
  - Free space table format identifier (0x2AB8) and data size validation
  - PID tracking with state machine (idle/modifying), slot management, recount
    recovery, and generation counter
  - `validate_for_bind` with protocol error strings

- cascette-formats: K-way merge for archive group building via `build_merged`
  - O(N log K) merge of pre-sorted archive indices using binary min-heap
  - Matches the CASC k-way merge algorithm
  - Deduplicates entries across archives, keeping first occurrence

### Changed

- Replaced `jactionlint` with `arbitre` (upstream rename, v3) for
  GitHub Actions workflow linting; `.mise.toml` now declares `arbitre`.

- cascette-cache: `CdnClient` now performs real HTTP requests through `reqwest`
  with endpoint failover, exponential backoff retries, and HTTP Range requests.
  Content, encoding, and config paths use the hex key directly instead of
  hex-encoding it twice. `CdnClient::new` returns `Result` instead of panicking;
  non-retryable client errors (4xx except 408 and 429) fail without retry or
  failover; config hashes are case-normalized before path construction

- cascette-cache: encoding-key validation compares the MD5 of the data against
  the expected `EncodingKey`; automatic promotion from lower layers to L1 is
  implemented for all promotion strategies; memory pressure uses `sysinfo` and
  shrinks pools instead of clearing them; unused-buffer cleanup caps pools at
  `min_pool_size`

- cascette-cache: streaming processes the complete input instead of stopping
  at `max_buffered_chunks` and returning truncated data

- cascette-agent: SQLite access is serialized with a `tokio::sync::Mutex`
  around the turso connection, fixing concurrent transaction panics between
  handlers and the operation runner

- cascette-agent: CORS validates full loopback origins instead of substring
  matching; requests with a non-loopback `Host` header are rejected when bound
  to loopback; `/admin_command` is registered only with `--allowcommands`;
  admin compatibility endpoints are documented as no-op stubs

- dependencies: updated `serde_json` to 1.0.157 (fixes RUSTSEC-2026-0649,
  RUSTSEC-2026-0650, RUSTSEC-2026-0659) and `pin-project-lite` to 0.2.19;
  removed stale `deny.toml` ignores

- docs: updated MSRV references to 1.98, added `CONTRIBUTING.md` and
  `SECURITY.md`, documented actual cache and agent capabilities and limits,
  corrected agent CLI flag names and environment variables

- ci: added `cascette-cache` and `cascette-protocol` to the WASM compilation
  job and added an all-features test step on stable Linux

- tools: `generate_wow_paths.sh` and `verify_mirror_sizes.sh` include the new build
  wow_classic_titan 3.80.2.68943 (1061 builds total); stale per-product build-count
  comments removed from `verify_mirror_sizes.sh`

- tools: `generate_wow_paths.sh` and `verify_mirror_sizes.sh` resynced to the
  wago build database (Generated: 2026-12-14): 22 new builds across `wow`,
  `wow_anniversary`, `wow_classic`, `wow_classic_era`, `wow_classic_titan`,
  and `wowf` (1109 total); corrected the `cdn_config` hash for 5 builds whose
  latest-build config rotated in the database

- cascette-installation: `InstallConfig`, `UpdateConfig`, and `ExtractConfig` use
  `tag_query: TagQuery` instead of `platform_tags` and `locale` fields

- cascette-installation: `.build.info` Tags column now generates multi-config format
  (e.g. `Windows x86_64 US? enUS speech?:Windows x86_64 US? enUS text?`)

- cascette-installation: `.product.db` `LanguageOption` derived from `tag_query`
  speech/text flags instead of hardcoded value

- cascette-installation: loose (install manifest) files download before CASC
  (download manifest) blobs, matching Blizzard Agent phase ordering

- cascette-installation: classification logging shows tag list, tag match counts,
  and `.build.info` tags format

- cascette-ribbit: `AppState::database()` is now `async`, returns
  `Arc<BuildDatabase>` snapshot backed by `RwLock` for hot-reload safety

- cascette-ribbit: `current_seqn()` takes `product: &str` and returns
  per-product `AtomicU64` counter (was a global Unix timestamp)

- cascette-ribbit: BPSV `## seqn = N` line emitted between header row and data
  rows, matching real Blizzard server output (was at end of document)

- cascette-ribbit: benchmark snapshots `Arc<BuildDatabase>` before bench loops
  to avoid lock contention in hot path

- cascette-formats: `ArchiveReader::with_keys` and
  `ArchiveFile::read_blte_at_offset_with_keys` accept `Arc<dyn TactKeyProvider>`
  / `&dyn TactKeyProvider` instead of concrete `TactKeyStore`

- cascette-protocol: `CdnArchiveResolver::with_keys` accepts
  `Arc<dyn TactKeyProvider>` instead of `TactKeyStore`

- Workspace: add members `cascette-agent`, `cascette-containerless`,
  `cascette-import`, `cascette-installation`, `cascette-maintenance`,
  `cascette-metadata`, `cascette-proto`

- Workspace: add dependencies `uuid`, `chrono`, `sysinfo`, `tokio-util`,
  `turso`, `prost`, `prost-types`, `tower`, `http-body-util`, `libc`

- `.mise.toml`: add `protobuf = "latest"` for `protoc` compiler

- `README.md`: document new crate capabilities; note `protoc` as dev dependency

- cascette-formats: TVFS module rewritten to match CascLib/Agent.exe binary
  format. Path table uses recursive prefix tree with 0xFF NodeValue markers
  (folder bit 31 / VFS byte offset). VFS table uses span-based entries
  (span_count + N spans with file_offset, span_length, cft_offset). Container
  file table uses byte-offset addressed fixed-stride entries. All three tables
  now parse real CDN data from WoW Retail, Classic, and Classic Era.

- cascette-formats: Encoding header `ckey_page_size_kb` and `ekey_page_size_kb`
  doc comments clarify Agent.exe `(hi << 8 | lo) << 0xa` encoding and link to
  helper methods

- docs: Encoding format documentation updated to use actual cascette-formats API
  (replaced fictional structs/methods with real `EncodingFile`, `EncodingBuilder`
  usage). Header `unknown` field renamed to `flags`. Builder example fixed to
  use correct field names and types.

- docs: Config format documentation updated with missing build config keys
  (`client-version`, `feature-placeholder`, `feature-use-hardlinks`,
  `no-frame-encoding`, `vfs-N-espec`) and corrected key-value separator
  description to space-equals-space

- cascette-formats: TVFS header `InvalidHeaderSize` error now shows both actual
  and expected values instead of hardcoded "expected 46"

- cascette-formats: TVFS header gains `cft_offs_size()`, `est_offs_size()`, and
  `cft_entry_size()` methods for computing field widths from table sizes,
  matching CascLib's `GetOffsetFieldSize`

- cascette-formats: Renamed fields and constants
  - `EncodingHeader::unk_11` renamed to `flags` (must be 0)
  - `TVFS_FLAG_WRITE_SUPPORT` deprecated, use `TVFS_FLAG_ENCODING_SPEC` (0x02)
  - `TvfsHeader::has_write_support()` deprecated, use `has_encoding_spec()`
  - `constants::INDEX_VERSION` renamed to `LOCAL_IDX_VERSION` to distinguish
    local IDX format (v7) from CDN archive index footer version (0-1)
  - Added doc comments for BLTE `HeaderFlags::Extended` (Avowed-only),
    LZ4 compression format rationale, and `ZLibVariant` codec ID mapping

- **Breaking**: cascette-formats ESpec type model updated to match TACT behavior
  - Renamed `ZLibBits` to `ZLibVariant`, removed `Bits(u8)` variant
  - `ESpec::ZLib` fields changed from `bits: Option<ZLibBits>` to
    `variant: Option<ZLibVariant>` and `window_bits: Option<u8>`
  - `ESpec::BCPack::bcn` changed from `u8` to `Option<u8>` (bare `c` accepted)
  - `ESpec::GDeflate::level` changed from `u8` to `Option<u8>` (bare `g` accepted)

- axum-server uses `tls-rustls-no-provider` feature instead of `tls-rustls` to
  avoid pulling in aws-lc-rs/aws-lc-sys native C dependencies

- tokio-rustls uses `default-features = false` with `ring` feature to avoid
  aws-lc-rs

- deny.toml: Banned aws-lc-rs and aws-lc-sys crates to enforce pure-Rust
  crypto via ring

- deny.toml: Added advisory ignore for RUSTSEC-2025-0134 (rustls-pemfile
  deprecation, pulled in by axum-server 0.7 until upstream updates)

- Updated workspace dependencies:
  - reqwest 0.12 -> 0.13 (using `rustls-no-provider` with ring crypto provider)
  - tokio 1.47 -> 1.49
  - md5 0.7 -> 0.8
  - bytes 1.10 -> 1.11
  - asn1 0.22 -> 0.23
  - prometheus 0.13 -> 0.14
  - proptest 1.9 -> 1.10
  - lz4_flex 0.11 -> 0.12

- Removed unused workspace dependencies: `anyhow`, `mockall`

- Switched rustls crypto provider from aws-lc-rs to ring for WASM compatibility
  (removes aws-lc-sys C dependency from the production dependency tree)

- Renamed `mise.toml` to `.mise.toml` (dotfile convention)

- Updated markdownlint configuration with schema references, cli2 support, and
  relaxed rules for changelog format and table styles

- Updated wiremock dependency from 0.5 to 0.6 (removes unmaintained `instant` crate)

- cascette-cache: Added WASM support with browser storage backends
  - `LocalStorageCache` for small protocol data (~5-10MB browser limit)
  - `IndexedDbCache` for larger content (~50MB+ with user permission)
  - Cross-platform `CacheStats` using millisecond timestamps instead of `Instant`
  - Platform-specific conditional compilation for native-only features
  - Updated README with platform support documentation

- cascette-protocol: Full WASM support for browser-based applications
  - TCP Ribbit protocol conditionally compiled out on WASM (no raw sockets in browsers)
  - TACT HTTP/HTTPS client fully functional on WASM using browser Fetch API
  - CDN client with downloads and progress tracking (non-streaming on WASM)
  - Range request downloader with retry logic using gloo-timers for WASM sleep
  - Cache module uses localStorage on WASM for persistent protocol response caching
  - Platform-specific tokio and reqwest configurations
  - Transport module with WASM-compatible client builder (no pool/timeout settings)
  - Retry module with cross-platform sleep (tokio native, gloo-timers WASM)
  - Error handling adapted for reqwest WASM limitations (no is_connect check)
  - Certificate fetching native-only (requires TCP for Ribbit protocol)
  - Added `UnsupportedOnWasm` error variant for TCP-only endpoints

- Added `.cargo/config.toml` WASM target configuration for getrandom

- Added workspace dependencies: reqwest, url, sha2, digest, rsa, base64, mail-parser
  cms, der, asn1, x509-cert, wiremock

- Updated deny.toml to allow ISC, BSD-3-Clause, and CDLA-Permissive-2.0 licenses
  (used by ring, subtle, and webpki-roots respectively)

### Fixed

- cascette-client-storage: V7 index parsing validates header, sorted-section,
  and update-entry hashes, reads 512-byte update pages with 21 entries per
  page and a minimum `0x7800` update section, accepts `Set` and `Create`
  update statuses and both sorted-hash writer variants, and keeps the loaded
  segment size through save

- cascette-client-storage: KMT V7/V8 parsing validates sorted and update
  headers and hash key sizes; local archive checks validate local header
  checksums

- cascette-formats: BLTE parsing validates header size, flags, and chunk
  checksums; nested Frame chunks expand iteratively without a depth limit;
  the LZ4 block-size range includes `0x400`

- cascette-formats: BPSV parsing accepts leading comments, sequence metadata,
  and legacy typed `##seqn!DEC:4` headers

- cascette-formats: TVFS, encoding, and patch archive parsers validate key
  sizes, header sizes, and non-zero block counts while accepting observed
  format variations

- cascette-formats: keyring config parsing accepts variable key ID and value
  lengths and optional whitespace around `=`; validation rejects duplicate
  key IDs with different values

- cascette-crypto: TACT key parsing accepts 1-16 byte values (zero-padded to
  16 bytes) and rejects conflicting duplicate key IDs

- cascette-protocol: TACT v2 queries use `/v2/summary` and
  `/v2/products/{product}/...` paths, with `/v2/products/summary` fallback

- cascette-cache: `StreamingProcessor::process_stream` no longer truncates
  input larger than `max_buffered_chunks * chunk_size`; all chunks are returned

- cascette-cache: encoding-key validation no longer reports success for any
  non-empty key and data

- cascette-agent: lifecycle integration test registers the product before
  install and runs in the default test suite instead of being ignored

- cascette-installation: tag filtering now includes locale and content-type tags
  (`enUS`, `speech`, `text`), preventing oversized downloads that ignored locale

- cascette-installation: `bytes` field on `ProgressEvent::FileComplete` set
  correctly from download result instead of on `FileDownloading`

- cascette-agent: `build_install_config` and `build_update_config` construct
  `TagQuery` with locale and region instead of appending locale to platform tags

- cascette-formats: broken intra-doc link `[SizeHeader]` in `size/mod.rs` now
  uses the full path `[crate::size::SizeHeader]` so `RUSTDOCFLAGS=-D warnings`
  passes across all render contexts

- cascette-formats: hex literal in size header test corrected from
  `0x0123_4567_89` to `0x0001_2345_6789` to satisfy `unusual_byte_groupings`

- tests: resolve five clippy violations across integration test files
  (`format_push_string`, `needless_collect`, `redundant_clone`,
  `assertions_on_constants`); update `test_resolve_metadata_with_overrides`
  assertion to match the prepend behavior introduced in the prior fix

- cascette-agent: CDN override hosts are now prepended to Ribbit-advertised
  endpoints instead of replacing them; both standard and historical installs use
  the same fallback chain (overrides → community mirrors → official CDN)

- cascette-agent: in-flight operations (`initializing`, `downloading`,
  `verifying`) are reset to `queued` on startup so interrupted installs resume
  after an agent restart

- cascette-agent: progress tracking now sets `phase = "downloading"` when a
  file transfer begins

- cascette-protocol: `download_range()` retries with `RetryPolicy` and handles
  416 (range not satisfiable), 429 (rate limited), and 5xx responses

- cascette-formats: ESpec CDN test fixtures (50 representative strings from
  Classic Era, Classic, and Retail encoding files) with manifest.json metadata

- cascette-formats: Integration tests for ESpec parsing against real CDN data
  (14 tests covering 4-byte IV, 8-byte IV, mixed encryption, shorthand forms,
  MPQ variant, round-trip, and validation)

- cascette-formats: Download manifest CDN test fixture (Classic Era V1, truncated
  to 100 entries) with manifest.json metadata

- cascette-formats: Install manifest CDN test fixtures (Classic Era V1, Classic
  4.4.0 V1) with manifest.json metadata

- cascette-formats: Integration tests for download manifest parsing against real
  CDN data (7 tests covering V1 parsing, tags, tag types, round-trip, validation)

- cascette-formats: Integration tests for install manifest parsing against real
  CDN data (10 tests covering V1 parsing, tags, entries, round-trip, cross-product)

- cascette-formats: Root file CDN test fixtures (Classic Era V1, Retail V2
  extended header) downloaded via cascette-py, with manifest.json metadata

- cascette-formats: Integration tests for root file parsing against real CDN data
  (11 tests covering V1/V2 parsing, content/locale flags, records, lookups)

- cascette-formats: Suffix array-based bsdiff patch creation in `ZbsdiffBuilder`
  - `build()` / `build_optimized_patch()` using `divsufsort` for suffix array
    construction, implementing the Percival bsdiff algorithm
  - Produces near-optimal ZBSDIFF1 patches with three separate zlib-compressed
    blocks (control, diff, extra)
  - New `suffix` module with binary search on suffix array, forward/backward
    extension, and overlap resolution
  - CDN fixture round-trip tests: build patch from old->new, apply, verify
    output matches expected; parse CDN patch, rebuild bytes, verify byte-identical
    and application-correct

- cascette-formats: ZBSDIFF1 CDN test fixtures (5 triplets from WoW Classic)
  downloaded via cascette-py, with manifest.json metadata

- cascette-formats: CDN archive index test fixtures (3 files from WoW Classic Era
  and StarCraft 2) with manifest.json metadata

- cascette-formats: Integration tests for CDN archive index parsing (9 tests
  covering parsing, footer integrity, entry counts, TOC consistency, round-trip
  building, and binary search against real CDN data)

- cascette-formats: CDN patch manifest test fixtures (3 files from WoW Classic
  Era, WoW Retail, and StarCraft 2) with manifest.json metadata

- cascette-formats: Integration tests for patch archive parsing against real CDN
  data (9 tests covering parsing, header fields, encoding info, known entry
  counts, block sort validation, decoded sizes, flatten entries, and round-trip)

- cascette-formats: Block-based data types for patch archive format
  (`PatchBlock`, `PatchFileEntry`, `FilePatch`, `PatchArchiveEncodingInfo`)

- cascette-formats: TVFS CDN test fixtures (3 products: WoW Retail, Classic,
  Classic Era) with .bin (decompressed) and .blte (raw) files, plus
  manifest.json metadata

- cascette-formats: Integration tests for TVFS parsing against real CDN data
  (10 tests covering parsing, header fields, EST table, table offsets, entry
  counts, round-trip, BLTE loading, file paths, VFS-CFT references, and CFT
  entry size validation)

- cascette-formats: Encoding CDN test fixtures (2 truncated files from WoW
  Classic Era and WoW Classic, 2 pages each) with manifest.json metadata

- cascette-formats: Integration tests for encoding file parsing against real
  CDN data (14 tests covering header fields, page size shift encoding, ESpec
  table, CKey/EKey page entries, page index sorting, page checksums, round-trip,
  byte-exact round-trip, CKey/EKey lookups, batch lookup, data size calculation)

- cascette-formats: BuildConfig typed accessors for all Agent.exe build config
  keys: `build_file_db()`, `client_version()`, `chunk_entries()`,
  `feature_use_hardlinks()`, `feature_placeholder()`, `install_high_ver()`,
  `key_layout_index_bits()`, `key_layout_entries()`, `no_frame_encoding()`,
  `vfs_espec()`, `vfs_root_espec()`

- cascette-formats: Build config CDN test fixtures (3 files from WoW Classic
  Era, WoW Classic, and WoW Retail) with manifest.json metadata

- cascette-formats: Integration tests for build config parsing against real CDN
  data (14 tests covering parsing, required fields, metadata, build UIDs, hash
  format, sizes, feature flags, VFS entries, partial priority, validation,
  round-trip, dual-hash format, raw accessor)

- cascette-formats: `KeyringConfig` type for parsing, building, and validating
  keyring config files (`key-{ID} = {VALUE}` format). Supports key lookup by
  hex string or u64 ID with case-insensitive matching.

- cascette-formats: Keyring config CDN test fixtures (WoW Retail 1 entry,
  Overwatch 2 63 entries, Call of Duty 1 entry) with manifest.json metadata

- cascette-formats: Integration tests for keyring config parsing against real
  CDN data (16 tests covering parsing, validation, entry values, hex/u64
  lookups, round-trip for all three products)

- cascette-formats: Patch archive header hash verification via
  `PatchArchive::header_region_size()`, `compute_header_hash()`, and
  `verify_header_hash()`. Validates that MD5 of the header region (fixed header,
  extended header, and block table) matches the CDN content key.

- cascette-formats: Patch Index (`patch_index/`) module for the block-based
  format referenced by build config `patch-index` key. Parses header with block
  descriptors, block type 2 entries (source/target EKey pairs with sizes), and
  block type 8 extended entries. Builder produces CDN-matching 3-block layout.
  Distinct from patch archive `.index` files which use the standard CDN archive
  index format.

- cascette-formats: Patch Index CDN test fixtures (WoW Classic Era, WoW Classic,
  WoW Retail) downloaded via cascette-py with manifest.json metadata

- cascette-formats: Integration tests for Patch Index parsing (12 tests covering
  header fields, known entry counts, key validation, size validation, suffix
  offset, unique patch keys, block 2/8 consistency, queries, round-trip, block
  size verification)

- cascette-client-storage: KMT v8 hash guard now computed via Jenkins
  hashlittle on 33 bytes (`entry[4..37]`, seed 0, OR `0x80000000`).
  Previously used simple XOR which produced incorrect guards.

- cascette-client-storage: Reconstruction header `checksum_a` computed via
  Jenkins hashlittle on first 22 bytes with seed `0x3D6BE971`. Previously zeroed.

- cascette-client-storage: Reconstruction header `checksum_b` computed via
  XOR accumulation over first 26 bytes with rotating 4-byte index
  `(base_offset + i) & 3`. Previously zeroed.

- cascette-formats: BLTE encryption validation: reject single-chunk encrypted
  files (`SingleChunkEncrypted` error) and nested encryption (`NestedEncryption`
  error). Builder now forces multi-chunk header for encrypted content and always
  prepends inner compression mode byte.

- cascette-formats: BLTE IV size validation: accept 4 or 8 byte IVs (matching
  TACTSharp and CascLib). Previously only 4-byte IVs were accepted.

- cascette-crypto: Salsa20 cipher accepts 4 or 8 byte IVs. 4-byte IVs are
  zero-padded to 8 bytes; 8-byte IVs are used directly.

- cascette-formats: `build_partial_priority()` parsed incorrectly for real CDN
  data. Joined values and split on commas, but CDN format uses space-separated
  `HASH:PRIORITY` tokens. Now iterates parsed values directly.

- cascette-formats: `BuildConfig::validate()` rejected configs with boolean
  flags (`feature-placeholder = true`, `no-frame-encoding = 1`) because
  non-digit non-hash values failed validation. Now skips feature flags, espec
  strings, key-layout entries, chunk entries, and other non-hash fields.

- cascette-formats: Removed typo key `build-playbuild-installer` from
  `BuildConfig::build()` output ordering

- cascette-formats: Patch archive rewritten from incorrect flat-entry model to
  block-based format matching real CDN data. Previous implementation used flat
  entries with null-terminated compression strings and rejected extended headers
  (flag 0x02), making it unable to parse any real CDN patch manifest. New
  implementation parses block table, file entries with uint40 decoded sizes,
  and per-file patch lists with 0x00 sentinel termination

- cascette-formats: Patch archive extended header support. Parses encoding CKey,
  encoding EKey, decoded/encoded sizes, and length-prefixed ESpec string when
  flags bit 1 (0x02) is set. All known CDN patch manifests use this flag

- cascette-formats: Patch archive block sort validation added via
  `validate_block_sort_order()`

- cascette-formats: Patch archive key size validation relaxed from exactly 16 to
  the valid range 1-16

- cascette-formats: ESpec encryption IV parsing accepts 1-8 bytes instead of
  exactly 4. CDN data shows Classic uses 4-byte IVs, Retail uses 8-byte IVs
  (99.8% of encrypted entries). Previous parser rejected all Retail IVs.

- cascette-formats: ESpec block table rejects multiple variable (`*=`) blocks,
  matching Agent.exe validation

- cascette-formats: ESpec block table shorthand form `b:256K*=z` (without braces)
  now parses, matching CDN production data

- cascette-formats: Encoding header validation rejects zero page sizes, matching
  Agent.exe behavior

- cascette-formats: Root content flags corrected to match CascLib/TACTSharp/wiki
  (10 of 12 values were wrong). Added X86_32 and X86_64. Removed NO_TOC_HASH.

- cascette-formats: Root locale flags corrected (PTBR, ITIT, RURU had wrong
  values). Added missing locales: enCN, enTW, esMX, ptPT.

- cascette-formats: Root default magic changed from MFST to TSFM to match real
  WoW output (CascLib `CASC_WOW_ROOT_SIGNATURE = 0x4D465354`)

- cascette-formats: Root extended header size handling fixed. Read/write now
  handle padding conditionally based on header_size field.

- cascette-formats: Root version detection accepts extended header version 1
  (matches CascLib and TACTSharp behavior). Maps to V2 block format.

- cascette-formats: Root name hash normalization corrected from forward slashes
  to backslashes, matching CascLib `NormalizeFileName_UpperBkSlash`

- cascette-formats: Root name hash word swap removed. Returns `(pc << 32) | pb`
  directly, matching CascLib `CalcNormNameHash`

- cascette-formats: Download `flag_size` validation added. Rejects flag_size > 4
  in both `DownloadHeader::validate()` and `DownloadManifestBuilder::with_flags()`,
  matching Agent.exe behavior

- cascette-formats: Install V2 extended header support. `InstallHeader` now reads
  and writes 6 additional bytes for V2 (content_key_size, entry_count_v2,
  v2_unknown). V1 computes content_key_size as `ckey_length + 4`

- cascette-formats: ZBSDIFF1 header endianness corrected from big-endian to
  little-endian, matching the original bsdiff format

- cascette-formats: ZBSDIFF1 control block integer encoding corrected from
  two's complement (`i64::from_be_bytes`) to sign-magnitude (`offtin`/`offtout`),
  matching the bsdiff format where bit 63 is sign, bits 0-62 are magnitude in
  little-endian order

- cascette-formats: CDN archive index `ekey_length` validation relaxed from 9-16
  to the valid range 1-16

- cascette-formats: CDN archive index `element_count` doc comment corrected from
  "number of chunks" to "number of entries". Verified against real CDN data.

- cascette-formats: `ArchiveIndex::build()` fixed to compute chunk count from
  entries instead of using `element_count` directly as chunk count

- cascette-formats: `EXPECTED_KEY_SIZE` renamed to `TYPICAL_TRUNCATED_KEY_SIZE`
  with doc comment clarifying it is the common local IDX value, not an enforced limit

- cascette-client-storage: Directory structure corrected to match CASC specification.
  CASC creates five subdirectories: `data/` (dynamic container with
  .idx, .data, shmem temp, LRU, KMT files), `indices/` (CDN index cache)
  `residency/` (residency tracking DB), `ecache/` (e-header cache), and
  `hardlink/` (hard link container trie). Removed incorrect `config/` and
  `shmem/` directories. Build/CDN configs are stored inside the dynamic
  container, not in a separate directory. Shared memory uses named kernel
  objects + a temp file in `data/`, not a `shmem/` directory.

- cascette-client-storage: `IndexEntry.size` field was serialized as
  little-endian but the format uses big-endian for all 18-byte
  entry fields (verified via CascLib `ConvertBytesToInteger_BE`)

- cascette-client-storage: `KmtEntry` was a fabricated 16-byte LE struct
  that did not match the format. The KMT file format is identical to IDX
  v7 (same 18-byte entries, same guarded blocks). `KmtEntry` is now a
  re-export of `IndexEntry`

- cascette-formats: Archive group builder wrote entry fields in wrong order
  (key, offset, size instead of key, size, offset), causing round-trip
  parse failures through `ArchiveGroup::parse`

- cascette-formats: Install tag bit mask used LSB-first bit ordering
  (`1 << offset`) instead of MSB-first (`0x80 >> offset`). This caused
  incorrect file-to-tag associations when parsing real install manifests.
  Verified against WoW Classic agent manifest data

- cascette-protocol: `ReqwestHttpClient::with_cdn_servers` missing
  `ensure_crypto_provider()` call, causing panic when creating reqwest
  client with rustls-no-provider configuration

- cascette-formats: 6 format issues fixed based on CASC binary comparison
  - Encoding entry parsing now uses dynamic key sizes from header
    (`ckey_hash_size`, `ekey_hash_size`) instead of hardcoded 16 bytes
  - TOC hash algorithm corrected to `MD5(toc_keys || block_hashes)[:hash_bytes]`
    (was `MD5(toc_keys)[8:16]`). Per-block MD5 hashes now computed and written.
    Archive group builder fixed to use last key per block (was first)
  - Archive index builder uses configurable field sizes (`key_size`
    `offset_bytes`, `size_bytes`) instead of hardcoded 16/4/4. Binary search
    and TOC validation compute records-per-block from footer fields
  - TVFS container table reads `ekey_size` bytes from header instead of
    hardcoded 9. `ContainerEntry.ekey` changed from `[u8; 9]` to `Vec<u8>`
  - TVFS EST (Encoding Spec Table) now parsed when `TVFS_FLAG_ENCODING_SPEC`
    flag is set. Added `EstTable` type with null-terminated string parsing
  - Batch encoding lookups added: `batch_find_encodings`
    `batch_find_all_encodings`, `batch_find_especs` using sort-and-merge
    algorithm/`BatchLookupEKeys`

- cascette-formats: ESpec parser gaps fixed to match TACT behavior
  - GDeflate level range corrected from [1,9] to [1,12]
  - Window bits minimum lowered from 9 to 8
  - BCPack BCn range validation added ([1,7])
  - Added `InvalidBcn(u8)` error variant
  - ZLib 3-parameter syntax supported (`z:{level,variant,window_bits}`)

- docs: Removed binary verification sections from 13 documentation files

- cascette-formats: Corrected download manifest binary layout documentation
  - All versions use entries-then-tags order (not tags-then-entries for V2+)
  - Removed incorrect version-specific layout branching in parser/builder
  - Fixed header size calculation in tests (12 bytes for V2, not 11)

- docs: Fixed download manifest File Structure diagram to show correct order

- cascette-protocol: Fixed "No provider set" error in tests by adding rustls dev-dependency
  to provide crypto provider for reqwest with rustls feature

- Fixed reqwest feature from invalid rustls-tls to rustls in Cargo.toml

- cascette-protocol: Wired up `streaming` feature gate for CDN streaming module
  - Moved `cdn_streaming/` to `cdn/streaming/` for correct module path resolution
  - Added `streaming` feature with optional `binrw` dependency
  - Fixed `ArchiveIndex` API usage (`find_entry` instead of HashMap indexing
    `size` instead of `compressed_size`)
  - Fixed rand 0.10 API (`RngExt` trait instead of `Rng`)
  - Added crypto provider initialization in `ReqwestHttpClient::new`
  - Fixed CDN server count assertions in config tests
  - Removed ~208 redundant per-item `#[cfg(feature = "streaming")]` annotations
    (module-level gate is sufficient)

- cascette-formats: Fixed 4 format parser bugs found via CASC comparison
  - EKey page padding detection uses `espec_index == 0xFFFFFFFF` sentinel
    matching CASC, with zero-fill fallback for backward compatibility
  - Root V4 content flags widened to `u64` and parsed with
    `ContentFlags::read_v4`/`write_v4` for 5-byte (40-bit) flags instead
    of truncating to `u32`
  - Root version detection heuristic tightened to check version field against
    known values (2..=4) instead of `< 10`
  - EKey entry proptest size assertion corrected (36 -> 25 bytes), added
    missing `#[test]` annotations to 7 proptest macro functions

- cascette-formats: Added format validation matching CASC constraints
  - `EncodingHeader::validate` checks all 8 header fields (version, flags,
    ckey/ekey hash sizes, page counts, espec block size)
  - `ESpecTable::parse` rejects empty strings and unterminated data
  - Install manifest V2 support with per-entry `file_type` byte
  - `IndexFooter::validate_file_size` checks expected vs actual file size
  - `PatchArchiveHeader` flag bit interpretation with `is_plain_data` and
    `has_extended_header`; rejects unsupported extended header flag
  - `TvfsFile::parse` and `load_from_blte` call `header.validate`

### Infrastructure

- Added .config/nextest.toml with default, ci, and release profiles

- Added cargo aliases for nextest workflows in .cargo/config.toml

- Updated CI to use cargo nextest run --profile ci instead of cargo test

- Added .github/workflows/profiling.yml for flamegraph generation

- Added flamegraph and perf data paths to .gitignore

- Updated all documentation to use nextest instead of cargo test

- Added performance profiling section to testing documentation

## [0.2.0] - 2026-01-20

### Breaking Changes

- **MSRV increased from 1.86.0 to 1.92.0** - Required for new language features and
  clippy lints

### Changed

- Adopted Rust 1.92.0 language features:
  - Let-chains for cleaner conditional logic
  - `std::io::Error::other` for error construction
  - `.is_multiple_of` for divisibility checks
  - `usize::midpoint` for overflow-safe averaging
  - `#[default]` attribute on enum variants
- Updated code to satisfy new clippy lints in Rust 1.92.0

## [0.1.0] - 2026-01-15

### Added

- Rust 2024 workspace with MSRV 1.86.0
- cascette-crypto crate: MD5, Jenkins96, Salsa20, ARC4 implementations
- cascette-cache crate: Multi-layer caching for NGDP/CDN content
  - Memory cache with LRU eviction and size-based limits
  - Disk cache with fsync durability and atomic writes
  - Multi-layer cache combining L1 memory and L2 disk
  - NGDP-specific caches: resolution, content-addressed, BLTE block, archive range
  - Validation hooks for MD5, Jenkins96, and TACT key verification
  - Zero-copy data structures with reference counting
  - Streaming interfaces for large file handling
  - SIMD-optimized hash operations (SSE2, SSE4.1, AVX2, AVX-512)
  - Memory pooling optimized for NGDP file size classes
  - CDN integration with retry logic and range requests
- cascette-formats crate: Binary format parsers and builders for NGDP/CASC
  - BLTE: Block Table Encoding format with compression (ZLib, LZ4) and encryption
  - BPSV: Blizzard Pipe-Separated Values for version and config data
  - Archive: Archive index and data file operations for CDN content storage
  - Encoding: Content key to encoding key mappings
  - Root: Root file format mapping paths/FileDataIDs to content keys (V1-V4)
  - Install: Install manifest format for file tagging and selective installation
  - Download: Download manifest format for priority-based streaming (v1/v2/v3)
  - Config: Build and CDN configuration file formats
  - ESpec: Encoding specification format
  - TVFS: TACT Virtual File System manifest format
  - Patch Archive: Differential patch manifest format
  - ZBSDIFF1: Zlib-compressed binary differential patches
- TACT key management with TactKeyProvider trait for custom backends
- Workspace-level clippy lints for code quality
- Documentation framework using mdBook with Mermaid diagram support
- CI workflow with quality checks (fmt, clippy, test, doc, WASM)
- WASM compilation support for cascette-crypto (wasm32-unknown-unknown)
- Project introduction explaining wowemulation-dev goals and modern client focus
- Glossary of NGDP/CASC terminology with MPQ equivalents for newcomers
- Format documentation: encoding, root, install, download, archives, archive
  groups, TVFS, config formats, patches, BPSV, format transitions
- Compression documentation: BLTE container format, ESpec encoding specs
- Encryption documentation: Salsa20 stream cipher
- Protocol documentation: CDN architecture, Ribbit protocol
- Client documentation: Battle.net Agent, local CASC storage
- Operations documentation: CDN mirroring, reference implementations
- Community CDN mirrors list (Arctium, Wago, wow.tools)

### Changed

- Updated dependencies: tempfile 3.21→3.24, proptest 1.7→1.9, criterion 0.7→0.8
- Added workspace dependencies: bytes, dashmap, async-trait, futures, prometheus, tracing
- Removed keyring and file-store features from cascette-crypto for WASM compatibility
- Key loading functions now accept string content instead of file paths
- cascette-formats uses lz4_flex (pure Rust) instead of lz4 (C wrapper) for WASM compatibility

### Fixed
