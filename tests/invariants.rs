use models_harness::{
    availability::{AvailabilityIndex, AvailabilityStatus, ModelHealth},
    cost::{CostPolicy, Eligibility, ModelEligibility, QuotaSnapshot},
    model::{Capability, ModelRecord, Pricing, PricingClassification},
    registry::ModelRegistry,
    router::{select_model, RouteRequirements, RoutingError},
};
use chrono::Utc;
use std::collections::BTreeSet;

fn model() -> ModelRecord {
    ModelRecord {
        provider: "nvidia".into(), model_id: "coding-model".into(), display_name: None,
        family: None, context_window: Some(32_000), max_output_tokens: None,
        input_modalities: BTreeSet::new(), output_modalities: BTreeSet::new(),
        advertised_capabilities: [Capability::CodeGeneration].into_iter().collect(),
        verified_capabilities: [Capability::CodeGeneration].into_iter().collect(),
        pricing: Pricing { classification: PricingClassification::VerifiedFree, ..Default::default() },
        source: "test".into(), discovered_at: Utc::now(), metadata: serde_json::json!({}),
    }
}
fn eligibility(status: Eligibility) -> ModelEligibility {
    ModelEligibility { provider: "nvidia".into(), model_id: "coding-model".into(),
        account_scope: "test-account".into(), status, verified_at: Some(Utc::now()),
        evidence: "fixture".into(), quota: QuotaSnapshot::default() }
}
fn health(status: AvailabilityStatus) -> ModelHealth {
    ModelHealth { status, last_checked: Utc::now(), latest: None }
}

#[test]
fn catalog_is_not_filtered_by_availability() {
    let mut registry = ModelRegistry::default();
    registry.upsert(model());
    let availability = AvailabilityIndex::default();
    assert_eq!(registry.len(), 1);
    assert_eq!(availability.available_keys().count(), 0);
}

#[test]
fn unknown_free_tier_eligibility_fails_closed() {
    assert!(!CostPolicy::default().permits(Eligibility::Unknown));
    assert!(!CostPolicy::default().permits(Eligibility::Promotional));
}

#[test]
fn router_requires_verified_capability_and_available_health() {
    let mut registry = ModelRegistry::default();
    registry.upsert(model());
    let mut availability = AvailabilityIndex::default();
    availability.record("nvidia", "coding-model", health(AvailabilityStatus::Available));
    let requirements = RouteRequirements { capabilities: vec![Capability::CodeGeneration],
        minimum_context: Some(8_000), require_available: true };
    let result = select_model(&registry, &availability, &[eligibility(Eligibility::VerifiedFree)],
        CostPolicy::default(), &requirements);
    assert!(result.is_ok());
    let denied = select_model(&registry, &availability, &[eligibility(Eligibility::Unknown)],
        CostPolicy::default(), &requirements);
    assert_eq!(denied, Err(RoutingError::NoEligibleModel));
}
