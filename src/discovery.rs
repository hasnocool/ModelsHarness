//! Subsystem 1: provider discovery and lossless metadata capture.
use crate::model::ModelRecord;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverySnapshot {
    pub provider: String,
    pub fetched_at: DateTime<Utc>,
    pub api_version: Option<String>,
    /// Exact decoded JSON response from the provider; never normalize this field.
    pub raw_payload: Value,
    pub models: Vec<ModelRecord>,
}

#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    #[error("provider discovery failed: {0}")]
    Provider(String),
    #[error("invalid provider response: {0}")]
    InvalidResponse(String),
}

#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn provider_id(&self) -> &str;
    async fn discover_models(&self) -> Result<DiscoverySnapshot, DiscoveryError>;
}
