---
title: Configuration
weight: 5
---

```rust
use rust_avel_sword::{Config, Sword};

let config = Config::builder()
    .root("resources/views")
    .cache_capacity(256)
    .build()?;
let sword = Sword::new(config);
# Ok::<(), rust_avel_sword::ConfigError>(())
```

`Config` has private fields and is always valid: it is built by `Config::builder()`, `Config::from_env()` or `Config::default()`, and every path checks its limits. A configuration needs at least one non-empty template root, and the cache capacity is at most 100,000 templates (zero disables the cache). `Config::from_env()` reads `SWORD_VIEWS` (roots separated like `PATH`) and `SWORD_CACHE_CAPACITY` once; call it at startup, never on a request path. Unset variables keep the defaults. To override environment values in code, start from `ConfigBuilder::from_env()?` and call the builder's setters: explicit roots and capacity replace the environment-derived ones. `ConfigBuilder::from_vars` takes any variable source for tests. Invalid values return a typed `ConfigError` that names the variable and never prints its value. `Sword` itself never reads or changes the process environment. The Laravel adapter does not use `Config` yet: it resolves views through Laravel's finder, and its process-wide cache is fixed at 128 templates.
