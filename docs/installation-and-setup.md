---
title: Installation
weight: 3
---

Use a local checkout until the renamed crate is published.

```toml
[dependencies]
rustysan-sword = { path = "../rustysan-sword" }
# With Laravel Rust:
# rustysan-sword = { path = "../rustysan-sword", features = ["laravel"] }
```

Features, none of them on by default:

- `laravel`: `rustysan_sword::laravel::SwordServiceProvider` for Laravel Rust `>=0.1.0, <0.3.0`.
- `dump`: development-only `@dump`. It also needs `Config::dump(true)` and a `local` or `testing` environment.

Import the engine as `rustysan_sword::Sword`. The minimum supported Rust version is 1.99, which Laravel Rust itself requires.

Register the Laravel adapter explicitly during bootstrap; see [the Laravel adapter](laravel.md).
