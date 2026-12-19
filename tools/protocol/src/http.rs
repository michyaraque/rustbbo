use std::thread::sleep;
use std::time::Duration;

use serde_json::Value;

use crate::error::Error;

pub const HOTELS: &[&str] = &["com", "nl", "de", "fr", "it", "es", "fi", "com.br", "com.tr", "sandbox"];
pub const CDN: &str = "https://images.habbo.com/habbo-clients/classic-js/prod";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0 Safari/537.36";
const MAX_BODY: u64 = 64 << 20;

#[derive(Debug, Clone, thiserror::Error)]
pub enum HttpError {
    #[error("{url}: HTTP {status}")]
    Status { url: String, status: u16 },
    #[error("{url}: {reason}")]
    Request { url: String, reason: String },
    #[error("refusing non-https address {0}")]
    Insecure(String),
}

pub trait Fetcher {
    fn get(&self, url: &str) -> Result<Vec<u8>, HttpError>;
}

pub struct Http {
    agent: ureq::Agent,
}

impl Http {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).user_agent(USER_AGENT).build().new_agent();
        Self { agent }
    }

    fn fetch_once(&self, url: &str) -> Result<Vec<u8>, HttpError> {
        match self.agent.get(url).call() {
            Ok(mut response) => response
                .body_mut()
                .with_config()
                .limit(MAX_BODY)
                .read_to_vec()
                .map_err(|error| HttpError::Request { url: url.to_string(), reason: error.to_string() }),
            Err(ureq::Error::StatusCode(status)) => Err(HttpError::Status { url: url.to_string(), status }),
            Err(error) => Err(HttpError::Request { url: url.to_string(), reason: error.to_string() }),
        }
    }
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

fn retryable_status(status: u16) -> bool {
    matches!(status, 403 | 408 | 429) || status >= 500
}

impl Fetcher for Http {
    fn get(&self, url: &str) -> Result<Vec<u8>, HttpError> {
        if !url.starts_with("https://") {
            return Err(HttpError::Insecure(url.to_string()));
        }
        with_retries(|| self.fetch_once(url), 2000)
    }
}

fn with_retries(mut fetch: impl FnMut() -> Result<Vec<u8>, HttpError>, wait_ms: u64) -> Result<Vec<u8>, HttpError> {
    let mut attempt = 1u32;
    loop {
        match fetch() {
            Ok(body) => return Ok(body),
            Err(error) => {
                let retryable = match &error {
                    HttpError::Status { status, .. } => retryable_status(*status),
                    HttpError::Request { .. } => true,
                    HttpError::Insecure(_) => false,
                };
                if !retryable || attempt >= 3 {
                    return Err(error);
                }
                if wait_ms > 0 {
                    sleep(Duration::from_millis(wait_ms * u64::from(attempt)));
                }
                attempt += 1;
            }
        }
    }
}

pub fn valid_release(release: &str) -> bool {
    let Some((major, rest)) = release.split_once('_') else {
        return false;
    };
    !major.is_empty()
        && major.bytes().all(|byte| byte.is_ascii_digit())
        && !rest.is_empty()
        && rest.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub fn valid_hotel(hotel: &str) -> bool {
    if hotel == "sandbox" {
        return true;
    }
    let mut parts = hotel.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    let second = parts.next();
    if parts.next().is_some() {
        return false;
    }
    let label = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_lowercase());
    label(first) && second.is_none_or(label)
}

pub fn major_of(release: &str) -> Result<String, Error> {
    if !valid_release(release) {
        return Err(Error::msg(format!("invalid release {release}")));
    }
    Ok(release.split_once('_').map(|(major, _)| major).unwrap_or(release).to_string())
}

pub fn site_for(hotel: &str) -> Result<String, Error> {
    if !valid_hotel(hotel) {
        return Err(Error::msg(format!("invalid hotel {hotel}")));
    }
    Ok(if hotel == "sandbox" { "https://sandbox.habbo.com".to_string() } else { format!("https://www.habbo.{hotel}") })
}

pub fn launcher_url(release: &str, base: &str) -> Result<String, Error> {
    if !valid_release(release) {
        return Err(Error::msg(format!("invalid release {release}")));
    }
    Ok(format!("{}/{release}/habbo-air/HabboAirLauncher.browser.js", base.trim_end_matches('/')))
}

pub fn fetch_json<F: Fetcher>(http: &F, url: &str) -> Result<Value, Error> {
    let bytes = http.get(url)?;
    let value: Value = serde_json::from_slice(&bytes)?;
    if !value.is_object() {
        return Err(Error::msg(format!("{url}: not a JSON object")));
    }
    Ok(value)
}

pub fn release_from_client_urls<F: Fetcher>(urls: &Value, http: &F) -> Result<String, Error> {
    let fallback = urls
        .get("html-windows-version")
        .or_else(|| urls.get("html-osx-version"))
        .and_then(Value::as_str)
        .filter(|value| valid_release(value));
    let manifest =
        urls.get("html-windows").or_else(|| urls.get("html-osx")).and_then(Value::as_str).filter(|value| value.starts_with("https://"));
    if let Some(manifest) = manifest {
        match fetch_json(http, manifest) {
            Ok(native) => {
                if let Some(release) = native.get("releaseId").and_then(Value::as_str).filter(|value| valid_release(value)) {
                    return Ok(release.to_string());
                }
            }
            Err(error) => {
                if let Some(fallback) = fallback {
                    return Ok(fallback.to_string());
                }
                return Err(error);
            }
        }
    }
    if let Some(fallback) = fallback {
        return Ok(fallback.to_string());
    }
    Err(Error::msg("clienturls has no usable html release"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub release: String,
    pub major: String,
}

pub fn discover_one<F: Fetcher>(http: &F, hotel: &str) -> Result<Found, Error> {
    let urls = fetch_json(http, &format!("{}/gamedata/clienturls", site_for(hotel)?))?;
    let release = release_from_client_urls(&urls, http)?;
    let major = major_of(&release)?;
    Ok(Found { release, major })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_server_errors() {
        let mut calls = 0;
        let result = with_retries(
            || {
                calls += 1;
                if calls == 1 { Err(HttpError::Status { url: "fixture".into(), status: 503 }) } else { Ok(b"payload".to_vec()) }
            },
            0,
        )
        .expect("body");
        assert_eq!(result, b"payload");
        assert_eq!(calls, 2);
    }

    #[test]
    fn stops_on_client_errors() {
        let mut calls = 0;
        let result = with_retries(
            || {
                calls += 1;
                Err(HttpError::Status { url: "fixture".into(), status: 404 })
            },
            0,
        );
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn stops_after_three_attempts() {
        let mut calls = 0;
        let result = with_retries(
            || {
                calls += 1;
                Err(HttpError::Status { url: "fixture".into(), status: 503 })
            },
            0,
        );
        assert!(result.is_err());
        assert_eq!(calls, 3);
    }

    #[test]
    fn selects_retryable_statuses() {
        assert!(retryable_status(403));
        assert!(retryable_status(408));
        assert!(retryable_status(429));
        assert!(retryable_status(500));
        assert!(retryable_status(503));
        assert!(!retryable_status(400));
        assert!(!retryable_status(404));
    }
}
