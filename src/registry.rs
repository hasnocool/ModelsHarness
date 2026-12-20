//! Subsystem 2: canonical, unfiltered model index and capability registry.
use crate::model::{ModelRecord, Capability};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct ModelRegistry {
    models: BTreeMap<String, ModelRecord>,
}

impl ModelRegistry {
    pub fn upsert(&mut self, model: ModelRecord) { self.models.insert(model.key(), model); }
    pub fn get(&self, provider: &str, model_id: &str) -> Option<&ModelRecord> {
        self.models.get(&format!("{provider}/{model_id}"))
    }
    pub fn all(&self) -> impl Iterator<Item = &ModelRecord> { self.models.values() }
    pub fn len(&self) -> usize { self.models.len() }
    pub fn is_empty(&self) -> bool { self.models.is_empty() }
    pub fn with_verified_capability(&self, capability: &Capability) -> Vec<&ModelRecord> {
        self.models.values().filter(|m| m.verified_capabilities.contains(capability)).collect()
    }
}
