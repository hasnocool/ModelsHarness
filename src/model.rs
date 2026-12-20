use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub type ProviderId = String;
pub type ModelId = String;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    CodeGeneration, CodeReview, Reasoning, ToolCalling, StructuredOutput,
    Streaming, Vision, AudioInput, AudioOutput, JsonMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRecord {
    pub provider: ProviderId,
    pub model_id: ModelId,
    pub display_name: Option<String>,
    pub family: Option<String>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub input_modalities: BTreeSet<String>,
    pub output_modalities: BTreeSet<String>,
    pub advertised_capabilities: BTreeSet<Capability>,
    pub verified_capabilities: BTreeSet<Capability>,
    pub pricing: Pricing,
    pub source: String,
    pub discovered_at: chrono::DateTime<chrono::Utc>,
    pub metadata: serde_json::Value,
}

impl ModelRecord {
    pub fn key(&self) -> String { format!("{}/{}", self.provider, self.model_id) }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Pricing {
    /// Cost per million input tokens, in the provider's stated currency.
    pub input_per_million: Option<f64>,
    /// Cost per million output tokens, in the provider's stated currency.
    pub output_per_million: Option<f64>,
    pub currency: Option<String>,
    pub classification: PricingClassification,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PricingClassification {
    VerifiedFree,
    Paid,
    Promotional,
    #[default]
    Unknown,
}
