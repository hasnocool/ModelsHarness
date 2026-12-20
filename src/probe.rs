//! Streaming inference probes for OpenAI-compatible provider endpoints.
use crate::availability::{AvailabilityStatus, PerformanceMeasurement};
use chrono::Utc;
use reqwest::{header, Client, Url};
use serde_json::{Value, json};
use std::{sync::Arc, time::{Duration, Instant}};
use tokio::sync::Semaphore;

pub struct ProbeConfig {
    pub provider: String,
    pub endpoint: Url,
    pub api_key: Option<String>,
    pub timeout: Duration,
    pub max_concurrency: usize,
}

impl ProbeConfig {
    pub fn new(provider: impl Into<String>, endpoint: &str, api_key: Option<String>) -> Result<Self, ProbeError> {
        let endpoint = Url::parse(endpoint).map_err(|e| ProbeError::Configuration(format!("invalid endpoint: {e}")))?;
        if endpoint.scheme() != "https" && !endpoint.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1") {
            return Err(ProbeError::Configuration("probe endpoint must use HTTPS (localhost is allowed for tests)".into()));
        }
        Ok(Self { provider: provider.into(), endpoint, api_key, timeout: Duration::from_secs(90), max_concurrency: 4 })
    }
}

pub struct ProbeRequest {
    pub model_id: String,
    pub prompt: String,
    pub max_tokens: u32,
}

pub struct ProbeResult {
    pub status: AvailabilityStatus,
    pub measurement: PerformanceMeasurement,
    pub retry_after: Option<Duration>,
    pub output_tokens_estimated: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("invalid probe configuration: {0}")]
    Configuration(String),
    #[error("probe request failed: {0}")]
    Request(String),
    #[error("probe timed out")]
    Timeout,
    #[error("probe concurrency semaphore is closed")]
    SemaphoreClosed,
}

pub struct StreamingProbe {
    config: ProbeConfig,
    client: Client,
    permits: Arc<Semaphore>,
}

impl StreamingProbe {
    pub fn new(config: ProbeConfig) -> Result<Self, ProbeError> {
        if config.max_concurrency == 0 {
            return Err(ProbeError::Configuration("max_concurrency must be greater than zero".into()));
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(config.timeout)
            .user_agent(concat!("models-harness/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| ProbeError::Configuration(format!("HTTP client initialization failed: {e}")))?;
        let permits = Arc::new(Semaphore::new(config.max_concurrency));
        Ok(Self { config, client, permits })
    }

    /// Measures first non-empty streamed content, total wall time, and token throughput.
    /// Dropping this future cancels the in-flight request and releases its concurrency permit.
    pub async fn run(&self, request: ProbeRequest) -> Result<ProbeResult, ProbeError> {
        let operation = async {
            let _permit = self.permits.clone().acquire_owned().await.map_err(|_| ProbeError::SemaphoreClosed)?;
            self.run_inner(request).await
        };
        tokio::time::timeout(self.config.timeout, operation).await.map_err(|_| ProbeError::Timeout)?
    }

    async fn run_inner(&self, request: ProbeRequest) -> Result<ProbeResult, ProbeError> {
        let started = Instant::now();
        let body = json!({
            "model": request.model_id,
            "messages": [{"role":"user","content":request.prompt}],
            "max_tokens": request.max_tokens,
            "stream": true,
            "stream_options": {"include_usage": true}
        });
        let mut builder = self.client.post(self.config.endpoint.clone()).json(&body);
        if let Some(key) = self.config.api_key.as_deref().filter(|k| !k.trim().is_empty()) {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {key}"));
        }
        let response = builder.send().await.map_err(|e| ProbeError::Request(format!("{}: {e}", self.config.provider)))?;
        let status = response.status();
        let retry_after = response.headers().get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok()).and_then(|s| s.parse::<u64>().ok()).map(Duration::from_secs);
        if !status.is_success() {
            let code = status.as_u16();
            let message = format!("provider returned HTTP {status}");
            let measurement = PerformanceMeasurement {
                measured_at: Utc::now(), ttft_ms: None, total_latency_ms: Some(started.elapsed().as_millis() as u64),
                tokens_per_second: None, http_status: Some(code), error: Some(message),
                sample_size: 1, output_tokens: None, output_tokens_estimated: false,
            };
            return Ok(ProbeResult { status: if code == 429 || code >= 500 { AvailabilityStatus::Unavailable } else { AvailabilityStatus::Unavailable },
                measurement, retry_after, output_tokens_estimated: false });
        }

        let mut response = response;
        let mut pending = Vec::<u8>::new();
        let mut first_token_at = None;
        let mut content_chars = 0usize;
        let mut reported_tokens = None;
        let mut saw_done = false;
        while let Some(chunk) = response.chunk().await.map_err(|e| ProbeError::Request(format!("stream read failed: {e}")))? {
            pending.extend_from_slice(&chunk);
            while let Some(newline) = pending.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = pending.drain(..=newline).collect();
                let line = String::from_utf8_lossy(&line);
                if let Some(data) = line.trim().strip_prefix("data:") {
                    let data = data.trim();
                    if data == "[DONE]" { saw_done = true; continue; }
                    if let Ok(event) = serde_json::from_str::<Value>(data) {
                        if let Some(usage) = event.pointer("/usage/completion_tokens").and_then(Value::as_u64) {
                            reported_tokens = Some(usage);
                        }
                        if let Some(delta) = event.pointer("/choices/0/delta/content").and_then(Value::as_str) {
                            if !delta.is_empty() {
                                first_token_at.get_or_insert_with(|| started.elapsed());
                                content_chars = content_chars.saturating_add(delta.chars().count());
                            }
                        }
                    }
                }
            }
            if saw_done { break; }
        }
        let total = started.elapsed();
        let ttft = first_token_at.map(|d| d.as_millis() as u64);
        let estimated = reported_tokens.is_none();
        let output_tokens = reported_tokens.or_else(|| if content_chars > 0 { Some((content_chars as u64).div_ceil(4)) } else { None });
        let tps = output_tokens.zip(total.as_secs_f64().gt(&0.0).then_some(total.as_secs_f64()))
            .map(|(tokens, seconds)| tokens as f64 / seconds);
        let health = if first_token_at.is_some() { AvailabilityStatus::Available } else { AvailabilityStatus::Degraded };
        let measurement = PerformanceMeasurement {
            measured_at: Utc::now(), ttft_ms: ttft, total_latency_ms: Some(total.as_millis() as u64),
            tokens_per_second: tps, http_status: Some(status.as_u16()),
            error: if first_token_at.is_none() { Some("stream completed without non-empty content".into()) } else { None },
            sample_size: 1, output_tokens, output_tokens_estimated: estimated,
        };
        Ok(ProbeResult { status: health, measurement, retry_after, output_tokens_estimated: estimated })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_insecure_remote_probe_endpoint() {
        assert!(ProbeConfig::new("test", "http://example.com/v1/chat/completions", None).is_err());
    }


    #[tokio::test]
    async fn measures_stream_ttft_and_provider_reported_token_throughput() {
        use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 4096];
            let _ = socket.read(&mut request).await.unwrap();
            let body = concat!(
                "data: {\\\"choices\\\":[{\\\"delta\\\":{\\\"content\\\":\\\"hello\\\"}}]}\\n\\n",
                "data: {\\\"choices\\\":[{\\\"delta\\\":{\\\"content\\\":\\\" world\\\"}}],\\\"usage\\\":{\\\"completion_tokens\\\":2}}\\n\\n",
                "data: [DONE]\\n\\n"
            );
            let response = format!(
                "HTTP/1.1 200 OK\\r\\ncontent-type: text/event-stream\\r\\ncontent-length: {}\\r\\nconnection: close\\r\\n\\r\\n{}",
                body.len(), body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let config = ProbeConfig::new("test", &format!("http://{address}/v1/chat/completions"), None).unwrap();
        let probe = StreamingProbe::new(config).unwrap();
        let result = probe.run(ProbeRequest { model_id: "mock".into(), prompt: "hello".into(), max_tokens: 8 }).await.unwrap();
        server.await.unwrap();
        assert_eq!(result.status, AvailabilityStatus::Available);
        assert!(result.measurement.ttft_ms.is_some());
        assert_eq!(result.measurement.output_tokens, Some(2));
        assert!(!result.output_tokens_estimated);
    }

    #[tokio::test]
    async fn enforces_nonzero_concurrency() {
        let config = ProbeConfig::new("test", "https://example.com/v1/chat/completions", None).unwrap();
        let mut config = config;
        config.max_concurrency = 0;
        assert!(StreamingProbe::new(config).is_err());
    }
}
