# Engineering TODO

## Completed foundation

- [x] Define provider-independent model and capability records.
- [x] Separate advertised and verified capabilities.
- [x] Define asynchronous provider discovery contract with raw payload preservation.
- [x] Implement unfiltered in-memory model registry.
- [x] Define availability and performance measurement records.
- [x] Implement fail-closed free-tier eligibility policy.
- [x] Implement availability-, capability-, context-, and cost-aware candidate selection.
- [x] Implement asynchronous raw/normalized snapshot persistence.
- [x] Add initial invariant and persistence tests.
- [x] Connect provider discovery, archival, and registry updates through ModelIntelligence.
- [x] Implement NVIDIA /v1/models catalog adapter with Bearer auth and conservative normalization.
- [x] Implement OpenRouter all-modalities catalog adapter with pagination and conservative normalization.
- [x] Add provider fixture-normalization tests; live credentials are not required by unit tests.

## Next implementation waves

### Wave 1 — Provider adapters (initial implementation complete; hardening remains)
- [ ] Add sanitized captured-response fixtures and live opt-in catalog smoke tests.
- [x] Add mocked HTTP tests for NVIDIA Bearer authentication and OpenRouter multi-page traversal.
- [x] Add a mocked SSE probe test for TTFT and provider-reported output-token metrics.
- [ ] Add byte-exact raw HTTP body archival alongside parsed JSON.
- [ ] Validate provider response identity and pagination totals.

### Wave 2 — Verification and availability
- [x] Add provider-neutral OpenAI-compatible streaming inference probe.
- [x] Measure TTFT, total latency, output tokens, and tokens/second (provider-reported or explicitly estimated).
- [x] Add bounded concurrency, request timeouts, cancellation by future drop, and Retry-After capture.
- [ ] Add provider-specific payload differences and retry/cooldown scheduling.
- [ ] Add stale-measurement policy and health history.
- [ ] Verify tool calling, structured output, streaming, context, and modality claims with probes where possible.

### Wave 3 — Free-tier intelligence
- [ ] Implement provider/account-specific eligibility adapters.
- [ ] Capture quota headers and reset windows where exposed.
- [ ] Distinguish verified free, promotional, paid, and unknown access.
- [ ] Enforce zero-cost policy at final dispatch, not only candidate selection.
- [ ] Add budget ledger and explicit paid-inference kill switch.

### Wave 4 — Persistence and reporting
- [ ] Add a versioned database backend and migrations.
- [ ] Persist model history, health measurements, quota snapshots, and routing decisions.
- [ ] Add raw dump retention and redaction rules.
- [ ] Add JSON/Markdown reports and reproducible benchmark exports.

### Wave 5 — Router and integration
- [ ] Add task profiles for coding, debugging, planning, review, and tool use.
- [ ] Add fallback chains, circuit breakers, and provider-aware rate-limit scheduling.
- [ ] Add fair concurrency limits and cancellation propagation.
- [ ] Add provider request translation and actual inference dispatch.
- [ ] Add end-to-end tests with mocked providers and opt-in live smoke tests.

## Acceptance gates

- cargo fmt --check
- cargo clippy --all-targets --all-features -- -D warnings
- cargo test --all-targets
- Raw provider payload survives round-trip archival unchanged at the JSON-value level.
- Unavailable models remain in the canonical catalog.
- Unknown capability and unknown pricing never satisfy verified/free-only routing.
- No paid request is dispatched when free-only mode is enabled.
- Every measurement and eligibility record includes provenance and time.
