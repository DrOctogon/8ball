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
