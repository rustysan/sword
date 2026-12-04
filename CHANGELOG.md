# Changelog

## 0.1.1

The `laravel` feature now accepts Laravel Rust `>=0.1.0, <0.3.0`. The suite passes
unchanged against 0.1.0, 0.1.6 and 0.2.0, and `Cargo.lock` resolves 0.2.0.

## 0.1.0

First release. Blade-inspired `.sword.html` templates translated to MiniJinja:
control flow, ranges, includes, layouts, sections, stacks, fragments, components
(including typed components and `@aware`), attribute helpers, validation bags,
`@auth`/`@can` over an `AuthContext`, `@env`/`@session`/`@context`/`@vite` host
values, development-only `@dump`, and an optional Laravel Rust adapter
(`laravel` feature, Laravel Rust `>=0.1.0, <0.1.5`).

The Laravel adapter registers a `SwordSettings` section (`SWORD_CACHE_CAPACITY`, `SWORD_DUMP`) that applications can override in `with_config`, refuses to boot with `@dump` enabled outside `local` or `testing`, and no longer forces Laravel Rust's `minijinja` feature on applications.
