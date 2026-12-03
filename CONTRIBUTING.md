# Contributing

Thanks for helping. Read the workspace and package `AGENTS.md` files before editing.

From the package directory, run these before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features laravel,dump -- -D warnings
cargo test --locked
cargo test --locked --features laravel,dump
cargo doc --locked --no-deps --features laravel,dump
cargo package --locked --list
```

Include a regression test for a bug fix, and update the README when you change the public API. Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Public types should implement `Debug`, and fallible operations should return typed errors rather than panic on expected failures.

A change to template syntax needs a fixture in `tests/fixtures`.

Keep `Cargo.lock` committed; it makes CI and the advisory audit reproducible.

Registry publication is a separate, explicitly authorized step. Do not bump the version or tag a release in a feature pull request.
