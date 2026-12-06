"""Write a synthetic large model for the e29 engine benchmark (stdout, YAML).

`python3 oracles/gen_large_model.py [FORMULAS] > /tmp/large.8ball.yaml`, then
`8ball run /tmp/large.8ball.yaml --trials 10000 --seed 7 --json`.

FORMULAS formula nodes (default 100,000) in 100 chains over 10 uncertain assumptions: each node
reads the previous node of its chain, one assumption and every 50th node one node of the previous
chain (fan-in), so the graph is deep (1,000 levels) and wide (100 chains). Five outputs aggregate
the chain ends.
"""

import sys

n = int(sys.argv[1]) if len(sys.argv) > 1 else 100_000
chains = 100
per_chain = n // chains
print("schema: 8ball/v0")
print(f"name: Large model ({chains * per_chain} formulas)")
print("settings:\n  trials: 10000\n  seed: 7")
print("inputs:\n  growth: 1.0001\n  offset: 0.5")
print("assumptions:")
for a in range(10):
    print(f"  shock_{a}: {{ dist: {{ type: normal, mean: {a + 1}, sd: 0.1 }} }}")
print("formulas:")
for c in range(chains):
    for i in range(per_chain):
        a = f"shock_{(c + i) % 10}"
        if i == 0:
            expr = f"{a} * growth"
        elif i % 50 == 0 and c > 0:
            expr = f"c{c}_{i - 1} * 0.5 + c{c - 1}_{i} * 0.5 + {a} * 0.001"
        elif i % 3 == 0:
            expr = f"MAX(c{c}_{i - 1}, {a}) - offset * 0.001"
        else:
            expr = f"c{c}_{i - 1} * growth + {a} * 0.0001"
        print(f"  c{c}_{i}: {expr}")
for o in range(5):
    ends = " + ".join(f"c{c}_{per_chain - 1}" for c in range(o, chains, 5))
    print(f"  total{o}: {ends}")
print("outputs:")
for o in range(5):
    print(f"  total{o}: {{}}")
