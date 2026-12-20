//! Subsystem 3: measured availability and latency. Catalog membership is not health.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityStatus { Available, Degraded, Unavailable, Unknown }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMeasurement {
    pub measured_at: DateTime<Utc>,
    pub ttft_ms: Option<u64>,
    pub total_latency_ms: Option<u64>,
    pub tokens_per_second: Option<f64>,
    pub http_status: Option<u16>,
    pub error: Option<String>,
    pub sample_size: u32,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens_estimated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelHealth {
    pub status: AvailabilityStatus,
    pub last_checked: DateTime<Utc>,
    pub latest: Option<PerformanceMeasurement>,
}

#[derive(Debug, Default)]
pub struct AvailabilityIndex { entries: BTreeMap<String, ModelHealth> }

impl AvailabilityIndex {
    pub fn record(&mut self, provider: &str, model: &str, health: ModelHealth) {
        self.entries.insert(format!("{provider}/{model}"), health);
    }
    pub fn get(&self, provider: &str, model: &str) -> Option<&ModelHealth> {
        self.entries.get(&format!("{provider}/{model}"))
    }
    pub fn available_keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().filter(|(_, h)| h.status == AvailabilityStatus::Available).map(|(k, _)| k.as_str())
    }
}
