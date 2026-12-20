//! OpenRouter complete model catalog discovery, including non-text modalities and pagination.
use crate::{
    discovery::{DiscoveryError, DiscoverySnapshot, ModelProvider},
    model::{Capability, ModelRecord, Pricing, PricingClassification},
};
use async_trait::async_trait;
use chrono::Utc;
use reqwest::{header, Client, Url};
use serde_json::Value;
use std::time::Duration;

const CATALOG_URL: &str = "https://openrouter.ai/api/v1/models?output_modalities=all";

pub struct OpenRouterProvider {
    client: Client,
    api_key: Option<String>,
    catalog_url: Url,
}

impl OpenRouterProvider {
    /// Catalog discovery is public; an API key is optional and may improve account attribution.
    pub fn new(api_key: Option<String>) -> Result<Self, DiscoveryError> {
        Self::with_catalog_url(api_key, CATALOG_URL)
    }

    pub fn with_catalog_url(
        api_key: Option<String>,
        catalog_url: &str,
    ) -> Result<Self, DiscoveryError> {
        let catalog_url = Url::parse(catalog_url)
            .map_err(|e| DiscoveryError::InvalidResponse(format!("invalid OpenRouter catalog URL: {e}")))?;
        if catalog_url.scheme() != "https" && !catalog_url.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1") {
            return Err(DiscoveryError::InvalidResponse("OpenRouter endpoint must use HTTPS (localhost is allowed for tests)".into()));
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("models-harness/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| DiscoveryError::Provider(format!("HTTP client initialization failed: {e}")))?;
        Ok(Self { client, api_key, catalog_url })
    }
}

#[async_trait]
impl ModelProvider for OpenRouterProvider {
    fn provider_id(&self) -> &str { "openrouter" }

    async fn discover_models(&self) -> Result<DiscoverySnapshot, DiscoveryError> {
        let mut next = Some(self.catalog_url.clone());
        let mut pages = Vec::new();
        let mut normalized = Vec::new();
        let mut seen = std::collections::HashSet::new();

        while let Some(url) = next.take() {
            if url.scheme() != "https" && !url.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1") {
                return Err(DiscoveryError::InvalidResponse("OpenRouter pagination URL is not HTTPS".into()));
            }
            if url.host_str() != self.catalog_url.host_str() {
                return Err(DiscoveryError::InvalidResponse("OpenRouter pagination changed host; refusing request".into()));
            }
            if !seen.insert(url.as_str().to_owned()) {
                return Err(DiscoveryError::InvalidResponse("OpenRouter pagination loop detected".into()));
            }
            if pages.len() >= 100 {
                return Err(DiscoveryError::InvalidResponse("OpenRouter catalog exceeded 100 pages".into()));
            }

            let mut request = self.client.get(url.clone());
            if let Some(key) = self.api_key.as_deref().filter(|s| !s.trim().is_empty()) {
                request = request.header(header::AUTHORIZATION, format!("Bearer {key}"));
            }
            let response = request.send().await
                .map_err(|e| DiscoveryError::Provider(format!("OpenRouter catalog request failed: {e}")))?;
            let status = response.status();
            let bytes = response.bytes().await
                .map_err(|e| DiscoveryError::Provider(format!("OpenRouter response read failed: {e}")))?;
            if !status.is_success() {
                return Err(DiscoveryError::Provider(format!("OpenRouter catalog returned HTTP {status}: {}", safe_body(&bytes))));
            }
            let payload: Value = serde_json::from_slice(&bytes)
                .map_err(|e| DiscoveryError::InvalidResponse(format!("OpenRouter catalog JSON invalid: {e}")))?;
            let data = payload.get("data").and_then(Value::as_array)
                .ok_or_else(|| DiscoveryError::InvalidResponse("OpenRouter catalog response is missing data[]".into()))?;
            normalized.extend(data.iter().filter_map(normalize_model));
            next = payload.get("links").and_then(|v| v.get("next")).and_then(Value::as_str)
                .map(|link| url.join(link).map_err(|e| DiscoveryError::InvalidResponse(format!("invalid OpenRouter next link: {e}"))))
                .transpose()?;
            pages.push(payload);
        }

        let raw_payload = serde_json::json!({
            "provider": "openrouter",
            "catalog_url": self.catalog_url.as_str(),
            "page_count": pages.len(),
            "pages": pages
        });
        Ok(DiscoverySnapshot {
            provider: self.provider_id().into(),
            fetched_at: Utc::now(),
            api_version: Some("OpenRouter API v1".into()),
            raw_payload,
            models: normalized,
        })
    }
}

fn normalize_model(value: &Value) -> Option<ModelRecord> {
    let model_id = value.get("id")?.as_str()?.to_owned();
    let architecture = value.get("architecture").unwrap_or(&Value::Null);
    let input_modalities = string_set(architecture.get("input_modalities"));
    let output_modalities = string_set(architecture.get("output_modalities"));
    let supported = string_set(value.get("supported_parameters"));
    let mut advertised_capabilities = std::collections::BTreeSet::new();
    if supported.contains("tools") || supported.contains("tool_choice") {
        advertised_capabilities.insert(Capability::ToolCalling);
    }
    if supported.contains("response_format") || supported.contains("structured_outputs") {
        advertised_capabilities.insert(Capability::StructuredOutput);
    }
    if supported.contains("stream") {
        advertised_capabilities.insert(Capability::Streaming);
    }
    if input_modalities.contains("image") { advertised_capabilities.insert(Capability::Vision); }
    if input_modalities.contains("audio") { advertised_capabilities.insert(Capability::AudioInput); }
    if output_modalities.contains("audio") { advertised_capabilities.insert(Capability::AudioOutput); }

    let pricing_value = value.get("pricing").unwrap_or(&Value::Null);
    let input = decimal(pricing_value.get("prompt"));
    let output = decimal(pricing_value.get("completion"));
    let classification = match (input, output) {
        (Some(i), Some(o)) if i == 0.0 && o == 0.0 => PricingClassification::VerifiedFree,
        (Some(_), Some(_)) => PricingClassification::Paid,
        _ => PricingClassification::Unknown,
    };
    let pricing = Pricing {
        input_per_million: input.map(|v| v * 1_000_000.0),
        output_per_million: output.map(|v| v * 1_000_000.0),
        currency: Some("USD".into()),
        classification,
    };

    Some(ModelRecord {
        provider: "openrouter".into(),
        model_id,
        display_name: value.get("name").and_then(Value::as_str).map(str::to_owned),
        family: value.get("canonical_slug").and_then(Value::as_str).map(str::to_owned),
        context_window: value.get("context_length").and_then(Value::as_u64),
        max_output_tokens: value.pointer("/top_provider/max_completion_tokens").and_then(Value::as_u64),
        input_modalities,
        output_modalities,
        advertised_capabilities,
        verified_capabilities: Default::default(),
        pricing,
        source: "https://openrouter.ai/api/v1/models?output_modalities=all".into(),
        discovered_at: Utc::now(),
        metadata: value.clone(),
    })
}

fn string_set(value: Option<&Value>) -> std::collections::BTreeSet<String> {
    value.and_then(Value::as_array).into_iter().flatten()
        .filter_map(Value::as_str).map(str::to_owned).collect()
}

fn decimal(value: Option<&Value>) -> Option<f64> {
    value.and_then(|v| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_f64()))
}

fn safe_body(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).chars().take(512).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_openrouter_pricing_modalities_and_advertised_capabilities() {
        let model = normalize_model(&json!({
            "id":"vendor/free-model",
            "name":"Free Model",
            "context_length":32768,
            "architecture":{"input_modalities":["text","image"],"output_modalities":["text"]},
            "pricing":{"prompt":"0","completion":"0"},
            "supported_parameters":["tools","stream","response_format"]
        })).unwrap();
        assert_eq!(model.context_window, Some(32768));
        assert_eq!(model.pricing.classification, PricingClassification::VerifiedFree);
        assert!(model.advertised_capabilities.contains(&Capability::ToolCalling));
        assert!(model.advertised_capabilities.contains(&Capability::Vision));
        assert!(model.verified_capabilities.is_empty());
    }


    #[tokio::test]
    async fn follows_all_catalog_pages_and_preserves_each_page_payload() {
        use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let first = serde_json::json!({
            "data":[{"id":"vendor/page-one","pricing":{"prompt":"0","completion":"0"}}],
            "links":{"next":format!("http://{address}/page-2")}
        }).to_string();
        let second = serde_json::json!({
            "data":[{"id":"vendor/page-two","pricing":{"prompt":"0","completion":"0"}}],
            "links":{"next":null}
        }).to_string();
        tokio::spawn(async move {
            for body in [first, second] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0_u8; 2048];
                let _ = socket.read(&mut request).await.unwrap();
                let response = format!(
                    "HTTP/1.1 200 OK\\r\\ncontent-type: application/json\\r\\ncontent-length: {}\\r\\nconnection: close\\r\\n\\r\\n{}",
                    body.len(), body
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let provider = OpenRouterProvider::with_catalog_url(None, &format!("http://{address}/models")).unwrap();
        let snapshot = provider.discover_models().await.unwrap();
        assert_eq!(snapshot.models.len(), 2);
        assert_eq!(snapshot.raw_payload["page_count"], 2);
        assert_eq!(snapshot.raw_payload["pages"][1]["data"][0]["id"], "vendor/page-two");
    }

    #[test]
    fn unknown_pricing_is_not_free() {
        let model = normalize_model(&json!({"id":"vendor/unknown","pricing":{}})).unwrap();
        assert_eq!(model.pricing.classification, PricingClassification::Unknown);
    }
}
