//! Async SQLite history store with embedded, versioned migrations.
use crate::{availability::{ModelHealth, PerformanceMeasurement}, cost::ModelEligibility, model::ModelRecord};
use chrono::Utc;
use sqlx::{sqlite::{SqliteConnectOptions, SqlitePoolOptions}, SqlitePool};
use std::{path::Path, str::FromStr};

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("SQLite operation failed: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("database migration failed: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

#[derive(Clone)]
pub struct HistoryDatabase { pool: SqlitePool }

impl HistoryDatabase {
    pub async fn connect(path: impl AsRef<Path>) -> Result<Self, DatabaseError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent).await.map_err(|e| sqlx::Error::Io(e))?;
        }
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new().max_connections(5).connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn connect_url(url: &str) -> Result<Self, DatabaseError> {
        let options = SqliteConnectOptions::from_str(url)?.create_if_missing(true).foreign_keys(true);
        let pool = SqlitePoolOptions::new().max_connections(5).connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn record_model(&self, model: &ModelRecord) -> Result<(), DatabaseError> {
        sqlx::query("INSERT INTO model_snapshots(provider, model_id, discovered_at, record_json) VALUES (?, ?, ?, ?)")
            .bind(&model.provider).bind(&model.model_id).bind(model.discovered_at.to_rfc3339())
            .bind(serde_json::to_string(model)?).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn record_measurement(&self, provider: &str, model_id: &str, status: &str, measurement: &PerformanceMeasurement) -> Result<(), DatabaseError> {
        sqlx::query("INSERT INTO performance_measurements(provider, model_id, measured_at, status, measurement_json) VALUES (?, ?, ?, ?, ?)")
            .bind(provider).bind(model_id).bind(measurement.measured_at.to_rfc3339()).bind(status)
            .bind(serde_json::to_string(measurement)?).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn record_eligibility(&self, eligibility: &ModelEligibility) -> Result<(), DatabaseError> {
        let verified_at = eligibility.verified_at.map(|t| t.to_rfc3339());
        sqlx::query("INSERT INTO eligibility_snapshots(provider, model_id, account_scope, verified_at, status, eligibility_json) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(&eligibility.provider).bind(&eligibility.model_id).bind(&eligibility.account_scope)
            .bind(verified_at).bind(format!("{:?}", eligibility.status))
            .bind(serde_json::to_string(eligibility)?).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn record_routing_decision(&self, account_scope: &str, provider: &str, model_id: &str, outcome: &str, decision: &serde_json::Value) -> Result<(), DatabaseError> {
        sqlx::query("INSERT INTO routing_decisions(account_scope, provider, model_id, decided_at, outcome, decision_json) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(account_scope).bind(provider).bind(model_id).bind(Utc::now().to_rfc3339())
            .bind(outcome).bind(serde_json::to_string(decision)?).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn count_rows(&self, table: &str) -> Result<i64, DatabaseError> {
        let allowed = ["model_snapshots", "performance_measurements", "eligibility_snapshots", "routing_decisions"];
        if !allowed.contains(&table) { return Ok(0); }
        let query = format!("SELECT COUNT(*) AS count FROM {table}");
        let row = sqlx::query_as::<_, (i64,)>(&query).fetch_one(&self.pool).await?;
        Ok(row.0)
    }

    pub fn pool(&self) -> &SqlitePool { &self.pool }
}
