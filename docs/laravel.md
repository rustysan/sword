---
title: Laravel Rust adapter
weight: 16
---

With the optional `laravel` feature, `rustysan_sword::laravel::SwordServiceProvider` registers the `sword.html` extension through `Engine`, the view-engine API that Laravel Rust documents for other template languages. Laravel tries the most recently registered extension first, so this provider gives Sword precedence over an existing `.html` engine when registered later. A Laravel bootstrap fixture verifies mixed views, precedence, and session-backed CSRF fields. Markup attached with `View::with_html` is displayed unescaped, and every other value is still escaped. `View::fragment` and `fragment_if` render one `@fragment` block (see below); plain-text rendering returns a template error. A template without a session cannot render `@csrf`, and says so.

## Registering and configuring the provider

Register the provider explicitly, in the order you want (a later provider overrides an earlier one for the same extension):

```rust,ignore
Application::configure().with_providers(|providers| {
    providers.add(SwordServiceProvider::new().component::<Alert>("alert")?);
});
```

The provider adds a `SwordSettings` section to the application's configuration, read from the environment when the application starts and overridable with `with_config`, as Laravel Rust's package guide describes:

- `cache_capacity` (`SWORD_CACHE_CAPACITY`, default 128): the number of cached templates, at most 100,000; zero turns the cache off.
- `dump` (`SWORD_DUMP`, default `false`): enables `@dump`. It needs the `dump` Cargo feature and a `local` or `testing` environment.

```rust,ignore
.with_config(|config, _| {
    config.section_mut::<SwordSettings>().cache_capacity = 256;
})
```

Values given to the provider (`with_cache_capacity`, `dump`) win over the section. A malformed value such as `SWORD_CACHE_CAPACITY=lots` stops startup and names the variable.

With the `dump` feature on, the provider also checks at boot: enabling `@dump` in any environment other than `local` or `testing` stops the application from starting, with an error that names the environment, instead of silently rendering nothing.

The `laravel` feature enables no Laravel Rust features, so an application that installs this crate is not forced to take MiniJinja or Inertia.

**Compatibility.** The crate declares Rust 1.99 as its minimum (`rust-version`), matching Laravel Rust; the whole suite passes on 1.99 and on the current stable release. The adapter accepts Laravel Rust `>=0.1.0, <0.3.0`; its tests pass against 0.1.0, 0.1.6 and 0.2.0, which `Cargo.lock` resolves. The `Engine` and `Template` API that the adapter uses is the same in all three. The releases in between are not tested.
