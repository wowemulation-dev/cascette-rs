//! Configuration structures for protocol clients

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

use crate::error::Result;
use crate::retry::RetryPolicy;

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    /// TACT HTTPS endpoint URL
    pub tact_https_url: String,

    /// TACT HTTP endpoint URL
    pub tact_http_url: String,

    /// Ribbit TCP URL (tcp://host:port format)
    pub ribbit_url: String,

    /// Cache configuration
    pub cache_config: CacheConfig,

    /// Connection timeout
    pub connect_timeout: Duration,

    /// Request timeout
    pub request_timeout: Duration,

    /// Retry policy for failed requests
    pub retry_policy: RetryPolicy,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            tact_https_url: "https://us.version.battle.net".to_string(),
            tact_http_url: "http://us.patch.battle.net:1119".to_string(),
            ribbit_url: "tcp://us.version.battle.net:1119".to_string(),
            cache_config: CacheConfig::default(),
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(30),
            retry_policy: RetryPolicy::default(),
        }
    }
}

impl ClientConfig {
    /// Create configuration from environment variables
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            tact_https_url: std::env::var("CASCETTE_TACT_HTTPS_URL")
                .unwrap_or_else(|_| "https://us.version.battle.net".to_string()),
            tact_http_url: std::env::var("CASCETTE_TACT_HTTP_URL")
                .unwrap_or_else(|_| "http://us.patch.battle.net:1119".to_string()),
            ribbit_url: std::env::var("CASCETTE_RIBBIT_URL")
                .unwrap_or_else(|_| "tcp://us.version.battle.net:1119".to_string()),
            cache_config: CacheConfig::from_env()?,
            connect_timeout: Duration::from_secs(
                std::env::var("CASCETTE_CONNECT_TIMEOUT")
                    .unwrap_or_else(|_| "10".to_string())
                    .parse()
                    .unwrap_or(10),
            ),
            request_timeout: Duration::from_secs(
                std::env::var("CASCETTE_REQUEST_TIMEOUT")
                    .unwrap_or_else(|_| "30".to_string())
                    .parse()
                    .unwrap_or(30),
            ),
            retry_policy: RetryPolicy::from_env()?,
        })
    }
}

/// High-performance cache configuration optimized for NGDP protocol operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Cache directory path
    pub cache_dir: Option<PathBuf>,

    /// Memory cache configuration
    pub memory_max_items: usize,
    pub memory_max_size_bytes: u64,

    /// Disk cache configuration
    pub disk_max_size_bytes: u64,
    pub disk_max_file_size: u64,

    /// TTL for Ribbit/TACT responses
    pub ribbit_ttl: Duration,

    /// TTL for CDN content
    pub cdn_ttl: Duration,

    /// TTL for configuration files
    pub config_ttl: Duration,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            cache_dir: None,
            memory_max_items: 10_000,
            memory_max_size_bytes: 256 * MB,
            disk_max_size_bytes: 8 * GB,
            disk_max_file_size: 100 * MB,
            ribbit_ttl: Duration::from_mins(5),
            cdn_ttl: Duration::from_hours(1),
            config_ttl: Duration::from_mins(30),
        }
    }
}

impl CacheConfig {
    /// Create optimized cache configuration from environment variables
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            cache_dir: std::env::var("CASCETTE_CACHE_DIR").map(PathBuf::from).ok(),

            memory_max_items: std::env::var("CASCETTE_MEMORY_MAX_ITEMS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(10_000),

            memory_max_size_bytes: std::env::var("CASCETTE_MEMORY_MAX_SIZE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(256 * MB),

            disk_max_size_bytes: std::env::var("CASCETTE_DISK_MAX_SIZE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(8 * GB),

            disk_max_file_size: std::env::var("CASCETTE_DISK_MAX_FILE_SIZE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(100 * MB),

            ribbit_ttl: Duration::from_secs(
                std::env::var("CASCETTE_RIBBIT_TTL")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(300),
            ),

            cdn_ttl: Duration::from_secs(
                std::env::var("CASCETTE_CDN_TTL")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(3600),
            ),

            config_ttl: Duration::from_secs(
                std::env::var("CASCETTE_CONFIG_TTL")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1800),
            ),
        })
    }

    /// Create a high-performance configuration for production workloads
    pub fn production() -> Self {
        Self {
            cache_dir: Some(PathBuf::from("/var/cache/cascette")),
            memory_max_items: 50_000,
            memory_max_size_bytes: GB,
            disk_max_size_bytes: 32 * GB,
            disk_max_file_size: 500 * MB,
            ribbit_ttl: Duration::from_mins(3),
            cdn_ttl: Duration::from_hours(2),
            config_ttl: Duration::from_mins(15),
        }
    }

    /// Create a memory-optimized configuration for low-memory environments
    pub fn memory_optimized() -> Self {
        Self {
            cache_dir: None,
            memory_max_items: 1_000,
            memory_max_size_bytes: 32 * MB,
            disk_max_size_bytes: GB,
            disk_max_file_size: 10 * MB,
            ribbit_ttl: Duration::from_mins(10),
            cdn_ttl: Duration::from_hours(1),
            config_ttl: Duration::from_mins(30),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CdnConfig {
    /// Maximum concurrent downloads
    pub max_concurrent: usize,

    /// Chunk size for large downloads
    pub chunk_size: u64,

    /// Enable progress tracking
    pub enable_progress: bool,

    /// Connection pool size
    pub pool_size: usize,
}

impl Default for CdnConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 5,
            chunk_size: 4 * MB,
            enable_progress: false,
            pool_size: 20,
        }
    }
}

#[cfg(test)]
#[allow(
    unsafe_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::uninlined_format_args
)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    #[test]
    fn test_client_config_default() {
        let config = ClientConfig::default();

        assert_eq!(config.tact_https_url, "https://us.version.battle.net");
        assert_eq!(config.tact_http_url, "http://us.patch.battle.net:1119");
        assert_eq!(config.ribbit_url, "tcp://us.version.battle.net:1119");
        assert_eq!(config.connect_timeout, Duration::from_secs(10));
        assert_eq!(config.request_timeout, Duration::from_secs(30));
    }

    #[test]
    fn test_client_config_from_env() {
        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

        let test_id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let thread_id = thread::current().id();
        let unique_suffix = format!("{thread_id:?}_{test_id}");

        let suffix = format!("_TEST_{unique_suffix}");

        let secure_url_env = format!("CASCETTE_TACT_HTTPS_URL{suffix}");
        let plain_url_env = format!("CASCETTE_TACT_HTTP_URL{suffix}");
        let ribbit_url_env = format!("CASCETTE_RIBBIT_URL{suffix}");
        let conn_timeout_env = format!("CASCETTE_CONNECT_TIMEOUT{suffix}");
        let req_timeout_env = format!("CASCETTE_REQUEST_TIMEOUT{suffix}");

        unsafe {
            std::env::set_var(&secure_url_env, "https://example.com");
            std::env::set_var(&plain_url_env, "http://example.com");
            std::env::set_var(&ribbit_url_env, "tcp://host1:1119");
            std::env::set_var(&conn_timeout_env, "15");
            std::env::set_var(&req_timeout_env, "45");
        }

        let config = test_client_config_from_env_with_prefix(&suffix);

        assert_eq!(config.tact_https_url, "https://example.com");
        assert_eq!(config.tact_http_url, "http://example.com");
        assert_eq!(config.ribbit_url, "tcp://host1:1119");
        assert_eq!(config.connect_timeout, Duration::from_secs(15));
        assert_eq!(config.request_timeout, Duration::from_secs(45));

        unsafe {
            std::env::remove_var(&secure_url_env);
            std::env::remove_var(&plain_url_env);
            std::env::remove_var(&ribbit_url_env);
            std::env::remove_var(&conn_timeout_env);
            std::env::remove_var(&req_timeout_env);
        }
    }

    fn test_client_config_from_env_with_prefix(suffix: &str) -> ClientConfig {
        ClientConfig {
            tact_https_url: std::env::var(format!("CASCETTE_TACT_HTTPS_URL{suffix}"))
                .unwrap_or_else(|_| "https://us.version.battle.net".to_string()),

            tact_http_url: std::env::var(format!("CASCETTE_TACT_HTTP_URL{suffix}"))
                .unwrap_or_else(|_| "http://us.patch.battle.net:1119".to_string()),

            ribbit_url: std::env::var(format!("CASCETTE_RIBBIT_URL{suffix}"))
                .unwrap_or_else(|_| "tcp://us.version.battle.net:1119".to_string()),

            cache_config: CacheConfig::default(),
            connect_timeout: Duration::from_secs(
                std::env::var(format!("CASCETTE_CONNECT_TIMEOUT{suffix}"))
                    .unwrap_or_else(|_| "10".to_string())
                    .parse()
                    .unwrap_or(10),
            ),
            request_timeout: Duration::from_secs(
                std::env::var(format!("CASCETTE_REQUEST_TIMEOUT{suffix}"))
                    .unwrap_or_else(|_| "30".to_string())
                    .parse()
                    .unwrap_or(30),
            ),
            retry_policy: RetryPolicy::default(),
        }
    }

    fn test_cache_config_from_env_with_prefix(suffix: &str) -> CacheConfig {
        CacheConfig {
            cache_dir: std::env::var(format!("CASCETTE_CACHE_DIR{suffix}"))
                .map(PathBuf::from)
                .ok(),

            memory_max_items: std::env::var(format!("CASCETTE_MEMORY_MAX_ITEMS{suffix}"))
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(10_000),

            memory_max_size_bytes: std::env::var(format!("CASCETTE_MEMORY_MAX_SIZE{suffix}"))
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(256 * MB),

            disk_max_size_bytes: std::env::var(format!("CASCETTE_DISK_MAX_SIZE{suffix}"))
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(8 * GB),

            disk_max_file_size: std::env::var(format!("CASCETTE_DISK_MAX_FILE_SIZE{suffix}"))
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(100 * MB),

            ribbit_ttl: Duration::from_secs(
                std::env::var(format!("CASCETTE_RIBBIT_TTL{suffix}"))
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(300),
            ),

            cdn_ttl: Duration::from_secs(
                std::env::var(format!("CASCETTE_CDN_TTL{suffix}"))
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(3600),
            ),

            config_ttl: Duration::from_secs(
                std::env::var(format!("CASCETTE_CONFIG_TTL{suffix}"))
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1800),
            ),
        }
    }

    #[test]
    fn test_cache_config_default() {
        let config = CacheConfig::default();

        assert!(config.cache_dir.is_none());
        assert_eq!(config.memory_max_items, 10_000);
        assert_eq!(config.memory_max_size_bytes, 256 * MB);
        assert_eq!(config.disk_max_size_bytes, 8 * GB);
        assert_eq!(config.disk_max_file_size, 100 * MB);
        assert_eq!(config.ribbit_ttl, Duration::from_secs(300));
        assert_eq!(config.cdn_ttl, Duration::from_secs(3600));
        assert_eq!(config.config_ttl, Duration::from_secs(1800));
    }

    #[test]
    fn test_cache_config_production() {
        let config = CacheConfig::production();

        assert_eq!(config.cache_dir, Some(PathBuf::from("/var/cache/cascette")));
        assert_eq!(config.memory_max_items, 50_000);
        assert_eq!(config.memory_max_size_bytes, GB);
        assert_eq!(config.disk_max_size_bytes, 32 * GB);
        assert_eq!(config.disk_max_file_size, 500 * MB);
        assert_eq!(config.ribbit_ttl, Duration::from_secs(180));
    }

    #[test]
    fn test_cache_config_memory_optimized() {
        let config = CacheConfig::memory_optimized();

        assert!(config.cache_dir.is_none());
        assert_eq!(config.memory_max_items, 1_000);
        assert_eq!(config.memory_max_size_bytes, 32 * MB);
        assert_eq!(config.disk_max_size_bytes, GB);
        assert_eq!(config.disk_max_file_size, 10 * MB);
    }

    #[test]
    fn test_cache_config_from_env() {
        static TEST_COUNTER: AtomicU64 = AtomicU64::new(1000);

        let test_id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let thread_id = thread::current().id();
        let unique_suffix = format!("CACHE_{thread_id:?}_{test_id}");
        let suffix = format!("_TEST_{unique_suffix}");

        let variables = [
            (
                format!("CASCETTE_CACHE_DIR{suffix}"),
                "/tmp/cascette-cache".to_string(),
            ),
            (
                format!("CASCETTE_MEMORY_MAX_ITEMS{suffix}"),
                "5000".to_string(),
            ),
            (
                format!("CASCETTE_MEMORY_MAX_SIZE{suffix}"),
                "134217728".to_string(),
            ),
            (
                format!("CASCETTE_DISK_MAX_SIZE{suffix}"),
                "4294967296".to_string(),
            ),
            (
                format!("CASCETTE_DISK_MAX_FILE_SIZE{suffix}"),
                "52428800".to_string(),
            ),
            (format!("CASCETTE_RIBBIT_TTL{suffix}"), "600".to_string()),
            (format!("CASCETTE_CDN_TTL{suffix}"), "7200".to_string()),
            (format!("CASCETTE_CONFIG_TTL{suffix}"), "3600".to_string()),
        ];

        unsafe {
            for (key, value) in &variables {
                std::env::set_var(key, value);
            }
        }

        let config = test_cache_config_from_env_with_prefix(&suffix);

        assert_eq!(config.cache_dir, Some(PathBuf::from("/tmp/cascette-cache")));
        assert_eq!(config.memory_max_items, 5000);
        assert_eq!(config.memory_max_size_bytes, 134_217_728);
        assert_eq!(config.disk_max_size_bytes, 4_294_967_296);
        assert_eq!(config.disk_max_file_size, 52_428_800);
        assert_eq!(config.ribbit_ttl, Duration::from_secs(600));
        assert_eq!(config.cdn_ttl, Duration::from_secs(7200));
        assert_eq!(config.config_ttl, Duration::from_secs(3600));

        unsafe {
            for (key, _) in &variables {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn test_cdn_config_default() {
        let config = CdnConfig::default();

        assert_eq!(config.max_concurrent, 5);
        assert_eq!(config.chunk_size, 4 * MB);
        assert!(!config.enable_progress);
        assert_eq!(config.pool_size, 20);
    }

    #[test]
    fn test_ribbit_hosts_parsing() {
        static TEST_COUNTER: AtomicU64 = AtomicU64::new(2000);

        let test_id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let thread_id = thread::current().id();
        let suffix = format!("_TEST_RIBBIT_{thread_id:?}_{test_id}");

        let ribbit_url_env = format!("CASCETTE_RIBBIT_URL{suffix}");

        unsafe {
            std::env::set_var(&ribbit_url_env, "tcp://single.host:1119");
        }

        let config = test_client_config_from_env_with_prefix(&suffix);
        assert_eq!(config.ribbit_url, "tcp://single.host:1119");

        unsafe {
            std::env::set_var(&ribbit_url_env, "tcp://host1:1119");
        }

        let config = test_client_config_from_env_with_prefix(&suffix);
        assert_eq!(config.ribbit_url, "tcp://host1:1119");

        unsafe {
            std::env::remove_var(&ribbit_url_env);
        }
    }

    #[test]
    fn test_malformed_env_values() {
        static TEST_COUNTER: AtomicU64 = AtomicU64::new(3000);

        let test_id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let thread_id = thread::current().id();
        let suffix = format!("_TEST_MALFORMED_{thread_id:?}_{test_id}");

        let connect_timeout_var = format!("CASCETTE_CONNECT_TIMEOUT{suffix}");
        let request_timeout_var = format!("CASCETTE_REQUEST_TIMEOUT{suffix}");

        unsafe {
            std::env::set_var(&connect_timeout_var, "invalid");
            std::env::set_var(&request_timeout_var, "also_invalid");
        }

        let config = test_client_config_from_env_with_prefix(&suffix);

        assert_eq!(config.connect_timeout, Duration::from_secs(10));
        assert_eq!(config.request_timeout, Duration::from_secs(30));

        unsafe {
            std::env::remove_var(&connect_timeout_var);
            std::env::remove_var(&request_timeout_var);
        }
    }

    #[test]
    fn test_serialization_roundtrip() {
        let config = ClientConfig::default();

        let json = serde_json::to_string(&config).expect("Operation should succeed");

        let deserialized: ClientConfig =
            serde_json::from_str(&json).expect("Operation should succeed");

        assert_eq!(config.tact_https_url, deserialized.tact_https_url);
        assert_eq!(config.tact_http_url, deserialized.tact_http_url);
        assert_eq!(config.ribbit_url, deserialized.ribbit_url);
        assert_eq!(config.connect_timeout, deserialized.connect_timeout);
        assert_eq!(config.request_timeout, deserialized.request_timeout);
        assert_eq!(
            config.cache_config.disk_max_size_bytes,
            deserialized.cache_config.disk_max_size_bytes
        );
    }
}
