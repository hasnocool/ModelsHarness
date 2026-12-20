//! Account-scoped free-tier verification. Catalog pricing alone is not account evidence.
use crate::{cost::{Eligibility, ModelEligibility, QuotaSnapshot}, model::{ModelRecord, PricingClassification}};
use async_trait::async_trait;
use chrono::Utc;
use reqwest::{header, Client, Url};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum EligibilityError {
    #[error("eligibility provider request failed: {0}")]
    Request(String),
    #[error("eligibility response was invalid: {0}")]
    InvalidResponse(String),
    #[error("unsupported provider eligibility API: {0}")]
    Unsupported(String),
}

#[async_trait]
pub trait EligibilityVerifier: Send + Sync {
    async fn verify(&self, account_scope: &str, model: &ModelRecord) -> Result<ModelEligibility, EligibilityError>;
}

const OPENROUTER_KEY_ENDPOINT: &str = "https://openrouter.ai/api/v1/key";

pub struct OpenRouterEligibilityVerifier {
    client: Client,
    api_key: String,
    endpoint: Url,
}

impl OpenRouterEligibilityVerifier {
    pub fn new(api_key: impl Into<String>) -> Result<Self, EligibilityError> {
        Self::with_endpoint(api_key, OPENROUTER_KEY_ENDPOINT)
    }

    pub fn with_endpoint(api_key: impl Into<String>, account_endpoint: &str) -> Result<Self, EligibilityError> {
        let endpoint = Url::parse(account_endpoint)
            .map_err(|e| EligibilityError::InvalidResponse(format!("invalid account endpoint: {e}")))?;
        if endpoint.scheme() != "https" && !endpoint.host_str().is_some_and(|h| h == "localhost" || h == "127.0.0.1") {
            return Err(EligibilityError::InvalidResponse("account endpoint must use HTTPS".into()));
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("models-harness/", env!("CARGO_PKG_VERSION")))
            .build().map_err(|e| EligibilityError::Request(format!("HTTP client initialization failed: {e}")))?;
        Ok(Self { client, api_key: api_key.into(), endpoint })
    }
}

#[async_trait]
impl EligibilityVerifier for OpenRouterEligibilityVerifier {
    async fn verify(&self, account_scope: &str, model: &ModelRecord) -> Result<ModelEligibility, EligibilityError> {
        if self.api_key.trim().is_empty() || account_scope.trim().is_empty() {
            return Err(EligibilityError::InvalidResponse("API key and non-secret account scope are required".into()));
        }
        if model.provider != "openrouter" {
            return Err(EligibilityError::Unsupported(format!("OpenRouter verifier cannot verify provider {}", model.provider)));
        }
        let response = self.client.get(self.endpoint.clone())
            .header(header::AUTHORIZATION, format!("Bearer {}", self.api_key))
            .send().await.map_err(|e| EligibilityError::Request(format!("OpenRouter account verification failed: {e}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(EligibilityError::Request(format!("OpenRouter account endpoint returned HTTP {status}")));
        }
        let payload: Value = response.json().await
            .map_err(|e| EligibilityError::InvalidResponse(format!("invalid account JSON: {e}")))?;
        let data = payload.get("data").ok_or_else(|| EligibilityError::InvalidResponse("missing data object".into()))?;
        let limit_remaining = number(data.get("limit_remaining"));
        let usage = number(data.get("usage"));
        let free_daily = data.get("free_model_daily_requests");
        let is_free_variant = model.model_id.ends_with(":free");
        let daily_limit = free_daily.and_then(|v| v.get("limit")).and_then(Value::as_u64);
        let daily_remaining = free_daily.and_then(|v| v.get("remaining")).and_then(Value::as_u64);
        let credential_fingerprint = credential_fingerprint(&self.api_key);
        let status = match model.pricing.classification {
            PricingClassification::VerifiedFree
                if model.pricing.input_per_million == Some(0.0)
                    && model.pricing.output_per_million == Some(0.0) => Eligibility::VerifiedFree,
            PricingClassification::Paid => Eligibility::Paid,
            PricingClassification::Promotional => Eligibility::Promotional,
            _ => Eligibility::Unknown,
        };
        let quota = QuotaSnapshot {
            requests_per_minute: if is_free_variant { Some(20) } else { None },
            requests_per_day: if is_free_variant { daily_limit } else { None },
            remaining_requests: if is_free_variant { daily_remaining } else { None },
            ..Default::default()
        };
        Ok(ModelEligibility {
            provider: model.provider.clone(),
            model_id: model.model_id.clone(),
            account_scope: account_scope.to_owned(),
            status,
            verified_at: Some(Utc::now()),
            evidence: format!("OpenRouter GET /api/v1/key authenticated; credential_sha256={credential_fingerprint}; catalog pricing classification={:?}; key usage={:?}; key limit remaining USD={:?}", model.pricing.classification, usage, limit_remaining),
            quota,
        })
    }
}

fn credential_fingerprint(key: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(key.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn number(value: Option<&Value>) -> Option<f64> {
    value.and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
}

#[cfg(test)]
mod tests {
    use super::*;


    #[tokio::test]
    async fn verifies_account_key_and_captures_free_model_daily_quota() {
        use crate::model::{Pricing, PricingClassification};
        use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 2048];
            let count = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..count]).to_ascii_lowercase();
            assert!(request.contains("authorization: bearer test-key"));
            let body = r#"{"data":{"label":"test-key","is_free_tier":true,"free_model_daily_requests":{"used":7,"limit":50,"remaining":43},"usage":0.0,"limit_remaining":null}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\\r\\ncontent-type: application/json\\r\\ncontent-length: {}\\r\\nconnection: close\\r\\n\\r\\n{}",
                body.len(), body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });
        let verifier = OpenRouterEligibilityVerifier::with_endpoint(
            "test-key", &format!("http://{address}/api/v1/key")
        ).unwrap();
        let model = ModelRecord {
            provider: "openrouter".into(),
            model_id: "vendor/model:free".into(),
            display_name: None, family: None, context_window: Some(4096), max_output_tokens: None,
            input_modalities: Default::default(), output_modalities: Default::default(),
            advertised_capabilities: Default::default(), verified_capabilities: Default::default(),
            pricing: Pricing {
                input_per_million: Some(0.0), output_per_million: Some(0.0),
                currency: Some("USD".into()), classification: PricingClassification::VerifiedFree,
            },
            source: "fixture".into(), discovered_at: Utc::now(), metadata: Value::Null,
        };
        let eligibility = verifier.verify("account-test", &model).await.unwrap();
        server.await.unwrap();
        assert_eq!(eligibility.status, Eligibility::VerifiedFree);
        assert_eq!(eligibility.quota.requests_per_minute, Some(20));
        assert_eq!(eligibility.quota.requests_per_day, Some(50));
        assert_eq!(eligibility.quota.remaining_requests, Some(43));
        assert!(!eligibility.evidence.contains("test-key"));
    }

    #[test]
    fn refuses_insecure_remote_account_endpoint() {
        assert!(OpenRouterEligibilityVerifier::with_endpoint("key", "http://example.com/api/v1/key").is_err());
    }

}
