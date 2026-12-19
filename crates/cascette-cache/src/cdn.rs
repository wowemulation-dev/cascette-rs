//! CDN integration for cache miss handling
//!
//! This module provides CDN client functionality for fetching content
//! when cache misses occur, including retry logic, range requests,
//! and connection pooling.

use crate::{
    error::{NgdpCacheError, NgdpCacheResult},
    ngdp::{ArchiveCache, ContentAddressedCache, NgdpResolutionCache},
};
use bytes::Bytes;
use cascette_crypto::{ContentKey, EncodingKey};
use std::{sync::Arc, time::Duration};

/// CDN client configuration
#[derive(Debug, Clone)]
pub struct CdnConfig {
    /// Base CDN URLs (multiple for failover)
    pub cdn_urls: Vec<String>,
    /// Maximum retries for failed requests
    pub max_retries: u32,
    /// Timeout for individual requests
    pub request_timeout: Duration,
    /// Connection pool size
    pub connection_pool_size: usize,
    /// Enable HTTP/2
    pub enable_http2: bool,
    /// User agent string
    pub user_agent: String,
}

impl Default for CdnConfig {
    fn default() -> Self {
        Self {
            cdn_urls: vec![
                "https://level3.blizzard.com".to_string(),
                "https://eu.cdn.blizzard.com".to_string(),
                "https://us.cdn.blizzard.com".to_string(),
            ],
            max_retries: 3,
            request_timeout: Duration::from_secs(30),
            connection_pool_size: 10,
            enable_http2: true,
            user_agent: "cascette-cache/1.0".to_string(),
        }
    }
}

/// CDN client for fetching content
pub struct CdnClient {
    /// Configuration
    config: CdnConfig,
    /// HTTP client
    client: reqwest::Client,
    /// Metrics
    metrics: Arc<std::sync::RwLock<CdnMetrics>>,
}

/// Metrics for CDN operations
#[derive(Debug, Default, Clone)]
pub struct CdnMetrics {
    /// Total requests made
    pub total_requests: u64,
    /// Successful requests
    pub successful_requests: u64,
    /// Failed requests
    pub failed_requests: u64,
    /// Total bytes downloaded
    pub bytes_downloaded: u64,
    /// Average download speed (bytes/sec)
    pub avg_download_speed: u64,
    /// Total retries
    pub total_retries: u64,
}

impl CdnClient {
    /// Create a new CDN client.
    ///
    /// # Errors
    ///
    /// Returns an error if the HTTP client cannot be built (for example,
    /// invalid TLS configuration in the process environment).
    pub fn new(config: CdnConfig) -> NgdpCacheResult<Self> {
        // reqwest is built with rustls-no-provider; install ring once per process.
        let _ = rustls::crypto::ring::default_provider().install_default();

        let mut builder = reqwest::Client::builder()
            .timeout(config.request_timeout)
            .user_agent(config.user_agent.clone())
            .pool_max_idle_per_host(config.connection_pool_size);

        if !config.enable_http2 {
            builder = builder.http1_only();
        }

        let client = builder.build().map_err(|e| {
            NgdpCacheError::NetworkError(format!("failed to build HTTP client: {e}"))
        })?;
        Ok(Self {
            config,
            client,
            metrics: Arc::new(std::sync::RwLock::new(CdnMetrics::default())),
        })
    }

    /// Fetch content by key
    pub async fn fetch_content(&self, content_key: ContentKey) -> NgdpCacheResult<Bytes> {
        let hex_key = content_key.to_string();
        if hex_key.len() < 4 {
            return Err(NgdpCacheError::NetworkError(
                "invalid content key".to_string(),
            ));
        }
        let path = format!("data/{}/{}/{}", &hex_key[0..2], &hex_key[2..4], hex_key);

        self.fetch_with_retry(&path).await
    }

    /// Fetch encoding file
    pub async fn fetch_encoding(&self, encoding_key: EncodingKey) -> NgdpCacheResult<Bytes> {
        let hex_key = encoding_key.to_string();
        if hex_key.len() < 4 {
            return Err(NgdpCacheError::NetworkError(
                "invalid encoding key".to_string(),
            ));
        }
        let path = format!("data/{}/{}/{}", &hex_key[0..2], &hex_key[2..4], hex_key);

        self.fetch_with_retry(&path).await
    }

    /// Fetch config file
    pub async fn fetch_config(&self, config_hash: &str) -> NgdpCacheResult<Bytes> {
        // CDN config paths are lowercase hex; normalize before slicing.
        let config_hash = config_hash.to_ascii_lowercase();
        if config_hash.len() < 4 || !config_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NgdpCacheError::NetworkError(
                "invalid config hash".to_string(),
            ));
        }
        let path = format!(
            "config/{}/{}/{}",
            &config_hash[0..2],
            &config_hash[2..4],
            config_hash
        );
        self.fetch_with_retry(&path).await
    }

    /// Fetch archive with range request
    pub async fn fetch_archive_range(
        &self,
        archive_name: &str,
        offset: u64,
        length: u32,
    ) -> NgdpCacheResult<Bytes> {
        let path = format!("data/{archive_name}");
        self.fetch_range_with_retry(&path, offset, length).await
    }

    fn update_metrics(&self, success: bool, bytes: usize) -> NgdpCacheResult<()> {
        let mut metrics = self
            .metrics
            .write()
            .map_err(|_| NgdpCacheError::NetworkError("CDN metrics lock poisoned".to_string()))?;
        if success {
            metrics.successful_requests += 1;
            metrics.bytes_downloaded += bytes as u64;
        } else {
            metrics.failed_requests += 1;
        }
        Ok(())
    }

    fn record_retry(&self) {
        if let Ok(mut metrics) = self.metrics.write() {
            metrics.total_retries += 1;
        }
    }

    fn build_urls(&self, path: &str) -> Vec<String> {
        self.config
            .cdn_urls
            .iter()
            .map(|base| {
                format!(
                    "{}/{}",
                    base.trim_end_matches('/'),
                    path.trim_start_matches('/')
                )
            })
            .collect()
    }

    fn retry_delay(attempt: u32) -> Duration {
        let shift = attempt.min(5);
        Duration::from_millis(100_u64.saturating_mul(1_u64 << shift))
    }

    /// Whether a non-success HTTP status is worth retrying.
    ///
    /// Client errors other than 408 and 429 are permanent. A 404 means the
    /// requested path is wrong, not that the content is temporarily missing,
    /// so retrying or failing over to another endpoint only wastes time.
    fn is_retryable_status(status: reqwest::StatusCode) -> bool {
        status.is_server_error()
            || status == reqwest::StatusCode::REQUEST_TIMEOUT
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
    }

    /// Fetch with retry logic and endpoint failover
    async fn fetch_with_retry(&self, path: &str) -> NgdpCacheResult<Bytes> {
        {
            let mut metrics = self.metrics.write().map_err(|_| {
                NgdpCacheError::NetworkError("CDN metrics lock poisoned".to_string())
            })?;
            metrics.total_requests += 1;
        }

        let urls = self.build_urls(path);
        if urls.is_empty() {
            self.update_metrics(false, 0)?;
            return Err(NgdpCacheError::NetworkError(
                "No CDN URLs configured".to_string(),
            ));
        }

        let attempts = self.config.max_retries.saturating_add(1).max(1);
        let mut last_error = String::new();

        for attempt in 0..attempts {
            for url in &urls {
                match self.client.get(url).send().await {
                    Ok(response) if response.status().is_success() => {
                        match response.bytes().await {
                            Ok(data) => {
                                self.update_metrics(true, data.len())?;
                                return Ok(data);
                            }
                            Err(e) => last_error = format!("failed to read body from {url}: {e}"),
                        }
                    }
                    Ok(response) => {
                        let status = response.status();
                        last_error = format!("HTTP {status} from {url}");
                        if !Self::is_retryable_status(status) {
                            // Permanent client error: fail without retrying
                            // other endpoints or attempts.
                            self.update_metrics(false, 0)?;
                            return Err(NgdpCacheError::NetworkError(format!(
                                "CDN rejected request: HTTP {status} from {url}"
                            )));
                        }
                    }
                    Err(e) => {
                        last_error = format!("request to {url} failed: {e}");
                    }
                }
            }

            if attempt + 1 < attempts {
                self.record_retry();
                tokio::time::sleep(Self::retry_delay(attempt)).await;
            }
        }

        self.update_metrics(false, 0)?;
        Err(NgdpCacheError::NetworkError(format!(
            "All CDN attempts failed: {last_error}"
        )))
    }

    /// Fetch a byte range with retry logic and endpoint failover
    async fn fetch_range_with_retry(
        &self,
        path: &str,
        offset: u64,
        length: u32,
    ) -> NgdpCacheResult<Bytes> {
        if length == 0 {
            return Err(NgdpCacheError::NetworkError(
                "Range length must be greater than zero".to_string(),
            ));
        }

        let end = offset
            .checked_add(u64::from(length) - 1)
            .ok_or_else(|| NgdpCacheError::NetworkError("Range offset overflow".to_string()))?;
        let range_header = format!("bytes={offset}-{end}");

        {
            let mut metrics = self.metrics.write().map_err(|_| {
                NgdpCacheError::NetworkError("CDN metrics lock poisoned".to_string())
            })?;
            metrics.total_requests += 1;
        }

        let urls = self.build_urls(path);
        if urls.is_empty() {
            self.update_metrics(false, 0)?;
            return Err(NgdpCacheError::NetworkError(
                "No CDN URLs configured".to_string(),
            ));
        }

        let attempts = self.config.max_retries.saturating_add(1).max(1);
        let mut last_error = String::new();

        for attempt in 0..attempts {
            for url in &urls {
                match self
                    .client
                    .get(url)
                    .header(reqwest::header::RANGE, &range_header)
                    .send()
                    .await
                {
                    Ok(response) if response.status() == reqwest::StatusCode::PARTIAL_CONTENT => {
                        match response.bytes().await {
                            Ok(data) if data.len() == length as usize => {
                                self.update_metrics(true, data.len())?;
                                return Ok(data);
                            }
                            Ok(data) => {
                                last_error = format!(
                                    "unexpected range length from {url}: expected {length}, got {}",
                                    data.len()
                                );
                            }
                            Err(e) => last_error = format!("failed to read body from {url}: {e}"),
                        }
                    }
                    Ok(response) if response.status().is_success() => {
                        // Server ignored the Range header and returned the whole file.
                        match response.bytes().await {
                            Ok(data) => {
                                let start = usize::try_from(offset).unwrap_or(usize::MAX);
                                let end = start.checked_add(length as usize);
                                if let Some(end) = end
                                    && end <= data.len()
                                {
                                    let slice = data.slice(start..end);
                                    self.update_metrics(true, slice.len())?;
                                    return Ok(slice);
                                }
                                last_error =
                                    format!("response from {url} does not cover requested range");
                            }
                            Err(e) => last_error = format!("failed to read body from {url}: {e}"),
                        }
                    }
                    Ok(response) => {
                        let status = response.status();
                        last_error = format!("HTTP {status} from {url}");
                        if !Self::is_retryable_status(status) {
                            // Permanent client error: fail without retrying
                            // other endpoints or attempts.
                            self.update_metrics(false, 0)?;
                            return Err(NgdpCacheError::NetworkError(format!(
                                "CDN rejected range request: HTTP {status} from {url}"
                            )));
                        }
                    }
                    Err(e) => {
                        last_error = format!("request to {url} failed: {e}");
                    }
                }
            }

            if attempt + 1 < attempts {
                self.record_retry();
                tokio::time::sleep(Self::retry_delay(attempt)).await;
            }
        }

        self.update_metrics(false, 0)?;
        Err(NgdpCacheError::NetworkError(format!(
            "All CDN range attempts failed: {last_error}"
        )))
    }

    /// Get CDN metrics
    pub fn metrics(&self) -> NgdpCacheResult<CdnMetrics> {
        self.metrics
            .read()
            .map_err(|_| NgdpCacheError::NetworkError("CDN metrics lock poisoned".to_string()))
            .map(|guard| guard.clone())
    }
}

/// Cache with CDN fallback
///
/// This wrapper adds CDN fetching capability to any cache implementation,
/// automatically fetching from CDN on cache misses.
pub struct CdnBackedCache<C, K> {
    /// Underlying cache
    cache: Arc<C>,
    /// CDN client
    cdn: Arc<CdnClient>,
    /// Phantom data for key type
    _phantom: std::marker::PhantomData<K>,
}

impl<C, K> CdnBackedCache<C, K> {
    /// Create a new CDN-backed cache
    pub fn new(cache: Arc<C>, cdn: Arc<CdnClient>) -> Self {
        Self {
            cache,
            cdn,
            _phantom: std::marker::PhantomData,
        }
    }
}

/// CDN-backed NGDP resolution cache
pub type CdnNgdpResolutionCache = CdnBackedCache<NgdpResolutionCache, ContentKey>;

impl CdnNgdpResolutionCache {
    /// Resolve with CDN fallback
    pub async fn resolve_with_fallback(
        &self,
        root_content_key: ContentKey,
        file_path: &str,
    ) -> NgdpCacheResult<Option<ContentKey>> {
        // Try cache first
        if let Some(content_key) = self
            .cache
            .resolve_file_to_content(root_content_key, file_path)
            .await?
        {
            return Ok(Some(content_key));
        }

        // Cache miss - fetch root file from CDN
        let root_data = self.cdn.fetch_content(root_content_key).await?;
        self.cache
            .cache_root_file(root_content_key, root_data)
            .await?;

        // Try again with cached data
        self.cache
            .resolve_file_to_content(root_content_key, file_path)
            .await
    }
}

/// CDN-backed content cache
pub type CdnContentCache<C> = CdnBackedCache<ContentAddressedCache<C>, ContentKey>;

impl<C> CdnContentCache<C>
where
    C: crate::traits::AsyncCache<crate::key::BlteBlockKey> + Send + Sync,
{
    /// Get content with CDN fallback
    pub async fn get_with_fallback(&self, content_key: ContentKey) -> NgdpCacheResult<Bytes> {
        // Try cache first
        if let Some(data) = self.cache.get_validated(content_key).await? {
            return Ok(data);
        }

        // Cache miss - fetch from CDN
        let data = self.cdn.fetch_content(content_key).await?;
        self.cache.put_validated(content_key, data.clone()).await?;
        Ok(data)
    }
}

/// CDN-backed archive cache
pub type CdnArchiveCache<C> = CdnBackedCache<ArchiveCache<C>, String>;

impl<C> CdnArchiveCache<C>
where
    C: crate::traits::AsyncCache<crate::key::ArchiveRangeKey> + Send + Sync,
{
    /// Get archive range with CDN fallback
    pub async fn get_range_with_fallback(
        &self,
        archive_id: &str,
        offset: u64,
        length: u32,
    ) -> NgdpCacheResult<Bytes> {
        // Try cache first
        if let Some(data) = self.cache.get_range(archive_id, offset, length).await? {
            return Ok(data);
        }

        // Cache miss - fetch from CDN
        let data = self
            .cdn
            .fetch_archive_range(archive_id, offset, length)
            .await?;
        self.cache
            .put_range(archive_id, offset, length, data.clone())
            .await?;
        Ok(data)
    }
}

/// Builder for creating CDN-backed cache stack
pub struct CdnCacheBuilder {
    cdn_config: CdnConfig,
    enable_validation: bool,
    enable_streaming: bool,
}

impl CdnCacheBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            cdn_config: CdnConfig::default(),
            enable_validation: true,
            enable_streaming: false,
        }
    }

    /// Set CDN configuration
    pub fn with_cdn_config(mut self, config: CdnConfig) -> Self {
        self.cdn_config = config;
        self
    }

    /// Enable or disable validation
    pub fn with_validation(mut self, enable: bool) -> Self {
        self.enable_validation = enable;
        self
    }

    /// Enable or disable streaming
    pub fn with_streaming(mut self, enable: bool) -> Self {
        self.enable_streaming = enable;
        self
    }

    /// Build the CDN-backed cache stack
    pub fn build(self) -> NgdpCacheResult<CdnCacheStack> {
        let cdn = Arc::new(CdnClient::new(self.cdn_config)?);

        Ok(CdnCacheStack {
            cdn,
            enable_validation: self.enable_validation,
            enable_streaming: self.enable_streaming,
        })
    }
}

impl Default for CdnCacheBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Complete CDN-backed cache stack
pub struct CdnCacheStack {
    /// CDN client
    pub cdn: Arc<CdnClient>,
    /// Whether validation is enabled
    pub enable_validation: bool,
    /// Whether streaming is enabled
    pub enable_streaming: bool,
}

impl CdnCacheStack {
    /// Get CDN client
    pub fn cdn(&self) -> &Arc<CdnClient> {
        &self.cdn
    }

    /// Create a new CDN-backed NGDP resolution cache
    pub fn create_resolution_cache(
        &self,
        config: crate::ngdp::NgdpResolutionConfig,
    ) -> NgdpCacheResult<CdnNgdpResolutionCache> {
        let cache = Arc::new(NgdpResolutionCache::new(config)?);
        Ok(CdnNgdpResolutionCache::new(cache, self.cdn.clone()))
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
#[allow(clippy::expect_used)]
#[allow(clippy::unwrap_used)]
#[allow(clippy::match_same_arms)] // Test match arms have semantic meaning
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn client_for(server: &MockServer, max_retries: u32) -> CdnClient {
        CdnClient::new(CdnConfig {
            cdn_urls: vec![server.uri()],
            max_retries,
            ..CdnConfig::default()
        })
        .expect("client should build")
    }

    #[test]
    fn test_cdn_config_default() {
        let config = CdnConfig::default();
        assert_eq!(config.cdn_urls.len(), 3);
        assert_eq!(config.max_retries, 3);
        assert_eq!(config.request_timeout, Duration::from_secs(30));
    }

    #[tokio::test]
    async fn test_cdn_client_creation() {
        let config = CdnConfig::default();
        let client = CdnClient::new(config).expect("client should build");
        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.total_requests, 0);
    }

    #[tokio::test]
    async fn test_cdn_client_fetch() {
        let server = MockServer::start().await;
        let content_key = ContentKey::from_data(b"test");
        let hex_key = content_key.to_string();
        let expected_path = format!("/data/{}/{}/{}", &hex_key[0..2], &hex_key[2..4], hex_key);

        Mock::given(method("GET"))
            .and(path(expected_path))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"payload".as_slice()))
            .expect(1)
            .mount(&server)
            .await;

        let client = client_for(&server, 0);
        let result = client
            .fetch_content(content_key)
            .await
            .expect("fetch should succeed");
        assert_eq!(result.as_ref(), b"payload");

        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.total_requests, 1);
        assert_eq!(metrics.successful_requests, 1);
        assert_eq!(metrics.bytes_downloaded, 7);
    }

    #[tokio::test]
    async fn test_cdn_client_fetch_range() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/data/archive.key"))
            .and(header("range", "bytes=10-14"))
            .respond_with(ResponseTemplate::new(206).set_body_bytes(b"12345".as_slice()))
            .expect(1)
            .mount(&server)
            .await;

        let client = client_for(&server, 0);
        let result = client
            .fetch_archive_range("archive.key", 10, 5)
            .await
            .expect("range fetch should succeed");
        assert_eq!(result.as_ref(), b"12345");

        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.successful_requests, 1);
        assert_eq!(metrics.bytes_downloaded, 5);
    }

    #[tokio::test]
    async fn test_cdn_client_failover_to_second_endpoint() {
        let failing = MockServer::start().await;
        let healthy = MockServer::start().await;
        let content_key = ContentKey::from_data(b"failover");
        let hex_key = content_key.to_string();
        let expected_path = format!("/data/{}/{}/{}", &hex_key[0..2], &hex_key[2..4], hex_key);

        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&failing)
            .await;
        Mock::given(method("GET"))
            .and(path(expected_path))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"ok".as_slice()))
            .expect(1)
            .mount(&healthy)
            .await;

        let client = CdnClient::new(CdnConfig {
            cdn_urls: vec![failing.uri(), healthy.uri()],
            max_retries: 0,
            ..CdnConfig::default()
        })
        .expect("client should build");

        let result = client
            .fetch_content(content_key)
            .await
            .expect("second endpoint should succeed");
        assert_eq!(result.as_ref(), b"ok");
    }

    #[tokio::test]
    async fn test_cdn_client_failure_records_metric() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = client_for(&server, 0);
        let content_key = ContentKey::from_data(b"missing");
        assert!(client.fetch_content(content_key).await.is_err());

        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.failed_requests, 1);
        assert_eq!(metrics.successful_requests, 0);
    }

    #[tokio::test]
    async fn test_cdn_client_rejects_empty_range() {
        let client = CdnClient::new(CdnConfig::default()).expect("client should build");
        assert!(
            client
                .fetch_archive_range("archive.key", 0, 0)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn test_cdn_client_404_is_terminal_without_failover() {
        // A 404 means the path is wrong, not that content is missing. The
        // client must fail immediately without retrying or trying the second
        // endpoint, even with retries configured.
        let missing = MockServer::start().await;
        let healthy = MockServer::start().await;
        let content_key = ContentKey::from_data(b"terminal");
        let hex_key = content_key.to_string();
        let expected_path = format!("/data/{}/{}/{}", &hex_key[0..2], &hex_key[2..4], hex_key);

        Mock::given(method("GET"))
            .and(path(expected_path))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&missing)
            .await;
        // expect(0): the healthy endpoint must never be contacted.
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"ok".as_slice()))
            .expect(0)
            .mount(&healthy)
            .await;

        let client = CdnClient::new(CdnConfig {
            cdn_urls: vec![missing.uri(), healthy.uri()],
            max_retries: 3,
            ..CdnConfig::default()
        })
        .expect("client should build");

        assert!(client.fetch_content(content_key).await.is_err());

        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.failed_requests, 1);
        assert_eq!(metrics.total_retries, 0);
    }

    #[tokio::test]
    async fn test_cdn_client_range_404_is_terminal() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/data/archive.key"))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;

        let client = client_for(&server, 3);
        assert!(
            client
                .fetch_archive_range("archive.key", 0, 16)
                .await
                .is_err()
        );

        let metrics = client.metrics().expect("metrics should succeed");
        assert_eq!(metrics.failed_requests, 1);
        assert_eq!(metrics.total_retries, 0);
    }

    #[tokio::test]
    async fn test_cdn_client_fetch_config_normalizes_case() {
        let server = MockServer::start().await;
        let hash = "aabbccdd00112233aabbccdd00112233";
        let expected_path = format!("/config/{}/{}/{}", &hash[0..2], &hash[2..4], hash);

        Mock::given(method("GET"))
            .and(path(expected_path))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"cfg".as_slice()))
            .expect(1)
            .mount(&server)
            .await;

        let client = client_for(&server, 0);
        let upper = hash.to_ascii_uppercase();
        let result = client
            .fetch_config(&upper)
            .await
            .expect("uppercase hash should normalize to the lowercase path");
        assert_eq!(result.as_ref(), b"cfg");
    }

    #[tokio::test]
    async fn test_cdn_cache_builder() {
        let stack = CdnCacheBuilder::new()
            .with_validation(true)
            .with_streaming(false)
            .build()
            .expect("CDN cache stack should build successfully");

        assert!(stack.enable_validation);
        assert!(!stack.enable_streaming);
    }

    #[tokio::test]
    async fn test_cdn_backed_resolution_cache() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"not a root file".as_slice()))
            .mount(&server)
            .await;

        let config = crate::ngdp::NgdpResolutionConfig::default();
        let cache = Arc::new(
            NgdpResolutionCache::new(config).expect("NgdpResolutionCache creation should succeed"),
        );
        let cdn = Arc::new(client_for(&server, 0));
        let backed = CdnNgdpResolutionCache::new(cache, cdn);

        let root_key = ContentKey::from_data(b"root");
        let result = backed.resolve_with_fallback(root_key, "test.txt").await;

        // The CDN payload is not a valid root file, so the result is an error
        // or an empty lookup depending on the cache implementation.
        match result {
            Ok(None) | Err(_) => {}
            Ok(Some(_)) => {
                unreachable!("Should not have found content in invalid root data");
            }
        }
    }
}
