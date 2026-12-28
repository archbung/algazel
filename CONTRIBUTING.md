# Contributing to Algazel

We welcome small, focused pull requests. A useful contribution can start with a research question, a reproducible example, or a correction to an assumption.

## Propose a change

1. Start a topic branch from the latest `master`. Use a short descriptive name.
2. Keep each change focused. Include a test or a reproducible check when behavior changes. Update the relevant documentation.
3. Open a pull request against `master`. Explain the question, what changed, how you checked it, and any remaining uncertainty. A draft pull request is a good place to discuss a larger proposal before investing in it.
4. Maintainers squash-merge accepted changes. Give the pull request a title that will read well in the commit history.

## Run the checks

The [Rust checks workflow](.github/workflows/ci.yml) runs on pull requests targeting `master` and pushes to `master`. It uses stable Rust on Linux. With Git, rustup, rustfmt and Clippy installed, run these commands from the checkout root to reproduce the checks.

```sh
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --workspace --all-targets -- -D warnings
cargo +stable test --locked --workspace
cargo +stable build --locked --bin agz
./target/debug/agz show "$(git rev-parse HEAD):README.md:1" --context 0
```

## Keep examples reproducible

Prefer small synthetic examples. If you use a public source, cite a stable version and check that you can share the material. Keep sensitive data, credentials, local indexes, and unpublished work out of commits and pull request descriptions.

Distinguish what a source establishes from what you infer. When a result depends on an assumption, include an example of what changes if the assumption fails.
