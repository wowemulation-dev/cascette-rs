# CDN Content Caching

The `cascette-cache` crate provides multi-layer caching for NGDP/CDN content.
It reduces network bandwidth and latency by caching frequently accessed data
at multiple levels.

## Architecture

```mermaid
graph TD
    A[Application] --> B[Multi-Layer Cache]
    B --> C[L1: Memory Cache]
    B --> D[L2: Disk Cache]
    D --> E[CDN]
    C --> E

    subgraph "Cache Layers"
        C
        D
    end
```

### L1: Memory Cache

In-memory cache with LRU eviction:

- Immediate access for hot data
- Size-based eviction when the memory limit is reached
- TTL-based expiration
- Shared immutable data through `bytes::Bytes`

### L2: Disk Cache

Persistent disk cache for larger datasets:

- Survives application restarts
- Atomic writes with fsync on Unix
- Configurable storage limits
- Asynchronous I/O with tokio

On restart, the in-memory index starts empty. Entries are discovered on first
`get()` by probing the deterministic file path for the key. TTL, creation time,
and access counts reset for entries that are not accessed after restart.
Background cleanup only observes entries that have been added to the in-memory
index.

### Promotion

`MultiLayerCacheImpl::get()` promotes lower-layer hits to L1 according to the
configured `PromotionStrategy`:

- `OnHit` promotes on the first lower-layer hit
- `AfterNHits(n)` promotes after `n` tracked accesses
- `FrequencyBased` promotes when tracked access frequency reaches a threshold
- `AgeBased` promotes after a minimum tracked age
- `Manual` disables automatic promotion; use `promote()`

Promotion copies the value into L1 synchronously in the lookup path.

## NGDP-Specific Caches

The crate provides specialized caches for NGDP content types:

### Resolution Cache

Caches the NGDP resolution chain.

### Content-Addressed Cache

Stores content by its MD5 hash (`ContentKey`) with optional validation on
retrieval and deduplication across builds.

### BLTE Block Cache

Caches individual BLTE blocks for large files, enabling partial file access
without a full download.

### Archive Range Cache

Caches byte ranges from CDN archives. Range requests are coalesced when
supported by the caller.

## Memory Pooling

NGDP files have predictable size distributions. The memory pool uses size
classes optimized for these patterns:

| Size Class | Range | Typical Content |
|------------|-------|-----------------|
| Small | < 16 KB | Config files, small assets |
| Medium | < 256 KB | Most game files |
| Large | < 8 MB | Textures, models |
| Huge | > 8 MB | Large archives, cinematics |

`BackgroundMemoryManager` reads system memory pressure through `sysinfo`. When
pressure exceeds `memory_pressure_threshold`, configured responses shrink pool
retention, clear pools, or log a warning. Pool sizing recommendations from
`tune_pool_size` are logged; capacities remain fixed per size class.

## Content Validation

Validation hooks run when configured by the caller:

- `Md5ValidationHooks` compares `MD5(data)` against `ContentKey`
- `NgdpValidationHooks::validate_jenkins96` compares Jenkins96 hash values
- `NgdpValidationHooks::validate_encoding_key` compares the MD5 of the encoded
  bytes against `EncodingKey`

`ValidationHooks` implementations control whether validation runs and how
failures are recorded.

## SIMD Optimizations

Hash operations use SIMD acceleration when available:

| Instruction Set | Vector Width |
|-----------------|--------------|
| SSE2 | 128-bit |
| SSE4.1 | 128-bit |
| AVX2 | 256-bit |
| AVX-512 | 512-bit |

Runtime CPU detection selects the implementation. Non-x86_64 platforms use
scalar fallbacks.

## Configuration

Actual configuration types are in `cascette_cache::config`:

```rust
MemoryCacheConfig {
    max_entries: 10_000,
    max_memory_bytes: Some(256 * 1024 * 1024),
    default_ttl: Some(Duration::from_secs(3600)),
    ..MemoryCacheConfig::default()
}

DiskCacheConfig {
    cache_dir: PathBuf::from("/var/cache/cascette"),
    max_disk_bytes: Some(10 * 1024 * 1024 * 1024),
    default_ttl: Some(Duration::from_secs(24 * 3600)),
    ..DiskCacheConfig::default()
}
```

Use `MemoryCacheConfig::with_max_memory` and
`DiskCacheConfig::with_max_disk_usage` to set byte limits.

## CDN Integration

The `cdn` module provides a `reqwest`-based CDN client with endpoint failover,
retries, and HTTP byte-range requests:

- `CdnClient::fetch_content`, `fetch_encoding`, and `fetch_config` fetch full
  objects and try configured CDN URLs in order.
- `CdnClient::fetch_archive_range` sends an HTTP `Range` header and accepts
  either `206 Partial Content` or a full `200` response that covers the range.
- Retries use exponential backoff starting at 100 ms (capped by attempt count).
- `CdnBackedCache` wrappers combine a cache with CDN fallback on misses.

The native `CdnClient` requires the `ring` rustls provider. It installs the
provider on construction if none is set.

## Streaming

`StreamingProcessor::process_stream` reads an async reader in fixed-size chunks
and validates each chunk when enabled:

```rust
StreamingConfig {
    chunk_size: 64 * 1024,
    max_buffered_chunks: 16,
    validate_chunks: true,
    min_chunk_size: 1024,
}
```

`process_stream` returns all chunks in a `Vec`. It does not spill chunks to
disk or to a cache, so peak memory use equals the input size.
`max_buffered_chunks` does not truncate the result.

## Metrics

The cache tracks performance metrics:

- Hit rate (L1, L2, overall)
- Miss rate and CDN retry counts
- Eviction counts
- Memory and disk usage
- Validation success and failure rates

## Limitations

- The disk cache index is built lazily after restart; metadata for untouched
  files is not restored.
- Streaming APIs buffer all chunks in memory.
- Memory pool capacities are fixed per size class.
- Zero-copy entries are immutable; `try_mut` returns `None`.
- WASM backends compile for `wasm32-unknown-unknown` but do not have browser
  tests in CI.

## References

- [CDN Architecture](../protocols/cdn.md)
- [BLTE Container](../compression/blte.md)
- [Archives](../formats/archives.md)
- [Local Storage](local-storage.md)
