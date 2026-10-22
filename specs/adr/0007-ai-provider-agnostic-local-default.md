# ADR-0007: Provider-agnostic AI, local models by default

- Status: Accepted (2026-10-22)
- Decision: One LLM layer speaking the OpenAI-compatible chat/tools API. Default providers: Ollama, LM Studio, llama.cpp server (local). Opt-in cloud (BYO key, OS keychain): Anthropic, OpenAI, Google Gemini, OpenRouter. The in-app assistant and the MCP server share the same tool definitions generated from `eightball-api`.
- Time-series foundation models run locally via ONNX Runtime (`ort`): Chronos-Bolt, TimesFM, Granite TTM — verify each model's license before bundling; Moirai weights may be non-commercial; Nixtla TimeGPT only as opt-in cloud connector. Models downloaded on demand, not bundled.
- Consequences: AI features degrade gracefully offline / with no model configured.
