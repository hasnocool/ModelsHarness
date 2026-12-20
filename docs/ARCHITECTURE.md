# ModelsHarness architecture

## Scope and status

The repository contains the provider-independent domain model, registry, fail-closed cost policy, candidate router, asynchronous snapshot persistence, and invariant tests. Concrete NVIDIA and OpenRouter catalog adapters are now implemented. Real inference probes, provider/account quota integrations, production database backends, and actual dispatch remain follow-on work. No live availability or account-specific free-tier claim is made by catalog discovery.

## Subsystem contracts

### 1. Discovery and metadata collection

Concrete adapters implement ModelProvider:
- NVIDIA: GET https://integrate.api.nvidia.com/v1/models with Bearer authentication.
- OpenRouter: GET https://openrouter.ai/api/v1/models?output_modalities=all, following the provider's links.next pagination field.

Both adapters preserve provider response JSON in DiscoverySnapshot.raw_payload and retain each provider-native model object in ModelRecord.metadata. The adapters use bounded HTTP timeouts, reject non-HTTPS remote endpoints, and do not log credentials. OpenRouter pagination is constrained to the original host and capped at 100 pages.

Normalization is deliberately conservative. NVIDIA's catalog does not establish pricing or verified capabilities. OpenRouter's catalog pricing is converted from per-token USD to per-million USD; a zero prompt and completion price is a catalog pricing observation, not proof of account-specific free access. Catalog-advertised capabilities remain separate from verified capabilities.

### 2. Model index and capability registry

ModelRegistry is the canonical unfiltered in-memory catalog. Records are keyed by provider/model_id. Advertised and verified capabilities are separate sets. Only verified capabilities satisfy strict routing requirements.

### 3. Availability and performance

AvailabilityIndex is separate from the catalog. Each health record includes status, measurement time, TTFT in milliseconds, total latency, tokens per second, HTTP status, and error evidence. Unknown and stale measurements must not be silently promoted to available. `StreamingProbe` sends an OpenAI-compatible streaming chat completion request, records TTFT from the first non-empty content delta, total latency, and throughput. It uses a shared semaphore, a request timeout, and cancellation-safe future ownership. Provider-reported completion-token usage is preferred; a character-based estimate is explicitly flagged when usage is absent. Retry-After is captured as a duration, but retry scheduling/cooldowns remain future work.

### 4. Free-tier eligibility and cost control

Eligibility is account-scoped. Unknown, Paid, Ineligible, and promotional access are distinct states. The default policy admits only VerifiedFree; promotional access requires explicit opt-in. A zero catalog price does not establish that a particular account can use a model for free. Enforce policy again immediately before dispatch.

### 5. Provider-independent router

The router accepts task requirements rather than provider-specific request formats. It requires verified capabilities, optional minimum context, availability, and a matching account eligibility record. Current ranking is lowest measured TTFT with unknown TTFT last. The router currently selects a candidate; request translation and dispatch are not implemented.

### 6. Persistence, audit, and reporting

SnapshotStore asynchronously writes raw and normalized discovery artifacts separately using temporary files and atomic rename. The raw payload is parsed JSON, not byte-exact HTTP response storage. Extend persistence with versioned schemas, retention policy, availability history, eligibility history, routing decisions, and exportable reports.

## Data and trust rules

- Missing metadata remains unknown; do not infer values from model names.
- Provider claims are marked advertised until a repeatable probe verifies them.
- A catalog price of zero is not account-specific eligibility evidence.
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
