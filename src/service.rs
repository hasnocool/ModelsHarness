//! Coordinates discovery, raw archival, and canonical registry updates.
use crate::{discovery::{DiscoveryError, DiscoverySnapshot, ModelProvider}, persistence::{PersistenceError, SnapshotStore}, registry::ModelRegistry};

#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
    #[error(transparent)]
    Discovery(#[from] DiscoveryError),
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
}

#[derive(Debug, Clone)]
pub struct RefreshSummary {
    pub provider: String,
    pub discovered: usize,
    pub raw_archive: std::path::PathBuf,
    pub normalized_archive: std::path::PathBuf,
}

pub struct ModelIntelligence {
    pub registry: ModelRegistry,
    snapshots: SnapshotStore,
}

impl ModelIntelligence {
    pub fn new(snapshots: SnapshotStore) -> Self {
        Self { registry: ModelRegistry::default(), snapshots }
    }

    /// Archives the complete provider response before updating the in-memory index.
    /// If archival fails, the registry is left unchanged.
    pub async fn refresh_provider(
        &mut self,
        provider: &dyn ModelProvider,
    ) -> Result<RefreshSummary, RefreshError> {
        let snapshot: DiscoverySnapshot = provider.discover_models().await?;
        let (raw_archive, normalized_archive) = self.snapshots.save_discovery(&snapshot).await?;
        let count = snapshot.models.len();
        for model in snapshot.models { self.registry.upsert(model); }
        Ok(RefreshSummary {
            provider: provider.provider_id().to_owned(),
            discovered: count,
            raw_archive,
            normalized_archive,
        })
    }
}
