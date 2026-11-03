# ADR-0007: Provider-agnostic AI, local models by default

- Status: Accepted (2026-10-22), with implementation clarification below

**Implementation clarification (2026-10-29):** local-first providers, explicit OpenAI/Anthropic, configured OpenAI-compatible endpoints and the shared OS-secrets boundary are implemented. The assistant validates prompt responses; it does not consume tool definitions generated from a facade crate. MCP owns its tool registry and Python reuses its dispatch. Gemini/OpenRouter in the original proposal are not claims of tested dedicated adapters.

## Original decision

- Decision: One LLM layer speaking the OpenAI-compatible chat/tools API. Default providers: Ollama, LM Studio, llama.cpp server (local). Opt-in cloud (BYO key, OS keychain): Anthropic, OpenAI, Google Gemini, OpenRouter. The in-app assistant and the MCP server share the same tool definitions generated from `eightball-api`.
- Time-series foundation models run locally via ONNX Runtime (`ort`) and are downloaded on demand, not bundled. ADR-0010 narrows v1 to a verified Chronos-Bolt Tiny export; TimesFM and Granite TTM move to v1.1 pending compact, permissively licensed artifacts.
- Consequences: AI features degrade gracefully offline / with no model configured.
