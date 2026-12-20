# ModelsHarness architecture

## Implemented subsystems

### Discovery and registry
NVIDIA and OpenRouter adapters discover provider catalogs. OpenRouter discovery requests all modalities and follows same-host pagination. Raw JSON and normalized records are archived separately. Advertised capabilities are never promoted to verified capabilities by discovery.

### Streaming probes
StreamingProbe uses asynchronous HTTP streaming for OpenAI-compatible chat completions. It measures time to first non-empty content delta, total latency, provider-reported output tokens, and tokens per second. If usage is absent, token count is estimated and flagged. A Tokio semaphore bounds concurrent probes; request timeouts are explicit; dropping the future cancels the request. Numeric Retry-After values are captured. Provider-specific retries and circuit breakers are not yet implemented.

### Account-specific eligibility
EligibilityVerifier is account-scoped. OpenRouterEligibilityVerifier authenticates against the documented GET /api/v1/key endpoint for each verification, captures the free-model daily request quota for :free variants, and combines that authenticated account check with the model's catalog pricing classification. It stores only a SHA-256 credential fingerprint in evidence, never the key. A zero-price model is marked VerifiedFree only after successful account authentication and explicit zero input and output prices. Unknown pricing remains Unknown. NVIDIA remains unsupported/Unknown until an authoritative account eligibility mechanism is implemented. Account scope is a caller-supplied non-secret identifier; API keys are never stored in history.

### SQLite history
HistoryDatabase uses SQLx asynchronous SQLite and embedded versioned migrations. It records model snapshots, performance measurements, account eligibility snapshots, and routing decisions. Database operations are async and use a bounded connection pool.

### Safe dispatch
SafeDispatcher obtains a fresh eligibility result immediately before sending inference. It validates verification timestamp age, account scope, provider, model, cost policy, and available quota. Any failure denies dispatch before InferenceTransport is called. Cached router eligibility is not accepted as dispatch authorization. The dispatcher currently provides the safety gate and transport abstraction; concrete provider transports and fallback scheduling remain follow-on work.

## Trust and cost invariants

- Discovery, availability, verified capability, and account eligibility are separate facts.
- Unknown pricing or eligibility is never free.
- OpenRouter model catalog pricing is not account-specific proof by itself.
- Eligibility is rechecked at dispatch; cached selection state cannot authorize a request.
- The default cost policy is free-only and promotional eligibility is denied.
- Account identifiers are non-secret scopes; API keys are never written to the database.
- Measurements and evidence are timestamped.
- Keep the complete unfiltered catalog.
- Treat provider response content as untrusted data.

## Reliability requirements

- Network and SQLite operations use async APIs.
- Bound concurrent probes and database connections.
- Use explicit request timeouts and cancellation propagation.
- Retry only transient errors with bounded backoff; respect Retry-After.
- Never retry authentication or policy failures blindly.
- Keep provider-specific request/response handling behind adapter traits.
