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

## Next implementation waves

### Wave 1 — Provider adapters
- [ ] Implement NVIDIA API discovery adapter.
- [ ] Implement OpenRouter discovery adapter.
- [ ] Preserve provider-native metadata and pagination.
- [ ] Add fixture-based tests from sanitized API responses.
- [ ] Add credential loading from environment/secret store; never persist secrets.

### Wave 2 — Verification and availability
- [ ] Add provider-neutral inference probe contract.
- [ ] Measure TTFT, total latency, tokens/second, and request outcome.
- [ ] Add bounded concurrency, timeouts, cooldowns, and Retry-After handling.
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
