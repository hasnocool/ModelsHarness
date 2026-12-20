# Engineering TODO

## Current implementation

- [x] Provider-neutral catalog discovery for NVIDIA and OpenRouter.
- [x] OpenRouter all-modality catalog pagination and metadata normalization.
- [x] Bounded OpenAI-compatible streaming inference probe with TTFT, total latency, throughput, timeouts, cancellation, and Retry-After capture.
- [x] Mocked provider and SSE tests added (CI execution still required).
- [x] Account-scoped OpenRouter eligibility verification through authenticated /api/v1/key, including free-model daily quota capture.
- [x] Fail-closed handling for unknown pricing and unsupported account-verification providers.
- [x] Async SQLite history schema and embedded migrations for model snapshots, measurements, eligibility, and routing decisions.
- [x] Safe dispatcher revalidates account eligibility immediately before transport dispatch and enforces free-only policy.
- [ ] Establish green CI; inspect and fix all formatting, lint, and test failures.
- [ ] Add tests proving stale eligibility, account mismatch, paid, unknown, and exhausted quota never dispatch.
- [ ] Add provider-specific inference request/response translation and live opt-in tests.
- [ ] Add NVIDIA account eligibility only when a documented authoritative endpoint exists; otherwise retain Unknown.
- [ ] Add persistent quota reset metadata and richer provider-specific quota parsing.
- [ ] Add provider-aware retries, Retry-After scheduling, circuit breakers, and fallback chains.
- [ ] Add byte-exact raw HTTP body archival, retention, and redaction.
- [ ] Add stale availability policy and durable performance query/report APIs.

## Acceptance gates

- cargo fmt --all -- --check
- cargo clippy --all-targets --all-features
- cargo test --all-targets
- Unknown, paid, stale, mismatched, and quota-exhausted eligibility never reaches InferenceTransport.
- Every dispatch performs fresh account-scoped eligibility verification immediately before sending.
- No API key or authorization header is persisted or logged.
- Catalog membership never implies availability or free access.
