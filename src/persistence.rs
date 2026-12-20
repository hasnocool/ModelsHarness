//! Subsystem 6: durable raw snapshots and machine-readable audit artifacts.
use crate::discovery::DiscoverySnapshot;
use std::{path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};
use tokio::{fs, io::AsyncWriteExt};

static SNAPSHOT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, thiserror::Error)]
pub enum PersistenceError {
    #[error("filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct SnapshotStore { root: PathBuf }

impl SnapshotStore {
    pub fn new(root: impl Into<PathBuf>) -> Self { Self { root: root.into() } }

    /// Writes raw and normalized payloads separately using unique names and atomic rename.
    pub async fn save_discovery(&self, snapshot: &DiscoverySnapshot) -> Result<(PathBuf, PathBuf), PersistenceError> {
        let provider = safe_component(&snapshot.provider);
        let dir = self.root.join("discovery").join(provider);
        fs::create_dir_all(&dir).await?;
        let seq = SNAPSHOT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let stamp = snapshot.fetched_at.format("%Y%m%dT%H%M%S%.3fZ");
        let stem = format!("{stamp}-{seq}");
        let raw = dir.join(format!("{stem}.raw.json"));
        let normalized = dir.join(format!("{stem}.normalized.json"));
        let raw_bytes = serde_json::to_vec_pretty(&snapshot.raw_payload)?;
        let normalized_bytes = serde_json::to_vec_pretty(&snapshot.models)?;
        atomic_write(&raw, &raw_bytes).await?;
        atomic_write(&normalized, &normalized_bytes).await?;
        Ok((raw, normalized))
    }

    pub fn root(&self) -> &Path { &self.root }
}

fn safe_component(value: &str) -> String {
    value.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

async fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let temp = path.with_extension(format!("tmp-{}", SNAPSHOT_SEQUENCE.fetch_add(1, Ordering::Relaxed)));
    let mut file = fs::File::create(&temp).await?;
    file.write_all(bytes).await?;
    file.sync_all().await?;
    drop(file);
    fs::rename(temp, path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    #[tokio::test]
    async fn stores_raw_and_normalized_payloads_separately() {
        let dir = tempfile::tempdir().unwrap();
        let store = SnapshotStore::new(dir.path());
        let snapshot = DiscoverySnapshot {
            provider: "test/provider".into(), fetched_at: Utc::now(), api_version: None,
            raw_payload: json!({"models":[{"id":"x","provider_field":"preserved"}]}),
            models: vec![],
        };
        let (raw, normalized) = store.save_discovery(&snapshot).await.unwrap();
        let raw_json: serde_json::Value = serde_json::from_slice(&fs::read(raw).await.unwrap()).unwrap();
        assert_eq!(raw_json["models"][0]["provider_field"], "preserved");
        assert!(fs::metadata(normalized).await.is_ok());
    }
}
