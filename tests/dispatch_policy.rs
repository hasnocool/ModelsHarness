use async_trait::async_trait;
use chrono::{Duration, Utc};
use models_harness::{
    cost::{CostPolicy, Eligibility, ModelEligibility, QuotaSnapshot},
    database::HistoryDatabase,
    dispatch::{DispatchPolicy, InferenceTransport, SafeDispatcher},
    eligibility::{EligibilityError, EligibilityVerifier},
    model::{ModelRecord, Pricing, PricingClassification},
};
use serde_json::{Value, json};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

struct FixedVerifier(ModelEligibility);
#[async_trait]
impl EligibilityVerifier for FixedVerifier {
    async fn verify(&self, _account_scope: &str, _model: &ModelRecord) -> Result<ModelEligibility, EligibilityError> {
        Ok(self.0.clone())
    }
}

struct CountingTransport(Arc<AtomicUsize>);
#[async_trait]
impl InferenceTransport for CountingTransport {
    async fn send(&self, _provider: &str, _model_id: &str, _request: Value) -> Result<Value, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"ok":true}))
    }
}

fn model() -> ModelRecord {
    ModelRecord {
        provider: "openrouter".into(),
        model_id: "vendor/free".into(),
        display_name: None,
        family: None,
        context_window: Some(8192),
        max_output_tokens: None,
        input_modalities: Default::default(),
        output_modalities: ["text".to_owned()].into_iter().collect(),
        advertised_capabilities: Default::default(),
        verified_capabilities: Default::default(),
        pricing: Pricing {
            input_per_million: Some(0.0),
            output_per_million: Some(0.0),
            currency: Some("USD".into()),
            classification: PricingClassification::VerifiedFree,
        },
        source: "fixture".into(),
        discovered_at: Utc::now(),
        metadata: json!({}),
    }
}

fn eligibility(status: Eligibility, account: &str, verified_at: chrono::DateTime<Utc>) -> ModelEligibility {
    ModelEligibility {
        provider: "openrouter".into(),
        model_id: "vendor/free".into(),
        account_scope: account.into(),
        status,
        verified_at: Some(verified_at),
        evidence: "test fixture".into(),
        quota: QuotaSnapshot { remaining_requests: Some(10), remaining_tokens: Some(1000), ..Default::default() },
    }
}

async fn dispatcher(
    dir: &std::path::Path,
    evidence: ModelEligibility,
    sent: Arc<AtomicUsize>,
) -> SafeDispatcher<FixedVerifier, CountingTransport> {
    let db = HistoryDatabase::connect(dir.join("history.sqlite")).await.unwrap();
    SafeDispatcher::new(
        FixedVerifier(evidence),
        CountingTransport(sent),
        db,
        DispatchPolicy {
            cost: CostPolicy::default(),
            account_scope: "account-A".into(),
            max_eligibility_age: Duration::seconds(60),
        },
    )
}

#[tokio::test]
async fn unknown_eligibility_never_reaches_transport() {
    let dir = tempfile::tempdir().unwrap();
    let sent = Arc::new(AtomicUsize::new(0));
    let d = dispatcher(dir.path(), eligibility(Eligibility::Unknown, "account-A", Utc::now()), sent.clone()).await;
    assert!(d.dispatch(&model(), json!({"prompt":"hello"})).await.is_err());
    assert_eq!(sent.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn stale_eligibility_never_reaches_transport() {
    let dir = tempfile::tempdir().unwrap();
    let sent = Arc::new(AtomicUsize::new(0));
    let d = dispatcher(dir.path(), eligibility(Eligibility::VerifiedFree, "account-A", Utc::now() - Duration::hours(1)), sent.clone()).await;
    assert!(d.dispatch(&model(), json!({"prompt":"hello"})).await.is_err());
    assert_eq!(sent.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn account_mismatch_never_reaches_transport() {
    let dir = tempfile::tempdir().unwrap();
    let sent = Arc::new(AtomicUsize::new(0));
    let d = dispatcher(dir.path(), eligibility(Eligibility::VerifiedFree, "account-B", Utc::now()), sent.clone()).await;
    assert!(d.dispatch(&model(), json!({"prompt":"hello"})).await.is_err());
    assert_eq!(sent.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn current_verified_free_eligibility_allows_dispatch() {
    let dir = tempfile::tempdir().unwrap();
    let sent = Arc::new(AtomicUsize::new(0));
    let d = dispatcher(dir.path(), eligibility(Eligibility::VerifiedFree, "account-A", Utc::now()), sent.clone()).await;
    assert_eq!(d.dispatch(&model(), json!({"prompt":"hello"})).await.unwrap(), json!({"ok":true}));
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}
