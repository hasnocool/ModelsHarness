# ModelsHarness

Provider-independent model discovery, cataloguing, verification, availability monitoring, cost eligibility, and routing infrastructure.

> Status: architecture scaffold. Provider adapters and live measurements are implemented incrementally; unknown facts are never treated as verified.

## Six subsystems

1. **Discovery & metadata** — enumerate provider catalogs, retain raw responses, normalize metadata, and track provenance.
2. **Index & registry** — maintain the complete unfiltered catalog and evidence-backed capability records.
3. **Availability & performance** — probe connectivity/inference and record TTFT, latency, throughput, health, and failure state.
4. **Free-tier & cost control** — model account-specific eligibility, quotas, pricing confidence, and hard spending policies.
5. **Provider-independent router** — select eligible models by task requirements, capability evidence, health, performance, and policy.
6. **Persistence, audit & reporting** — retain raw snapshots, normalized state, measurements, decisions, and reproducible reports.

## Architectural invariants

- Discovery does not imply availability.
- Advertised capabilities do not imply verified capabilities.
- Unknown pricing or eligibility is never considered free.
- The canonical catalog is never destructively filtered by availability.
- Raw provider payloads are retained independently of normalized records.
- Cost policies are enforced at dispatch time, not merely during model ranking.
- Network I/O is asynchronous; blocking work must not run on async executor threads.
- Measurements and claims carry timestamps, provenance, and evidence.

## Development

Requires Rust stable (edition 2024). Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test --all-targets`.
