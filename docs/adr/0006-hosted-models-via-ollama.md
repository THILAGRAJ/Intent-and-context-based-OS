# ADR 0006: AI models are hosted on Ollama, never run on Fabric devices

- Status: Accepted
- Date: 2026-11-17
- Decided by: Thilagraj Rajakrishan

## Context

Earlier drafts planned our own small-model runtime on hubs and phones, with optional GPUs. The person decided that no model runs locally on any Fabric hub or device. Models are hosted with Ollama, either Ollama's hosted service or an Ollama server the person runs, and Fabric reaches them over the network.

## Decision

1. **No local inference in the preview.** Hubs and devices run no models. Hubs are CPU-only, and a GPU is neither required nor used.
2. **The Fabric Model Interface (FMI) stays our own spec.** The Companion, the AI screen composer, the app-description generator, the screen-wording step and the anticipator only ever talk FMI: structured inputs and outputs, streaming, privacy class and cost.
3. **The first FMI backend is an Ollama adapter at the edge** (`adapters/ollama`). It is configured per hub with an endpoint URL, an API key and model names per job type (planning, wording, summarising). The key is held in the platform keystore, never in plain files or logs. Other backends can be added behind FMI later without changing callers.
4. **Model calls leave the device, so the Check engine decides what may be sent.** Before any FMI call, the deterministic Check policy engine (not the model) filters the prompt by data class:
   - **Health:** never sent to any model in the preview. An Ask that needs Health data is handled without a model (deterministic flows only) or declined with an explanation.
   - **Finance:** not sent by default. When a task needs it, only the minimum fields are sent, with identifiers redacted or replaced by placeholders, and only if the person's rules allow it for that endpoint.
   - **Work:** sent only to endpoints the work identity allows.
   - **Personal:** sent minimised (only what the job needs).
   - Every call is recorded in the Timeline with the endpoint, model, data classes sent and why, so the person can see and revoke it.
5. **Model traffic is always encrypted.** Any endpoint not on the same machine must use HTTPS with certificate verification; a self-run Ollama server on the local network uses HTTPS with a pinned certificate. Fabric refuses to send the API key, or any data in the Health, Finance, Personal or Work classes, over plain HTTP. Policy tests cover this.
6. **Endpoints carry a trust level.** A self-run Ollama server on the person's own network can be marked more trusted than a hosted service, and the data-class rules can differ per endpoint.
7. **Without a reachable endpoint, Fabric degrades gracefully.** The composer and Check engine are deterministic and keep working; screen wording falls back to its plain templates; the Companion says it cannot plan right now rather than guessing.

## Consequences

- Hub hardware gets simpler and cheaper: CPU-only mini PCs are enough.
- Privacy now depends on the Check engine's data-class filtering and on the endpoint's trust, so policy tests must cover every FMI call path.
- Latency for Asks includes a network round trip to the model host; the design target of a first response in under 1 second at home becomes a goal to measure, not a guarantee.
- The design doc's "data stays on the hub" promise holds for stored data, but not for content sent to a model; this is shown to the person when they set up an endpoint.
