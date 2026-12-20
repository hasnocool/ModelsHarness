//! Subsystem 5: provider-independent, policy-enforcing model selection.
use crate::{availability::{AvailabilityIndex, AvailabilityStatus}, cost::{CostPolicy, ModelEligibility}, model::{Capability, ModelRecord}, registry::ModelRegistry};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct RouteRequirements {
    pub capabilities: Vec<Capability>,
    pub minimum_context: Option<u64>,
    pub require_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteCandidate {
    pub provider: String,
    pub model_id: String,
    pub ttft_ms: Option<u64>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RoutingError {
    #[error("no model satisfies the requested capabilities, availability, and cost policy")]
    NoEligibleModel,
}

pub fn select_model(
    registry: &ModelRegistry,
    availability: &AvailabilityIndex,
    eligibility: &[ModelEligibility],
    policy: CostPolicy,
    requirements: &RouteRequirements,
) -> Result<RouteCandidate, RoutingError> {
    let eligibility_by_key: BTreeMap<String, &ModelEligibility> = eligibility.iter()
        .map(|e| (format!("{}/{}", e.provider, e.model_id), e)).collect();

    let mut candidates: Vec<(&ModelRecord, Option<u64>)> = registry.all().filter_map(|model| {
        if requirements.capabilities.iter().any(|c| !model.verified_capabilities.contains(c)) { return None; }
        if requirements.minimum_context.is_some_and(|n| model.context_window.unwrap_or(0) < n) { return None; }
        let key = model.key();
        let eligible = eligibility_by_key.get(&key)?;
        if !policy.permits(eligible.status) { return None; }
        let health = availability.get(&model.provider, &model.model_id)?;
        if requirements.require_available && health.status != AvailabilityStatus::Available { return None; }
        let ttft = health.latest.as_ref().and_then(|m| m.ttft_ms);
        Some((model, ttft))
    }).collect();

    candidates.sort_by_key(|(_, ttft)| ttft.unwrap_or(u64::MAX));
    let (model, ttft_ms) = candidates.first().ok_or(RoutingError::NoEligibleModel)?;
    Ok(RouteCandidate { provider: model.provider.clone(), model_id: model.model_id.clone(), ttft_ms: *ttft_ms })
}
