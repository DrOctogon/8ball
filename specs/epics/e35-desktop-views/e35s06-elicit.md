# Story e35s06: Assistant → Expert judgement to a distribution

**type:** feat · **risk:** P3 (2 BCP, desktop) · **context:** desktop

**Context:** specs/parity.yaml listed the desktop as a gap for this capability (follow-up after e31).

## Requirements

#### ADDED: Desktop

**Assistant → Expert judgement to a distribution** (in the assistant drawer): low / most likely / high (10th, 50th, 90th percentiles) with optional hard bounds, which needs no LLM, or the judgement in words, which uses the assistant's local or user-configured LLM as `8ball elicit` does; when no LLM is configured the section says how to configure one. The resulting metalog distribution is shown and **Use for assumption** puts it into a chosen assumption.

- Same engine code as the CLI and MCP: the app's existing `ai_elicit` command (`eightball_ai::elicit` / `elicit_text`, as `8ball elicit`); the Playwright test scripts a local OpenAI-compatible server like the assistant test.
- Plain-language labels, an empty state that says what to do, a `?` help that names the guide page,
  every control reachable by keyboard, errors shown in a `role="alert"` banner.

## Steps

See `e35s06-tasks.yaml`.

## Acceptance

- Playwright drives the view through the dev bridge and checks its result; no serious axe findings in the
  light theme, and the dark-theme sweep covers the view.
- specs/parity.yaml lists the desktop entry instead of the gap; docs/parity.md regenerated.
