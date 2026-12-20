//! Inference dispatch with mandatory fresh account eligibility revalidation.
use crate::{cost::{CostPolicy, Eligibility}, database::{DatabaseError, HistoryDatabase}, eligibility::{EligibilityError, EligibilityVerifier}, model::ModelRecord};
use async_trait::async_trait;
use chrono::{Duration as ChronoDuration, Utc};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    #[error(transparent)]
    Eligibility(#[from] EligibilityError),
    #[error(transparent)]
    Database(#[from] DatabaseError),
    #[error("dispatch denied: {0}")]
    Denied(String),
    #[error("provider dispatch failed: {0}")]
    Provider(String),
}

#[async_trait]
pub trait InferenceTransport: Send + Sync {
    async fn send(&self, provider: &str, model_id: &str, request: Value) -> Result<Value, String>;
}

pub struct DispatchPolicy {
    pub cost: CostPolicy,
    pub account_scope: String,
    pub max_eligibility_age: ChronoDuration,
}

pub struct SafeDispatcher<V, T> {
    verifier: V,
    transport: T,
    history: HistoryDatabase,
    policy: DispatchPolicy,
}

impl<V: EligibilityVerifier, T: InferenceTransport> SafeDispatcher<V, T> {
    pub fn new(verifier: V, transport: T, history: HistoryDatabase, policy: DispatchPolicy) -> Self {
        Self { verifier, transport, history, policy }
    }

    /// Verifies eligibility immediately before transport.send. No cached route eligibility is trusted.
    pub async fn dispatch(&self, model: &ModelRecord, request: Value) -> Result<Value, DispatchError> {
        if self.policy.account_scope.trim().is_empty() {
            return Err(DispatchError::Denied("account scope is required".into()));
        }
        let eligibility = self.verifier.verify(&self.policy.account_scope, model).await?;
        self.history.record_eligibility(&eligibility).await?;
        let verified_at = eligibility.verified_at.ok_or_else(|| DispatchError::Denied("eligibility has no verification timestamp".into()))?;
        let age = Utc::now().signed_duration_since(verified_at);
        if age < ChronoDuration::zero() || age > self.policy.max_eligibility_age {
            self.history.record_routing_decision(&self.policy.account_scope, &model.provider, &model.model_id, "denied_stale_eligibility", &serde_json::json!({"age_seconds": age.num_seconds()})).await?;
            return Err(DispatchError::Denied("eligibility evidence is stale or has a future timestamp".into()));
        }
        if eligibility.account_scope != self.policy.account_scope
            || eligibility.provider != model.provider
            || eligibility.model_id != model.model_id {
            self.history.record_routing_decision(&self.policy.account_scope, &model.provider, &model.model_id, "denied_scope_mismatch", &Value::Null).await?;
            return Err(DispatchError::Denied("eligibility evidence does not match account/provider/model".into()));
        }
        if !self.policy.cost.permits(eligibility.status) || eligibility.status != Eligibility::VerifiedFree {
            self.history.record_routing_decision(&self.policy.account_scope, &model.provider, &model.model_id, "denied_cost_policy", &serde_json::json!({"eligibility": eligibility.status})).await?;
            return Err(DispatchError::Denied("current account eligibility does not satisfy the free-only dispatch policy".into()));
        }
        if eligibility.quota.remaining_requests == Some(0) || eligibility.quota.remaining_tokens == Some(0) {
            self.history.record_routing_decision(&self.policy.account_scope, &model.provider, &model.model_id, "denied_quota_exhausted", &Value::Null).await?;
            return Err(DispatchError::Denied("account quota is exhausted".into()));
        }
        self.history.record_routing_decision(&self.policy.account_scope, &model.provider, &model.model_id, "dispatch_authorized", &serde_json::json!({"eligibility_verified_at": verified_at})).await?;
        self.transport.send(&model.provider, &model.model_id, request).await.map_err(DispatchError::Provider)
    }
}
