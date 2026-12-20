-- Versioned historical model intelligence store.
CREATE TABLE IF NOT EXISTS model_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    model_id TEXT NOT NULL,
    discovered_at TEXT NOT NULL,
    record_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_model_snapshots_lookup
    ON model_snapshots(provider, model_id, discovered_at);

CREATE TABLE IF NOT EXISTS performance_measurements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    model_id TEXT NOT NULL,
    measured_at TEXT NOT NULL,
    status TEXT NOT NULL,
    measurement_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_performance_lookup
    ON performance_measurements(provider, model_id, measured_at);

CREATE TABLE IF NOT EXISTS eligibility_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    model_id TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    verified_at TEXT,
    status TEXT NOT NULL,
    eligibility_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eligibility_lookup
    ON eligibility_snapshots(account_scope, provider, model_id, verified_at);

CREATE TABLE IF NOT EXISTS routing_decisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_scope TEXT NOT NULL,
    provider TEXT NOT NULL,
    model_id TEXT NOT NULL,
    decided_at TEXT NOT NULL,
    outcome TEXT NOT NULL,
    decision_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_routing_decisions_time
    ON routing_decisions(account_scope, decided_at);
