# Getting started

Run 8ball from a source checkout. For installers, Python wheels and MCP setup, see [INSTALL.md](../../INSTALL.md).

## Run from the source checkout

Run these commands at the repository root:

```sh norun builds from source; CI builds the binary itself
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
cargo build --locked -p eightball-cli
export PATH="$PWD/target/debug:$PATH"
8ball --version
```

The Python examples assume the local `eightball` extension was installed with `maturin develop`; see [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Next: a step-by-step tutorial

[Tutorial: should a winery pay for frost protection?](tutorial-winery.md) builds a small decision model from scratch in the desktop app (with the same steps on the command line), runs it, reads certainty and percentiles, runs a tornado chart and compares the result with a full template.

[Tutorial: grow and keep a wine club](tutorial-wine-club.md) builds a five-year monthly club model with first-year and tenured members, then uses the wine club templates to choose a club design, retention spend, tiers, a sign-up budget and a loyalty programme, with a Pareto front, a 5th-percentile risk view and the value of information.

[Tutorial: a functional drink launch, go or no-go](tutorial-beverage.md) builds and judges a small retail-launch model the same way, in the desktop app and on the command line.

[Tutorial: should you buy a house to rent out?](tutorial-real-estate-residential.md) builds a 10-year rental model with a yearly timeline, reads IRR, NPV and the chance of loss, compares a recession and a rate shock and writes a PDF deal memo; all real estate tutorials are on the [real estate tutorials](tutorial-real-estate.md) page.

[Tutorial: should you buy a multi-tenant commercial building?](tutorial-real-estate-commercial.md) builds a small leveraged acquisition model, reads the levered IRR, DSCR and chance of a loss, compares a base case with a recession and a rate shock, and writes a deal memo as a PDF.

[Decision analysis](decision-analysis.md) lists short tutorials on decision methods (decision trees and the value of information first), each with a `da-*` template.
