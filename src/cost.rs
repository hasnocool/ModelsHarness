//! Subsystem 4: account-aware free-tier eligibility and hard cost boundaries.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Eligibility { VerifiedFree, Paid, Promotional, Ineligible, Unknown }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuotaSnapshot {
    pub requests_per_minute: Option<u64>,
    pub requests_per_day: Option<u64>,
    pub tokens_per_minute: Option<u64>,
    pub tokens_per_day: Option<u64>,
    pub remaining_requests: Option<u64>,
    pub remaining_tokens: Option<u64>,
    pub resets_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEligibility {
    pub provider: String,
    pub model_id: String,
    pub account_scope: String,
    pub status: Eligibility,
    pub verified_at: Option<chrono::DateTime<chrono::Utc>>,
    pub evidence: String,
    pub quota: QuotaSnapshot,
}

#[derive(Debug, Clone, Copy)]
pub struct CostPolicy { pub free_only: bool, pub allow_promotional: bool }

impl Default for CostPolicy {
    fn default() -> Self { Self { free_only: true, allow_promotional: false } }
}

impl CostPolicy {
    /// Fail closed: unknown pricing/eligibility is never admitted as free.
    pub fn permits(&self, eligibility: Eligibility) -> bool {
        if !self.free_only { return eligibility != Eligibility::Ineligible; }
        matches!(eligibility, Eligibility::VerifiedFree)
            || (self.allow_promotional && eligibility == Eligibility::Promotional)
    }
}
