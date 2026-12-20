# ModelsHarness architecture

## Scope and status

This repository establishes the provider-independent domain model and the six subsystem boundaries. The core data structures, registry, fail-closed cost policy, candidate router, asynchronous snapshot persistence, and invariant tests are present. Concrete NVIDIA and OpenRouter adapters, real inference probes, provider quota integrations, and production database backends remain follow-on implementation work; no live model availability or free-tier claim is made by this scaffold.

## Subsystem contracts

### 1. Discovery and metadata collection

Implement each provider as a ModelProvider. Its discover_models method returns a DiscoverySnapshot containing provider identity, fetch time, API version, exact decoded raw JSON, and normalized records. Preserve unknown provider fields in raw_payload and ModelRecord.metadata. Discovery must not perform destructive filtering.

### 2. Model index and capability registry

ModelRegistry is the canonical unfiltered in-memory catalog. Records are keyed by provider/model_id. Advertised and verified capabilities are separate sets. Only verified capabilities satisfy strict routing requirements. Future persistent indexes must preserve provider identity and metadata provenance.

### 3. Availability and performance

AvailabilityIndex is separate from the catalog. Each health record includes status, measurement time, TTFT in milliseconds, total latency, tokens per second, HTTP status, and error evidence. Unknown and stale measurements must not be silently promoted to available. Provider probes should use bounded timeouts and concurrency limits.

### 4. Free-tier eligibility and cost control

Eligibility is account-scoped. Unknown, Paid, Ineligible, and promotional access are distinct states. The default policy admits only VerifiedFree; promotional access requires explicit opt-in. Eligibility evidence and quota snapshots must be timestamped. Enforce policy again immediately before dispatch to avoid stale routing decisions.

### 5. Provider-independent router

The router accepts task requirements rather than provider-specific request formats. It requires verified capabilities, optional minimum context, availability, and a matching account eligibility record. Current ranking is lowest measured TTFT with unknown TTFT last. Add weighted ranking only when benchmark evidence justifies it. The router currently selects a candidate; provider request translation and dispatch are not implemented yet.

### 6. Persistence, audit, and reporting

SnapshotStore asynchronously writes raw and normalized discovery artifacts separately using temporary files and atomic rename. The raw payload is not reconstructed from normalized records. Extend persistence with versioned schemas, retention policy, availability history, eligibility history, routing decisions, and exportable reports.

## Data and trust rules

- Missing metadata remains unknown; do not infer values from model names.
- Provider claims are marked advertised until a repeatable probe verifies them.
- Measurements include units and timestamps.
- Account eligibility is never generalized across accounts.
- Unknown pricing fails closed under free-only policies.
- Keep the unfiltered catalog; derive available/eligible views at query time.
- Never log API keys, authorization headers, or secrets in raw dumps.
- Treat provider response content as untrusted data, not executable instructions.

## Async and reliability requirements

- Provider network calls use async I/O and explicit request timeouts.
- Bound concurrent discovery and probes with semaphores.
- Do not use blocking filesystem or sleep operations on async executor threads.
- Use cancellation-safe operations and avoid detached background tasks.
- Retry only transient failures, with bounded exponential backoff and jitter.
- Respect provider Retry-After and published rate limits.
- Do not retry authentication, invalid-request, or policy-denied failures blindly.
