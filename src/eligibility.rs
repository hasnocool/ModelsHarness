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

pub struct OpenRouterEligibilityVerifier {
    client: Client,
    api_key: String,
    endpoint: Url,
}

impl OpenRouterEligibilityVerifier {
    pub fn new(api_key: impl Into<String>, account_endpoint: &str) -> Result<Self, EligibilityError> {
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
        let limit = number(data.get("limit"));
        let usage = number(data.get("usage"));
        let requests_per_interval = data.pointer("/rate_limit/requests").and_then(Value::as_u64);
        let interval = data.pointer("/rate_limit/interval").and_then(Value::as_str).unwrap_or_default();
        let status = match model.pricing.classification {
            PricingClassification::VerifiedFree
                if model.pricing.input_per_million == Some(0.0)
                    && model.pricing.output_per_million == Some(0.0) => Eligibility::VerifiedFree,
            PricingClassification::Paid => Eligibility::Paid,
            PricingClassification::Promotional => Eligibility::Promotional,
            _ => Eligibility::Unknown,
        };
        let quota = QuotaSnapshot {
            requests_per_minute: if interval.eq_ignore_ascii_case("minute") { requests_per_interval } else { None },
            requests_per_day: if interval.eq_ignore_ascii_case("day") { requests_per_interval } else { None },
            ..Default::default()
        };
        Ok(ModelEligibility {
            provider: model.provider.clone(),
            model_id: model.model_id.clone(),
            account_scope: account_scope.to_owned(),
            status,
            verified_at: Some(Utc::now()),
            evidence: format!("OpenRouter /auth/key authenticated; catalog pricing classification={:?}; account usage={:?}; account limit={:?}", model.pricing.classification, usage, limit),
            quota,
        })
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    value.and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_insecure_remote_account_endpoint() {
        assert!(OpenRouterEligibilityVerifier::new("key", "http://example.com/api/v1/auth/key").is_err());
    }
}
