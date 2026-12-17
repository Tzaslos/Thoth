use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue, USER_AGENT},
    Client, StatusCode,
};
use serde::de::DeserializeOwned;
use thiserror::Error;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use crate::{
    db::{CacheEntry, Database},
    error::AppError,
    sources::SourceFetchMetadata,
};

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("Market request timed out")]
    Timeout,
    #[error("Market source network request failed")]
    Transport,
    #[error("Market source returned HTTP {0}")]
    HttpStatus(u16),
    #[error("Market source rate limited the request")]
    RateLimited,
    #[error("Market response exceeded the configured size limit")]
    ResponseTooLarge,
    #[error("Market response was not valid UTF-8 JSON")]
    InvalidJson,
    #[error("Market response did not match the expected structure: {0}")]
    InvalidPayload(String),
    #[error("Market source cache is unavailable")]
    Cache,
    #[error("Collection was cancelled")]
    Cancelled,
    #[error("Configured contact information is not valid ASCII")]
    InvalidContact,
    #[error("Unexpected market source host")]
    UnapprovedHost,
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub url: reqwest::Url,
    pub headers: Vec<(String, String)>,
    pub max_response_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    #[cfg(test)]
    pub fn new(status: u16, headers: &[(&str, &str)], body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()))
                .collect(),
            body: body.into(),
        }
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, SourceError>;
}

pub struct ReqwestTransport {
    timeout: Duration,
    user_agent: HeaderValue,
}

impl ReqwestTransport {
    pub fn new(timeout: Duration, contact: Option<&str>) -> Result<Self, SourceError> {
        let mut user_agent = format!("THOTH/0.1 (+https://github.com/Tzaslos/Thoth)");
        if let Some(contact) = contact.filter(|value| !value.trim().is_empty()) {
            if !contact.is_ascii()
                || contact.len() > 200
                || contact
                    .bytes()
                    .any(|byte| !byte.is_ascii_graphic() && byte != b' ')
            {
                return Err(SourceError::InvalidContact);
            }
            user_agent.push_str(&format!(" contact={}", contact.trim()));
        }
        let user_agent =
            HeaderValue::from_str(&user_agent).map_err(|_| SourceError::InvalidContact)?;
        Ok(Self {
            timeout,
            user_agent,
        })
    }
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, SourceError> {
        validate_url(&request.url)?;
        let host = request.url.host_str().ok_or(SourceError::UnapprovedHost)?;
        let port = request
            .url
            .port_or_known_default()
            .ok_or(SourceError::UnapprovedHost)?;
        let addresses = tokio::net::lookup_host((host, port))
            .await
            .map_err(|_| SourceError::UnapprovedHost)?
            .collect::<Vec<SocketAddr>>();
        if addresses.is_empty()
            || addresses
                .iter()
                .any(|address| !is_public_address(address.ip()))
        {
            return Err(SourceError::UnapprovedHost);
        }
        let client = Client::builder()
            .timeout(self.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .resolve_to_addrs(host, &addresses)
            .build()
            .map_err(|_| SourceError::Transport)?;
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, self.user_agent.clone());
        for (name, value) in request.headers {
            let name =
                HeaderName::from_bytes(name.as_bytes()).map_err(|_| SourceError::Transport)?;
            let value = HeaderValue::from_str(&value).map_err(|_| SourceError::Transport)?;
            headers.insert(name, value);
        }

        let mut response = client
            .get(request.url)
            .headers(headers)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    SourceError::Timeout
                } else {
                    SourceError::Transport
                }
            })?;

        if response
            .content_length()
            .is_some_and(|length| length > request.max_response_bytes as u64)
        {
            return Err(SourceError::ResponseTooLarge);
        }

        let status = response.status().as_u16();
        let selected = [
            "etag",
            "last-modified",
            "cache-control",
            "expires",
            "retry-after",
        ];
        let response_headers = selected
            .iter()
            .filter_map(|name| {
                response
                    .headers()
                    .get(*name)
                    .and_then(|value| value.to_str().ok())
                    .map(|value| ((*name).to_owned(), value.to_owned()))
            })
            .collect::<HashMap<_, _>>();

        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| {
            if error.is_timeout() {
                SourceError::Timeout
            } else {
                SourceError::Transport
            }
        })? {
            if body.len().saturating_add(chunk.len()) > request.max_response_bytes {
                return Err(SourceError::ResponseTooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(HttpResponse {
            status,
            headers: response_headers,
            body,
        })
    }
}

pub struct CachedHttpClient {
    database: Database,
    transport: Arc<dyn HttpTransport>,
    user_agent: String,
    max_response_bytes: usize,
    retry_max_attempts: u8,
    retry_base_delay: Duration,
    fallback_ttl: Duration,
}

impl CachedHttpClient {
    pub fn new(
        database: Database,
        transport: Arc<dyn HttpTransport>,
        user_agent: String,
        max_response_bytes: usize,
        retry_max_attempts: u8,
        retry_base_delay: Duration,
    ) -> Self {
        Self {
            database,
            transport,
            user_agent,
            max_response_bytes,
            retry_max_attempts: retry_max_attempts.clamp(1, 5),
            retry_base_delay,
            fallback_ttl: Duration::from_secs(300),
        }
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        cache_key: &str,
        url: reqwest::Url,
        cancellation: &CancellationToken,
    ) -> Result<(T, SourceFetchMetadata), AppError> {
        validate_url(&url)?;
        let mut cached = self
            .database
            .load_http_cache(cache_key)
            .await
            .map_err(|_| SourceError::Cache)?;
        let now = unix_seconds();
        if let Some(entry) = cached.as_mut().filter(|entry| entry.expires_at > now) {
            let payload =
                serde_json::from_str(&entry.response_body).map_err(|_| SourceError::InvalidJson)?;
            entry.last_checked_at = now;
            self.database
                .store_http_cache(cache_key, entry)
                .await
                .map_err(|_| SourceError::Cache)?;
            return Ok((
                payload,
                SourceFetchMetadata {
                    http_status: 200,
                    from_cache: true,
                    not_modified: false,
                    source_observed_at: entry.fetched_at,
                    last_checked_at: now,
                },
            ));
        }

        let mut conditional_headers = vec![("User-Agent".to_owned(), self.user_agent.clone())];
        if let Some(entry) = &cached {
            if let Some(etag) = &entry.etag {
                conditional_headers.push(("If-None-Match".to_owned(), etag.clone()));
            }
            if let Some(last_modified) = &entry.last_modified {
                conditional_headers.push(("If-Modified-Since".to_owned(), last_modified.clone()));
            }
        }

        for attempt in 0..self.retry_max_attempts {
            if cancellation.is_cancelled() {
                return Err(SourceError::Cancelled.into());
            }
            let request = HttpRequest {
                url: url.clone(),
                headers: conditional_headers.clone(),
                max_response_bytes: self.max_response_bytes,
            };
            let response = tokio::select! {
                _ = cancellation.cancelled() => return Err(SourceError::Cancelled.into()),
                response = self.transport.send(request) => response,
            };

            let response = match response {
                Ok(response) => response,
                Err(error) if is_retryable(&error) && attempt + 1 < self.retry_max_attempts => {
                    self.wait_before_retry(attempt, None, cancellation).await?;
                    continue;
                }
                Err(error) => return Err(error.into()),
            };

            if response.body.len() > self.max_response_bytes {
                return Err(SourceError::ResponseTooLarge.into());
            }

            if response.status == StatusCode::NOT_MODIFIED.as_u16() {
                let Some(mut entry) = cached.take() else {
                    return Err(SourceError::InvalidPayload(
                        "received HTTP 304 without a cached response body".into(),
                    )
                    .into());
                };
                let ttl = cache_ttl(&response, self.fallback_ttl, now);
                merge_cache_headers(&mut entry, &response);
                entry.last_checked_at = now;
                entry.expires_at = now.saturating_add(ttl.as_secs() as i64);
                self.database
                    .store_http_cache(cache_key, &entry)
                    .await
                    .map_err(|_| SourceError::Cache)?;
                let payload = serde_json::from_str(&entry.response_body)
                    .map_err(|_| SourceError::InvalidJson)?;
                return Ok((
                    payload,
                    SourceFetchMetadata {
                        http_status: 304,
                        from_cache: false,
                        not_modified: true,
                        source_observed_at: entry.fetched_at,
                        last_checked_at: now,
                    },
                ));
            }

            if response.status == StatusCode::TOO_MANY_REQUESTS.as_u16()
                || (500..600).contains(&response.status)
            {
                if attempt + 1 < self.retry_max_attempts {
                    self.wait_before_retry(attempt, response.header("retry-after"), cancellation)
                        .await?;
                    continue;
                }
                if response.status == StatusCode::TOO_MANY_REQUESTS.as_u16() {
                    return Err(SourceError::RateLimited.into());
                }
            }
            if !(200..300).contains(&response.status) {
                return Err(SourceError::HttpStatus(response.status).into());
            }

            let body = std::str::from_utf8(&response.body)
                .map_err(|_| SourceError::InvalidJson)?
                .to_owned();
            let payload = serde_json::from_str(&body).map_err(|_| SourceError::InvalidJson)?;
            let mut entry = CacheEntry {
                response_body: body,
                etag: None,
                last_modified: None,
                cache_control: None,
                expires_at: now,
                fetched_at: now,
                last_checked_at: now,
            };
            merge_cache_headers(&mut entry, &response);
            entry.expires_at =
                now.saturating_add(cache_ttl(&response, self.fallback_ttl, now).as_secs() as i64);
            if !cache_is_no_store(&response) {
                self.database
                    .store_http_cache(cache_key, &entry)
                    .await
                    .map_err(|_| SourceError::Cache)?;
            }
            return Ok((
                payload,
                SourceFetchMetadata {
                    http_status: response.status,
                    from_cache: false,
                    not_modified: false,
                    source_observed_at: now,
                    last_checked_at: now,
                },
            ));
        }

        Err(SourceError::Transport.into())
    }

    async fn wait_before_retry(
        &self,
        attempt: u8,
        retry_after: Option<&str>,
        cancellation: &CancellationToken,
    ) -> Result<(), AppError> {
        let delay = retry_after.and_then(parse_retry_after).unwrap_or_else(|| {
            self.retry_base_delay
                .saturating_mul(2_u32.pow(u32::from(attempt)))
                .min(Duration::from_secs(30))
        });
        tokio::select! {
            _ = cancellation.cancelled() => Err(SourceError::Cancelled.into()),
            _ = sleep(delay) => Ok(()),
        }
    }
}

pub fn validate_url(url: &reqwest::Url) -> Result<(), SourceError> {
    if url.scheme() != "https"
        || url.host_str() != Some("poe.ninja")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(SourceError::UnapprovedHost);
    }
    let path = url.path();
    if !matches!(
        path,
        "/poe2/api/economy/leagues"
            | "/poe2/api/economy/exchange/current/overview"
            | "/poe2/api/economy/stash/current/item/overview"
    ) {
        return Err(SourceError::UnapprovedHost);
    }
    let allowed_query = if path == "/poe2/api/economy/leagues" {
        &[][..]
    } else {
        &["league", "type"][..]
    };
    if url
        .query_pairs()
        .any(|(key, _)| !allowed_query.contains(&key.as_ref()))
    {
        return Err(SourceError::UnapprovedHost);
    }
    Ok(())
}

fn is_public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            let octets = address.octets();
            !(address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_unspecified()
                || address.is_multicast()
                || address.is_broadcast()
                || octets[0] == 0
                || octets[0] >= 224)
        }
        IpAddr::V6(address) => {
            !(address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || address.is_unique_local()
                || address.is_unicast_link_local()
                || address
                    .to_ipv4_mapped()
                    .is_some_and(|ipv4| !is_public_address(IpAddr::V4(ipv4))))
        }
    }
}

fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn is_retryable(error: &SourceError) -> bool {
    matches!(error, SourceError::Timeout | SourceError::Transport)
}

fn parse_retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse::<u64>() {
        return Some(Duration::from_secs(seconds.min(30)));
    }
    httpdate::parse_http_date(value)
        .ok()
        .and_then(|until| until.duration_since(SystemTime::now()).ok())
        .map(|duration| duration.min(Duration::from_secs(30)))
}

fn cache_ttl(response: &HttpResponse, fallback: Duration, now: i64) -> Duration {
    if let Some(cache_control) = response.header("cache-control") {
        for directive in cache_control.split(',').map(str::trim) {
            if directive.eq_ignore_ascii_case("no-cache") {
                return Duration::ZERO;
            }
            if let Some(value) = directive
                .strip_prefix("max-age=")
                .or_else(|| directive.strip_prefix("s-maxage="))
            {
                if let Ok(seconds) = value.trim_matches('"').parse::<u64>() {
                    return Duration::from_secs(seconds.min(24 * 60 * 60));
                }
            }
        }
    }
    if let Some(expires) = response.header("expires") {
        if let Ok(expires) = httpdate::parse_http_date(expires) {
            let remaining = expires
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64
                - now;
            return Duration::from_secs(remaining.max(0) as u64);
        }
    }
    fallback
}

fn cache_is_no_store(response: &HttpResponse) -> bool {
    response.header("cache-control").is_some_and(|value| {
        value
            .split(',')
            .any(|directive| directive.trim().eq_ignore_ascii_case("no-store"))
    })
}

fn merge_cache_headers(entry: &mut CacheEntry, response: &HttpResponse) {
    if let Some(value) = response.header("etag") {
        entry.etag = Some(value.to_owned());
    }
    if let Some(value) = response.header("last-modified") {
        entry.last_modified = Some(value.to_owned());
    }
    if let Some(value) = response.header("cache-control") {
        entry.cache_control = Some(value.to_owned());
    }
}

#[cfg(test)]
mod tests;
