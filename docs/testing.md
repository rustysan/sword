---
title: Testing
weight: 17
---

Run these checks from the package directory:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features laravel,dump -- -D warnings
cargo test
cargo test --features laravel,dump
cargo doc --no-deps --features laravel,dump
cargo package --list
```

Set `RUSTDOCFLAGS` to `-D warnings` when running `cargo doc`. README.md and all Markdown pages in docs/ run as rustdoc tests; lines starting with `# ` are compiled but hidden.

Also check the default release build contains no `@dump` code, and each feature on its own:

```sh
cargo build --release
strings target/release/librust_avel_sword.rlib | grep -c sword-dump
cargo test --features dump
cargo test --features laravel
```

The grep prints `0` for a default build.
