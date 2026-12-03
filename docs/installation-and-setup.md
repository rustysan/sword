---
title: Installation
weight: 3
---

```toml
[dependencies]
rust-avel-sword = "0.1"
# With Laravel Rust:
# rust-avel-sword = { version = "0.1", features = ["laravel"] }
```

Features, none of them on by default:

- `laravel`: `rust_avel_sword::laravel::SwordServiceProvider` for Laravel Rust `>=0.1.0, <0.1.5`.
- `dump`: development-only `@dump`. It also needs `Config::dump(true)` and a `local` or `testing` environment.

Import the engine as `rust_avel_sword::Sword`. The minimum supported Rust version is 1.99, which Laravel Rust itself requires.

Register the Laravel adapter explicitly during bootstrap; see [the Laravel adapter](laravel.md).
