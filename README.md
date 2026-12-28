# Algazel

Algazel is an experimental tool for cumulative research by people and software agents. The aim is to help the next investigator find relevant work, inspect its evidence, and decide which conclusions still apply.

Imagine finding a proof that a sort preserves the order of records with equal timestamps. Does that guarantee a customer will never see a duplicate across two pages? If the database returns tied rows in a different order on the second request, each sort can be stable and the customer can still see the same record twice.

Algazel aims to help researchers find both the earlier result and the assumption that matters for the new question.

## Try a local lookup

Build with Rust and Cargo (2024 edition) and have Git on your path. From this checkout, try the following.

```sh
cargo build --locked
./target/debug/agz search 'duplicate' README.md
./target/debug/agz search --json 'duplicate' README.md
```

Copy the `COMMIT:PATH:LINE` locator from a result and pass it to `agz show` in the same repository. Quote locators containing spaces. The command reopens the original source even if the file changes later, provided the commit is still available locally.

```sh
./target/debug/agz show "$(git rev-parse HEAD):README.md:5" --context 1
```

Search checks a case-sensitive literal in explicitly named files, in order. It defaults to the committed HEAD. Use `--rev` to select a revision, `--repo` to choose a worktree root, and `-k` to change the five-line result limit. Paths are relative to the selected root. Both commands accept `--json`.

This first experiment reads regular UTF-8 text files up to 8 MiB each. It does not search uncommitted edits or build an index. An empty result means the literal was absent from the selected files. An invalid locator or unavailable source exits with status 2.

Run `cargo test --locked` for the local integration tests.

See [Contributing](CONTRIBUTING.md) for the development workflow. Algazel is licensed under the [Apache License, Version 2.0](LICENSE).
