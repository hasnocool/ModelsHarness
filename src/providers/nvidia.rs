//! NVIDIA API Catalog discovery through its OpenAI-compatible /v1/models endpoint.
use crate::{
    discovery::{DiscoveryError, DiscoverySnapshot, ModelProvider},
    model::{ModelRecord, Pricing, PricingClassification},
};
use async_trait::async_trait;
use chrono::Utc;
use reqwest::{header, Client, Url};
use serde_json::{Value, json};
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://integrate.api.nvidia.com/v1/";

pub struct NvidiaProvider {
    client: Client,
    base_url: Url,
    api_key: String,
}

impl NvidiaProvider {
    /// Construct with an NVIDIA API key. Prefer loading the key from NVIDIA_API_KEY.
    pub fn new(api_key: impl Into<String>) -> Result<Self, DiscoveryError> {
        Self::with_base_url(api_key, DEFAULT_BASE_URL)
    }

    /// Custom base URL is useful for compatible gateways and deterministic tests.
    pub fn with_base_url(
        api_key: impl Into<String>,
        base_url: &str,
    ) -> Result<Self, DiscoveryError> {
        let base_url = Url::parse(base_url)
            .map_err(|e| DiscoveryError::InvalidResponse(format!("invalid NVIDIA base URL: {e}")))?;
        if base_url.scheme() != "https" && !base_url.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1") {
            return Err(DiscoveryError::InvalidResponse("NVIDIA endpoint must use HTTPS (localhost is allowed for tests)".into()));
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("models-harness/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| DiscoveryError::Provider(format!("HTTP client initialization failed: {e}")))?;
        Ok(Self { client, base_url, api_key: api_key.into() })
    }
}

#[async_trait]
impl ModelProvider for NvidiaProvider {
    fn provider_id(&self) -> &str { "nvidia" }

    async fn discover_models(&self) -> Result<DiscoverySnapshot, DiscoveryError> {
        if self.api_key.trim().is_empty() {
            return Err(DiscoveryError::Provider("NVIDIA_API_KEY is missing".into()));
        }
        let endpoint = self.base_url.join("models")
            .map_err(|e| DiscoveryError::InvalidResponse(format!("invalid NVIDIA models URL: {e}")))?;
        let response = self.client.get(endpoint)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.api_key))
            .send().await
            .map_err(|e| DiscoveryError::Provider(format!("NVIDIA catalog request failed: {e}")))?;
        let status = response.status();
        let bytes = response.bytes().await
            .map_err(|e| DiscoveryError::Provider(format!("NVIDIA response read failed: {e}")))?;
        if !status.is_success() {
            return Err(DiscoveryError::Provider(format!("NVIDIA catalog returned HTTP {status}: {}", safe_body(&bytes))));
        }
        let raw_payload: Value = serde_json::from_slice(&bytes)
            .map_err(|e| DiscoveryError::InvalidResponse(format!("NVIDIA catalog JSON invalid: {e}")))?;
        let data = raw_payload.get("data").and_then(Value::as_array)
            .ok_or_else(|| DiscoveryError::InvalidResponse("NVIDIA catalog response is missing data[]".into()))?;
        let models = data.iter().filter_map(normalize_model).collect();
        Ok(DiscoverySnapshot {
            provider: self.provider_id().into(),
            fetched_at: Utc::now(),
            api_version: Some("NVIDIA OpenAI-compatible v1".into()),
            raw_payload,
            models,
        })
    }
}

fn normalize_model(value: &Value) -> Option<ModelRecord> {
    let model_id = value.get("id")?.as_str()?.to_owned();
    let display_name = value.get("name").and_then(Value::as_str).map(str::to_owned);
    Some(ModelRecord {
        provider: "nvidia".into(),
        model_id,
        display_name,
        family: value.get("owned_by").and_then(Value::as_str).map(str::to_owned),
        context_window: value.get("context_length").and_then(Value::as_u64),
        max_output_tokens: value.get("max_output_tokens").and_then(Value::as_u64),
        input_modalities: Default::default(),
        output_modalities: ["text".to_owned()].into_iter().collect(),
        advertised_capabilities: Default::default(),
        verified_capabilities: Default::default(),
        pricing: Pricing { classification: PricingClassification::Unknown, ..Default::default() },
        source: "https://integrate.api.nvidia.com/v1/models".into(),
        discovered_at: Utc::now(),
        metadata: value.clone(),
    })
}

fn safe_body(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.chars().take(512).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_catalog_without_inventing_capabilities_or_free_pricing() {
        let model = normalize_model(&json!({"id":"nvidia/example","owned_by":"nvidia"})).unwrap();
        assert_eq!(model.model_id, "nvidia/example");
        assert!(model.verified_capabilities.is_empty());
        assert_eq!(model.pricing.classification, PricingClassification::Unknown);
    }


    #[tokio::test]
    async fn sends_bearer_auth_and_parses_mock_catalog() {
        use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 4096];
            let count = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..count]).to_ascii_lowercase();
            assert!(request.contains("authorization: bearer test-secret"));
            let body = r#"{"data":[{"id":"nvidia/mock-model","owned_by":"nvidia"}]}"#;
            let response = format!(
                "HTTP/1.1 200 OK\\r\\ncontent-type: application/json\\r\\ncontent-length: {}\\r\\nconnection: close\\r\\n\\r\\n{}",
                body.len(), body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let provider = NvidiaProvider::with_base_url("test-secret", &format!("http://{address}/v1/")).unwrap();
        let snapshot = provider.discover_models().await.unwrap();
        server.await.unwrap();
        assert_eq!(snapshot.models.len(), 1);
        assert_eq!(snapshot.models[0].model_id, "nvidia/mock-model");
    }

    #[test]
    fn rejects_non_https_remote_endpoint() {
        assert!(NvidiaProvider::with_base_url("key", "http://example.com/v1/").is_err());
    }
}
