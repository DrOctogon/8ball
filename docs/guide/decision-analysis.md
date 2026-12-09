# Decision analysis

Five methods for hard business decisions, each with a short tutorial and a `da-*` template you
can open from **Templates → Decision analysis** in the desktop app. The examples are a winery and
a beverage brand; every number in them is an illustrative assumption. Each template's header
checks its headline numbers by hand.

| Method | The question | Who it is for | Template | Time |
|---|---|---|---|---|
| A. [Decision trees and the value of information](tutorial-da-decision-trees.md) | Should a beverage brand pay for a market test before a national launch? | Anyone deciding whether research, a pilot or a test is worth its cost | `da-market-test-value` | 15 min |
| B. [Risk attitude and certainty equivalents](tutorial-da-risk-attitude.md) | Fixed grape contract or the spot market? | Owners and finance leads for whom a bad year is more than an average | `da-grape-contract-risk-attitude` | 15-20 min |
| C. [Staged decisions and options](tutorial-da-staged-decisions.md) | Pilot a kombucha in one region, with expand-or-stop decisions at months 6 and 12, or commit now? | Teams planning a launch or investment that can be staged | `da-kombucha-pilot-options` | 15-20 min |
| D. [Portfolio selection under a budget](tutorial-da-portfolio.md) | Which of four capital projects should a winery fund? | Anyone ranking projects against a budget | `da-winery-capital-portfolio` | 15-20 min |
| E. [Sensitivity and scenarios](tutorial-da-scenarios.md) | Which unknowns matter, when does a rosé launch lose money, and how to report it? | Anyone presenting a model's answer to a decision-maker | `da-sensitivity-and-scenarios` | 15-20 min |

Start with A if decision trees are new to you. The method reference is [Decide](decide.md).

Each tutorial builds its example step by step and ends by opening its template. To try the
templates straight away, open them with `8ball tree`, `8ball optimize` or `8ball tornado`:

```sh run
8ball tree templates/da-grape-contract-risk-attitude.8ball.yaml
# => buy: spot market
8ball tree templates/da-kombucha-pilot-options.8ball.yaml
# => value 421.2500
8ball optimize --seed 7 templates/da-winery-capital-portfolio.8ball.yaml
# => fund_bottling_line=1, fund_club_app=1, fund_frost_fans=1, fund_tasting_room=0
8ball tornado templates/da-sensitivity-and-scenarios.8ball.yaml
# => demand_cases
```
