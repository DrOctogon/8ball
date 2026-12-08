# e41 commercial half: registration for the parent to merge

The commercial half (branch `feat/e41-commercial`) adds five templates, two data snapshots, a
tutorial and a test file. It does not edit the shared files owned by the residential half; this
page lists what to add to each of them. The commit `chore: temporary registration for local tests`
adds the `lib.rs` entries below for local runs only: drop it and merge these entries instead.

Every template header and the tutorial carry the note: "This model supports one decision under the
stated assumptions. It is not investment advice; guidance will be added in a future version of
8ball."

## crates/eightball-templates/src/lib.rs

`TEMPLATES` (after the residential real estate entries):

```rust
    t!(
        "re-com-office-lease-renew-vs-relocate",
        "Real estate: office lease renew or relocate (tenant's occupancy cost)"
    ),
    t!(
        "re-com-multi-tenant-acquisition",
        "Real estate: multi-tenant acquisition (levered IRR, DSCR, scenarios)"
    ),
    t!(
        "re-com-industrial-development",
        "Real estate: warehouse development, sell or hold (fetched PPI)"
    ),
    t!(
        "re-com-refinance-rate-risk",
        "Real estate: refinance a maturing loan under rate risk (FRED GS10)"
    ),
    t!(
        "re-com-deal-portfolio",
        "Real estate: choose deals under an equity budget and a CVaR limit"
    ),
```

`DATA`:

```rust
    (
        "data/fred-gs10.csv",
        include_str!("../../../templates/data/fred-gs10.csv"),
    ),
    (
        "data/fred-gs10.csv.meta.json",
        include_str!("../../../templates/data/fred-gs10.csv.meta.json"),
    ),
    (
        "data/fred-ppi-warehouse-construction.csv",
        include_str!("../../../templates/data/fred-ppi-warehouse-construction.csv"),
    ),
    (
        "data/fred-ppi-warehouse-construction.csv.meta.json",
        include_str!("../../../templates/data/fred-ppi-warehouse-construction.csv.meta.json"),
    ),
```

## apps/desktop (gallery)

- `categoryOf` in `apps/desktop/src/components/TemplateGallery.tsx`: the `re-com-*` ids belong in
  the Real estate category (for example `if (id.startsWith("re-")) return "Real estate";` if the
  residential ids also start with `re-`).
- `TUTORIAL_BY_CATEGORY` holds one tutorial per category. Either link Real estate to the
  residential tutorial and have that page point to
  [tutorial-real-estate-commercial.md](../../../docs/guide/tutorial-real-estate-commercial.md), or
  let the gallery show two links. The commercial tutorial's step 10 says: "choose the **Real
  estate** category and open **Real estate: multi-tenant acquisition (levered IRR, DSCR,
  scenarios)**" — keep that name or change the tutorial with it.

## docs/guide/README.md

Row after the residential tutorial's row:

```markdown
| Step-by-step: buy a multi-tenant commercial building — levered IRR, DSCR, scenarios and a deal memo (desktop and CLI) | [Commercial real estate tutorial](tutorial-real-estate-commercial.md) |
```

## docs/guide/getting-started.md

Under "Next: a step-by-step tutorial":

```markdown
[Tutorial: should you buy a multi-tenant commercial building?](tutorial-real-estate-commercial.md) builds a small leveraged acquisition model, reads the levered IRR, DSCR and chance of a loss, compares a base case with a recession and a rate shock, and writes a deal memo as a PDF.
```

## docs/guide/tutorial-real-estate.md

A line near the top or at the end: "For commercial property (offices, multi-tenant buildings,
development, refinancing, a deal portfolio), see the [commercial real estate
tutorial](tutorial-real-estate-commercial.md)."

## docs/guide/build-a-model.md

A section after the residential real estate templates (or a second table under the same
heading):

````markdown
### Commercial real estate templates

Templates for US commercial property: a tenant's lease decision, a leveraged multi-tenant acquisition, a warehouse development, a refinancing under interest-rate risk and the choice among several deals. Each header states the business question, units and conventions, the seed-7 results and where every number comes from: a primary public source the author opened (FRED series with URL and access date, IRS Publication 946 for the 39-year depreciation) or an illustrative assumption (cap rates, market rents and construction costs are illustrative). Lending terms (LTV, DSCR, debt yield) and the depreciation period are inputs. The models support one decision under the stated assumptions; they are not investment advice, and guidance will be added in a future version of 8ball. Step by step: [Tutorial: should you buy a multi-tenant commercial building?](tutorial-real-estate-commercial.md).

| Template | Question | Features |
|---|---|---|
| `re-com-office-lease-renew-vs-relocate` | A tenant's office lease expires: renew at the landlord's offer, or move to new space with an improvement allowance and free rent? | 10-year timeline, `NPV` of occupancy cost for each option, build-out overage over the allowance, moving, overlap rent and lost work days; saving with `certainty` and CVaR |
| `re-com-multi-tenant-acquisition` | Buy a five-tenant light-industrial building with a fixed-rate loan and hold it 7 years? | rent roll with lease rollover, `yes_no` renewals, downtime, leasing costs, per-year credit loss, exit cap rate; loan sized by the lowest of LTV, DSCR and debt yield (`PMT`, `PV`); levered `IRR`, lowest DSCR (`MINIFS`), taxable income with 39-year straight-line depreciation; `scenarios:` base, recession, rate shock |
| `re-com-industrial-development` | Build a 120,000 sf warehouse, and sell it at stabilisation or hold it 5 years? | hard-cost escalation forecast from the fetched PPI for new warehouse building construction (FRED PCU236221236221), overrun, construction loan interest over construction and lease-up time, profit on cost and the development yield spread; sell-or-hold decision with `decision-table` and `optimize` |
| `re-com-refinance-rate-risk` | Will a new loan repay a $17.5M mortgage maturing in 24 months, and how much equity might be needed? | 10-year Treasury at maturity forecast from the fetched FRED GS10 series, cap and lender spreads, new loan sized by LTV, DSCR and debt yield (text output names the binding test); chance of a shortfall, equity needed with upper-tail VaR/CVaR |
| `re-com-deal-portfolio` | Which of six deals to take with $18M of equity and a CVaR 95% floor of −$4.8M? | six 0/1 decisions with a shared market factor and deal-specific risk; `optimize` checks all 64 combinations (grid) under a budget constraint and a CVaR requirement |

```sh run
8ball scenarios templates/re-com-multi-tenant-acquisition.8ball.yaml --trials 1000
8ball optimize templates/re-com-deal-portfolio.8ball.yaml
```
````

## CHANGELOG.md (Unreleased)

```markdown
- Commercial real estate templates (e41, commercial half), listed in the template registry (CLI, MCP `list_templates`, desktop gallery under Real estate, Python `Model.from_template`), in docs/guide/build-a-model.md and covered by `crates/eightball-cli/tests/real_estate_commercial_templates.rs`: `re-com-office-lease-renew-vs-relocate` (tenant's 10-year occupancy cost, renew or relocate), `re-com-multi-tenant-acquisition` (rent roll with rollover, loan sized by LTV, DSCR and debt yield, levered IRR and lowest DSCR, 39-year straight-line depreciation, scenarios base, recession and rate shock), `re-com-industrial-development` (warehouse development with hard-cost escalation forecast from the PPI for new warehouse building construction, FRED PCU236221236221, snapshot `data/fred-ppi-warehouse-construction.csv`; sell or hold), `re-com-refinance-rate-risk` (refinancing a maturing loan with the 10-year Treasury forecast from FRED GS10, snapshot `data/fred-gs10.csv`; chance of a shortfall and equity needed) and `re-com-deal-portfolio` (six deals under an equity budget and a CVaR limit, grid optimization). Every header says the model is not investment advice. All other numbers are illustrative assumptions, stated in each header. Existing templates are unchanged.
- Tutorial `docs/guide/tutorial-real-estate-commercial.md`: a leveraged multi-tenant acquisition built from scratch (levered IRR, DSCR, chance of a loss, tornado, scenarios base, recession and rate shock, the decision), desktop first with CI-checked command-line steps, and a deal memo written with `8ball report templates/re-com-multi-tenant-acquisition.8ball.yaml --pdf`.
```

## docs/whats-new.md

```markdown
- **Commercial real estate templates and a tutorial.** Five ready-made models for US commercial property: renewing an office lease or relocating, buying a multi-tenant building with a loan (levered IRR, DSCR, a recession and a rate shock), developing a warehouse and selling or holding it (construction cost escalation from the government's producer price index), refinancing a maturing loan when rates may rise (10-year Treasury from FRED), and choosing among several deals under an equity budget and a risk limit. In the desktop gallery under Real estate, with a step-by-step [tutorial](guide/tutorial-real-estate-commercial.md) that builds an acquisition model from scratch and writes a deal memo as a PDF. The models support one decision under the stated assumptions; they are not investment advice, and guidance will be added in a future version of 8ball. See [commercial real estate templates](guide/build-a-model.md#commercial-real-estate-templates).
```

## README.md

In the "Example models and datasets" sentence, next to the residential entry:

```markdown
[commercial real estate templates](docs/guide/build-a-model.md#commercial-real-estate-templates) (step by step: [commercial real estate tutorial](docs/guide/tutorial-real-estate-commercial.md))
```

## python/tests/test_api.py

```python
@pytest.mark.parametrize("template_id, sources", [
    ("re-com-office-lease-renew-vs-relocate", 0), ("re-com-multi-tenant-acquisition", 0),
    ("re-com-industrial-development", 1), ("re-com-refinance-rate-risk", 1),
    ("re-com-deal-portfolio", 0),
])
def test_commercial_real_estate_templates_validate_and_run(template_id, sources, tmp_path):
    for m in (eb.Model.from_template(template_id), eb.Model.from_template(template_id, write_to=str(tmp_path))):
        assert m.validate() == []
        r = m.run(trials=500, seed=7)
        assert len(r.attribution) == sources
```

`sources` is the number of fetched data entries (FRED snapshots), as in the beauty test. This
test was not run on the commercial branch (no Python build there); the same templates pass
`validate --strict` and seed-7 runs in `real_estate_commercial_templates.rs`.

## specs/epics/e41-real-estate/epic.yaml

Stories for the commercial half:

```yaml
  - id: e41s08
    title: re-com-office-lease-renew-vs-relocate — tenant's view, renewal rent against new space with TI allowance, free rent, moving and downtime; NPV of occupancy cost
    bcps: 1
    delta: ADDED
    status: done
    depends_on: []
  - id: e41s09
    title: re-com-multi-tenant-acquisition — rent roll with rollover, renewal probability, downtime, credit loss, exit cap; levered IRR, DSCR; scenarios base, recession, rate shock
    bcps: 1
    delta: ADDED
    status: done
    depends_on: []
  - id: e41s10
    title: re-com-industrial-development — land, hard and soft costs with overrun and PPI escalation (FRED PCU236221236221), construction loan interest, lease-up; sell at stabilisation or hold
    bcps: 1
    delta: ADDED
    status: done
    depends_on: []
  - id: e41s11
    title: re-com-refinance-rate-risk — maturing loan, NOI and 10-year Treasury (FRED GS10) paths, LTV/DSCR/debt-yield sizing; chance of a shortfall and equity needed
    bcps: 1
    delta: ADDED
    status: done
    depends_on: []
  - id: e41s12
    title: re-com-deal-portfolio — six deals under an equity budget and a CVaR limit, grid optimization
    bcps: 1
    delta: ADDED
    status: done
    depends_on: []
  - id: e41s13
    title: Commercial tutorial — docs/guide/tutorial-real-estate-commercial.md, desktop first with CI-checked CLI steps
    bcps: 1
    delta: ADDED
    status: done
    depends_on: [e41s09]
  - id: e41s14
    title: Commercial deal memo example and template tests — `8ball report ... --pdf` in the tutorial (CI), crates/eightball-cli/tests/real_estate_commercial_templates.rs
    bcps: 1
    delta: ADDED
    status: done
    depends_on: [e41s09, e41s13]
```
