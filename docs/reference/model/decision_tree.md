# `decision_tree`

Staged choices rolled back by `8ball tree`: decision nodes choose an option, chance nodes branch with probabilities, end nodes pay off.

## Fields

One block of the form below.

| Field | Type | Required / default | Meaning |
|---|---|---|---|
| `root` | string | required | Name of the first node. |
| `criterion` | `TreeCriterion` | optional | How a decision node compares its options (default `expected_value`). |
| `nodes` | map of name → `TreeNode` | required |  |

### `TreeCriterion`

Rollback criterion. Payoffs are maximized.

- : 
- `certainty_equivalent`: `certainty_equivalent` — Exponential utility u(x) = -exp(-x / risk_tolerance); the value is the certainty equivalent -risk_tolerance * ln E[exp(-x / risk_tolerance)].
- `cvar`: `cvar` — Conditional value at risk: the mean of the worst `alpha` share of outcomes (0 < alpha <= 1).

### `TreeNode`

- `decision`: `decision` — Option label → child node.
- `chance`: `chance`
- `end`: `end`

## Validation codes

| Code | Meaning |
|---|---|
| `E017` | Unknown root or child, an empty decision or chance node, a cycle, an unreachable node, a non-finite payoff, `risk_tolerance` ≤ 0, `alpha` outside (0, 1]. |
| `E018` | A probability outside [0, 1], or branches that do not sum to 1 within 1e-9. |
| `E020–E025` | Errors in a probability or payoff expression, as for formulas. |

## Example

```yaml
schema: 8ball/v0
name: Decision tree example
inputs: { p_high: 0.4 }
decision_tree:
  root: choose
  nodes:
    choose:
      decision:
        options: { launch: market, skip: nothing }
    market:
      chance:
        branches:
          - { p: p_high, child: high }
          - { p: 1 - p_high, child: low }
    high: { end: { payoff: 500 } }
    low: { end: { payoff: -200 } }
    nothing: { end: { payoff: 0 } }
```

See also: [decision trees](../../guide/decide.md#decision-trees), [model format](../../../specs/tech-architecture/model-format.md#decision-tree-decision_tree).
