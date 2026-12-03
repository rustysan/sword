# Changelog

## 0.1.0

First release. Blade-inspired `.sword.html` templates translated to MiniJinja:
control flow, ranges, includes, layouts, sections, stacks, fragments, components
(including typed components and `@aware`), attribute helpers, validation bags,
`@auth`/`@can` over an `AuthContext`, `@env`/`@session`/`@context`/`@vite` host
values, development-only `@dump`, and an optional Laravel Rust adapter
(`laravel` feature, Laravel Rust `>=0.1.0, <0.1.5`).

Not Blade-complete: see `BLADE_FEATURE_CHECKLIST.md` for what is and is not covered.
