//! ModelsHarness: provider-independent model intelligence and routing.
pub mod availability;
pub mod cost;
pub mod database;
pub mod discovery;
pub mod dispatch;
pub mod eligibility;
pub mod model;
pub mod persistence;
pub mod probe;
pub mod providers;
pub mod registry;
pub mod router;
pub mod service;

pub use model::{Capability, ModelId, ModelRecord, ProviderId};
