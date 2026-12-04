# rustysan-sword

Blade-inspired HTML templates for Rust. Templates are `.sword.html` files that Sword translates to MiniJinja, which it uses privately, and renders against `serde` data.

## Installation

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

Requires Rust 1.99+, the same as Laravel Rust. Tested against Laravel Rust 0.1.0, 0.1.6 and 0.2.0. See [installation and setup](https://github.com/rustysan/sword/blob/main/docs/installation-and-setup.md).

## Usage

```rust
use rustysan_sword::Sword;
use serde_json::json;

let html = Sword::default().render_source(
    "greeting", "Hello {{ name }}", &json!({"name": "<Ada>"})
)?;
assert_eq!(html, "Hello &lt;Ada&gt;");
# Ok::<(), rustysan_sword::Error>(())
```

`Sword::render` resolves dotted names to `.sword.html` files under ordered template roots, `resources/views` by default. Guides:

- [Usage](https://github.com/rustysan/sword/blob/main/docs/usage.md): rendering, components, layouts, loops and directives
- [Configuration](https://github.com/rustysan/sword/blob/main/docs/configuration.md)
- [Components](https://github.com/rustysan/sword/blob/main/docs/components.md), including typed components
- [Authentication and authorization](https://github.com/rustysan/sword/blob/main/docs/authorization.md)
- [Environment, session and context](https://github.com/rustysan/sword/blob/main/docs/host-values.md)
- [`@dump`](https://github.com/rustysan/sword/blob/main/docs/dump.md)
- [Tracing and async use](https://github.com/rustysan/sword/blob/main/docs/tracing-and-async.md)
- [Template cache](https://github.com/rustysan/sword/blob/main/docs/caching.md)
- [Stacks, once and fragments](https://github.com/rustysan/sword/blob/main/docs/stacks-and-fragments.md)
- [Validation bags and loops](https://github.com/rustysan/sword/blob/main/docs/validation-and-loops.md)
- [Diagnostics](https://github.com/rustysan/sword/blob/main/docs/diagnostics.md)
- [Expression contract](https://github.com/rustysan/sword/blob/main/docs/expressions.md)
- [Laravel adapter](https://github.com/rustysan/sword/blob/main/docs/laravel.md)

## Testing

```sh
cargo test
cargo test --features laravel,dump
```

See [all quality checks](https://github.com/rustysan/sword/blob/main/docs/testing.md).

## Changelog

See [CHANGELOG.md](https://github.com/rustysan/sword/blob/main/CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](https://github.com/rustysan/sword/blob/main/CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

## License

MIT. See [LICENSE.md](https://github.com/rustysan/sword/blob/main/LICENSE.md).
