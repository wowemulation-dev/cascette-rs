# cascette-cache

Multi-layer caching infrastructure for NGDP/CDN content.

## Status

Native cache backends (memory, disk, multi-layer, NGDP-specific) are
implemented and covered by unit tests. The CDN client uses `reqwest` with
endpoint failover, retries, and HTTP range requests. WASM backends
(`LocalStorage`, `IndexedDB`) compile for `wasm32-unknown-unknown` but are not
exercised by browser tests in CI.

## Platform Support

| Platform | Status | Cache Backends |
|----------|--------|----------------|
| Native (Linux, macOS, Windows) | Implemented | Memory, Disk, Multi-layer, NGDP-specific |
| WASM (Browser) | Compile-checked | LocalStorage, IndexedDB |

## Features

### Cross-Platform

- `AsyncCache` trait for a unified cache interface
- Typed cache keys for different NGDP content types
- TTL-based expiration policies
- Cache statistics and metrics
- Memory pooling with NGDP file size classes

### Native Only

- L1 memory cache with LRU eviction and size-based limits
- L2 disk cache with atomic writes and fsync on Unix
- Multi-layer cache with automatic promotion from lower layers on hit
  (`OnHit`, `AfterNHits`, frequency, or age strategies)
- NGDP-specific caches: resolution, content-addressed, BLTE block, archive range
- Validation hooks: MD5 content validation, Jenkins96 hash validation, and
  encoding-key validation (MD5 of encoded bytes)
- Streaming chunk processing with per-chunk validation
- SIMD-optimized hash operations (SSE2, SSE4.1, AVX2, AVX-512)
- CDN integration with endpoint failover, retries, and range requests
- Atomic metrics for hit rates and performance tracking
- Background memory manager using system memory pressure from `sysinfo`

### WASM Only

- LocalStorage cache for small protocol data (~5-10MB browser limit)
- IndexedDB cache for larger content
- Base64 encoding for binary data storage
- Lazy expiration checking on reads

## Cache Backends

| Backend | Use Case | Capacity |
|---------|----------|----------|
| `MemoryCache` | L1 fast access | Configurable, RAM-limited |
| `DiskCache` | L2 persistent storage | Configurable, disk-limited |
| `MultiLayerCacheImpl` | Combined L1/L2 | Both layers |
| `NgdpResolutionCache` | FileDataID resolution | Memory-based |
| `ContentAddressedCache` | Content-keyed storage | Memory-based |
| `BlteBlockCache` | BLTE block caching | Memory-based |
| `ArchiveCache` | Archive range caching | Memory-based |
| `LocalStorageCache` | Protocol responses, configs | ~5-10MB (browser limit) |
| `IndexedDbCache` | Larger content files | ~50MB+ (with user permission) |

## Known Limitations

- Disk cache entries are discovered lazily on access after a restart by probing
  the deterministic path for each key. TTL, creation time, and access counts
  reset for entries that were not touched since restart. Background cleanup only
  observes entries that have been added to the in-memory index.
- `StreamingProcessor::process_stream` returns all chunks in a `Vec`. It does
  not spill chunks to disk or to a cache, so peak memory use is the size of the
  processed content. `max_buffered_chunks` does not truncate the result.
- Memory pool tuning logs recommendations; pool capacities are fixed per size
  class. Memory pressure responses shrink or clear pools.
- Zero-copy entries expose immutable `Bytes`; mutable access is not supported.
- WASM backends have no browser test harness in CI.

## Usage

### Native

```rust
use cascette_cache::{MemoryCache, DiskCache, AsyncCache};
use cascette_cache::key::RibbitKey;
use bytes::Bytes;

// Create memory cache
let cache = MemoryCache::new(100 * 1024 * 1024); // 100MB

// Use with typed keys
let key = RibbitKey::new("versions", "us");
cache.put(key.clone(), Bytes::from("data")).await?;
let data = cache.get(&key).await?;
```

### WASM

```rust
use cascette_cache::{LocalStorageCache, IndexedDbCache, AsyncCache};
use cascette_cache::key::RibbitKey;
use bytes::Bytes;
use std::time::Duration;

// LocalStorage for small protocol data
let ls_cache = LocalStorageCache::new(
    Duration::from_secs(300),  // 5 min TTL
    5 * 1024 * 1024,           // 5MB limit
)?;

// IndexedDB for larger content
let idb_cache = IndexedDbCache::new(
    Duration::from_secs(3600), // 1 hour TTL
    100 * 1024 * 1024,         // 100MB limit
).await?;

// Same trait interface
let key = RibbitKey::new("versions", "us");
ls_cache.put(key.clone(), Bytes::from("data")).await?;
```

## Dependencies

### All Platforms

- `async-trait` - Async trait support
- `bytes` - Reference-counted byte buffers
- `serde` - Serialization
- `cascette-crypto` - Hash functions (MD5, Jenkins96)

### Native Only

- `tokio` - Async runtime (time, sync, io-util features)
- `reqwest` - HTTP client for CDN fetches
- `rustls` - TLS provider for `reqwest`
- `sysinfo` - System memory pressure detection
- `dashmap` - Concurrent hashmap
- `cascette-formats` - NGDP format types

### WASM Only

- `tokio` - Async runtime (sync feature only)
- `web-sys` - Browser API bindings
- `wasm-bindgen` - JS interop
- `wasm-bindgen-futures` - Async JS interop
- `js-sys` - JavaScript types

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../../LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](../../LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

---

**Note**: This project is not affiliated with Blizzard Entertainment. It is
an independent implementation based on reverse engineering by the World of
Warcraft emulation community.
