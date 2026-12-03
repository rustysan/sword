# Sword Blade Compatibility Roadmap

This is a proposed plan, not a list of features that already work. The current state is tracked in [BLADE_FEATURE_CHECKLIST.md](BLADE_FEATURE_CHECKLIST.md). Sword owns its template language and remains usable without Laravel; Blade is the behavioral reference for the subset that the comparison suite establishes.

## Classify PHP-specific features

- **Not applicable: `@php` / `@endphp` and inline `@php(...)`.** Sword runs on Rust and does not execute PHP. This is not an unfinished PHP feature.
- **Not applicable: PHP `@use`.** Importing PHP classes, functions, or constants has no meaning in Sword. A Rust-native API for supplying data or helpers could address some of the same needs.
- **Rust-native equivalents are possible:** data can already be prepared in Rust before rendering. A future typed helper API or an optional compile-time `@rust` facility could provide other integrations. Neither is implemented today, and neither would make PHP syntax executable.
- **Framework-specific, rather than impossible:** auth, authorization, session, asset, and container features depend on Laravel Rust APIs. Keep them in the optional adapter and verify the installed framework version before promising support.

## Milestone 1: Common template syntax

Deliver the small, high-use features that can be expressed using the existing rendering model:

- [x] Add `@unless` / `@endunless`, `@isset` / `@endisset`, and standalone `@empty` / `@endempty`. Specify how each handles missing values, null, and Sword's truthiness; distinguish standalone `@empty` from the `@forelse` branch.
- [x] Add `@checked`, `@selected`, `@disabled`, `@readonly`, and `@required`, including whitespace and escaping behavior.
- [x] Add `@verbatim` / `@endverbatim` and the literal-echo form `@{{ ... }}` without parsing their protected contents as Sword expressions.
- [x] Add `@class` and `@style` after defining accepted Sword expressions, condition handling, attribute escaping, and ordering.
- [x] Add `@continue` and `@break`, including conditional forms and nested-loop behavior.
- [x] Decide whether `@switch` should share `@break` syntax, then implement `@switch`, `@case`, `@default`, and `@endswitch`. Decision: share it. Blade compiles to a PHP `switch`, so a case falls through until `@break`, and grouped cases depend on that; Sword keeps those semantics and compares byte for byte with Blade.

Acceptance: test nesting, malformed directives, quoted text, source locations, and escaping through the public render API. Add paired Blade fixtures for the behaviors promised to match Blade, including intentional differences in truthiness or expression syntax.

## Milestone 2: Views, sections, and stacks

- [x] Add include data and `@includeIf`, `@includeWhen`, `@includeUnless`, `@includeFirst`, and `@each`. Scope: the included view shares the caller's scope, data values are evaluated in the caller's scope before binding, and `@each` is intentionally not isolated. Lookup is lazy, so skipped branches never open a view.
- [x] Add section fallbacks, `@parent`, `@hasSection`, and `@sectionMissing`, with `@stop`, `@show`, `@overwrite`, `@append` and the inline `@section('name', content)`. All of them match Blade byte for byte in the `sections` fixtures, including `@parent` chains through two layouts.
- [x] Add `@prepend` / `@endprepend`, stack defaults, `@pushOnce`, `@prependOnce`, and explicit once keys. Establish ordering and key scope against Blade, including nested layouts and repeated components. Verified byte for byte in the `stack-family` fixtures: keys are global to a render, keyless `Once` blocks are keyed by template position, and prepends group by render depth.
- [x] Add `@fragment` / `@endfragment`. Standalone: `Sword::render_fragment` and `render_source_fragment`. Adapter: `Template::block()` selects the fragment, so `View::fragment` and `fragment_if` work through the normal `view()` path. Both match Blade byte for byte in the `fragments` fixtures, including nesting and repeated names.

Laravel Rust facts for the fragment item (checked in `laravel-rust` 0.1.0 and 0.1.4, where the engine API is identical): `Template::block()` carries the requested fragment name, and an engine without blocks must fail with a `TemplateError`, which the adapter does today. A future adapter can render the whole template while capturing named fragments, as `__sword_section` does, then return only the requested one. `View::fragment` and `fragment_if` exist in 0.1.0.

Acceptance: compare byte-for-byte Blade fixtures for evaluation order, empty and missing cases, and nested templates. Preserve lazy resolution, cycle and depth checks, per-render state, and original-source diagnostics.

## Milestone 3: Components and loop metadata

- [x] Add the `<x-slot:name>` shorthand with the same scope and escaping as the existing named-slot form.
- [x] Define and implement `@aware` for supported ancestor props, including nested components, missing ancestors, and defaults.
- [x] Add `<x-dynamic-component :component="...">`. The name is validated at render time and always placed under `components.`; cycle and depth checks, caller scope and diagnostics are the same as for a static component. Blade's own dynamic component cannot take `<x-slot name="...">` slots, so Sword is a superset there.
- [x] Rust-native typed components: a serde props struct registered with `Sword::with_component::<T>(name)` (and `SwordServiceProvider::component`), with `Component::prepare`, the `Html` trusted-markup type, opt-in `STRICT_ATTRIBUTES`, a per-engine cache and located errors. Decisions: unknown attributes become attributes by default, literals are not coerced (`:size="3"`), the adapter cache is per provider. See the README's Typed components section and `TYPED_COMPONENTS_DESIGN.md`.
- [x] Add useful loop metadata such as `remaining`, `count`, `even`, `odd`, `depth`, and `parent`, with explicit behavior for empty branches and nested loops.
- [x] Evaluate `@for` and `@while`. Decision: not added. Counted loops use the range syntax `@foreach(0..5 as i)` / `0..=5`, which terminates by construction and keeps loop metadata; `@while` is omitted because templates have no mutable state and no termination bound.

Acceptance: add paired Blade comparisons where the semantics match; use Sword-specific tests for Rust-native or intentionally different behavior. Test nested components, slots, escaping, and source maps.

## Milestone 4: Optional Laravel Rust helpers

First inspect the bundled documentation and source of the pinned `laravel-rust` release for each API and request-context capability.

- [x] `@auth`, `@guest` and guard selection. Finding: laravel-rust 0.1.0 and 0.1.4 give a view engine no user, guard or gate, and their authorization is asynchronous and typed, so the engine cannot run it. Decision: the directives read an `AuthContext` that the handler passes as the view data `auth`.
- [x] `@can`, `@cannot`, `@canany` and their `@else...` forms, over outcomes the handler recorded with the real policies. Syntax: `@can('ability')` or `@can('ability', subject)` with a string or integer subject; no model arguments. See the README.
- [x] `@env`, `@production`, `@session` and `@context`. The adapter reads the framework's `APP_ENV`, the request session and the framework context; standalone has a configured environment and no session or context (render error). Missing or null keys skip the block, as in Blade; `value` is restored after nested blocks. Verified against Blade through the adapter.
- [x] `@vite` and `@viteReactRefresh` over `laravel::view::vite` and `vite_react_refresh`. Development: while `public/hot` exists the tags load from the dev server and, in debug mode, include the framework's reload script. Production: tags come from `public/build/manifest.json`, including CSS and preloads; a missing manifest renders an HTML comment and logs an error. Missing hooks: the framework's `vite(entries)` takes no build directory (Blade's second argument is rejected) and 0.1.0 has no CSP nonce; the entry list is the only input.
- [x] Evaluate `@inject`. Decision: not added. (1) Blade's `@inject` exists to call methods on a resolved service, and Sword expressions reject function calls, so the object would be unusable; only its serialized data could appear, which the handler can pass directly. (2) `laravel::resolve::<T>()` is async and needs the application context, so the synchronous engine cannot run it, and an adapter-side string-to-type registry would be the PHP-style locator this milestone rules out. (3) Resolving in the handler keeps I/O off the render path and errors typed. Use view data, `AuthContext`, or typed component props; a future explicitly registered typed view-data provider would be a separate design if repeated presentation logic justifies it.
- [x] `@dump` / `@dd`. Decision: `@dump` with an explicit field allowlist, as the workspace rules require; no `@dd`. Output: an escaped `<pre class="sword-dump">` of the value, with scalars and sequences shown, map fields shown only when named in the second argument, and every other field only counted. Bounds: depth 6, 50 entries, 200-character strings, 8 KiB. Production behavior: the `dump` feature is off by default so no collector is compiled in; with it, a runtime flag and a `local` or `testing` environment are both required, so feature unification cannot enable it, and when ineligible the argument is not evaluated. No value is logged or traced.

Remaining adapter gaps, from the engine contract in `laravel-rust`: the adapter now uses the template's session, environment and context, and each provider owns its cache, but it still provides no `old_input`, `js`, `url` or `csp_nonce` helpers and no `View::with_status` handling, and debug mode does not yet re-read templates on every render. Trusted `View::with_html` markup is already shown unescaped. Only 0.1.4 bundles `docs/*.md`, so check helper APIs there.

Acceptance: verify the normal Laravel `view()` path and standalone feature isolation. Add request-isolation and concurrent-render tests for request-derived data; document exact upstream limitations.

## Milestone 5: Rust-native computation and `@rust`

**Cancelled.** Decision: calculations and I/O stay in Rust handlers, and no `@rust` directive or registered-helper API is added. The evaluation is kept in `RUST_EXECUTION_DESIGN.md` in case the question returns. The text below is the original plan.

A Rust equivalent is technically possible, but its execution model must be explicit:

1. **Recommended first:** keep calculations and I/O in Rust handlers, then pass serializable results to Sword. Consider a small, typed, explicitly registered helper API if repeated presentation logic justifies it; define accepted arguments, errors, escaping, concurrency, and how it stays independent of MiniJinja types.
2. **Optional future design:** investigate a separate opt-in, compile-time Rust template workflow, such as a procedural macro or build-time code generation. It could compile trusted `@rust` blocks into the application binary and report compiler errors against the template. This requires a concrete design for Rust scope, borrowing, types, incremental builds, diagnostics, and interoperability with existing runtime-loaded `.sword.html` views.
3. **No assumption of runtime execution:** an installed application cannot simply execute arbitrary Rust text from an edited template. Supporting runtime Rust would require a compiler or another execution environment and a separate design; it is not part of the current Sword contract.

The evaluation is in `RUST_EXECUTION_DESIGN.md`: handler-side computation stays the default, registered typed helpers are the one option worth building, compile-time `@rust` is deferred to a separate crate, and runtime Rust is rejected.

`@rust` is a proposed Rust-native feature, not Blade-compatible PHP and not currently implemented. Do not mark it supported until its execution model and tests exist.

## Completion requirements for each milestone

- Keep Sword's standalone API and the optional Laravel boundary intact; keep MiniJinja private.
- Preserve escaping, source-mapped errors, cache invalidation, render-local state, lazy lookups, and visited dependency cycle/depth checks.
- Generate Blade reference output with the pinned Laravel PHP fixture runner and check in the results; normal Rust tests must not depend on PHP.
- Update the checklist, README, examples, and showcase for delivered features. Claim parity only for behaviors covered by comparison tests.
- Run `cargo check`, `cargo clippy -- -D warnings`, and `cargo test` with default and `laravel` features; verify the default release build and the showcase HTTP test when applicable.
