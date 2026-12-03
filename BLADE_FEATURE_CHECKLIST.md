# Sword Blade Feature Checklist

This checklist describes Sword's current Blade-inspired feature set. Sword is an unpublished prototype; compatibility is claimed only for behavior covered by its tests. See [README.md](README.md) for expression rules, component scope, cache behavior, and the Blade reference suite, and [BLADE_COMPATIBILITY_ROADMAP.md](BLADE_COMPATIBILITY_ROADMAP.md) for the proposed implementation plan.

- **Supported**: implemented for the documented subset.
- **Partial**: a subset is implemented or a practical alternative exists.
- **Not supported**: no corresponding Sword feature exists today; it may be a future milestone.
- **Not applicable**: PHP-specific functionality that Sword does not plan to execute; a Rust-native alternative may be possible.

Sword expressions use `name` and `user.email`, not PHP's `$name` and `$user->email`.

## Echoing, escaping, and comments

- [x] **Supported:** `{{ name }}` outputs HTML-escaped data.
- [ ] **Not supported:** `{!! $html !!}` raw, unescaped interpolation. It is rejected with a syntax error rather than rendered as text; `{{-` and `-}}` whitespace-control markers are rejected the same way.
- [x] **Supported:** `{{-- Comment --}}` removes a template comment from the output.
- [x] **Supported:** `@{{ var }}` leaves an expression for a frontend framework.
- [x] **Supported:** `@@directive` outputs a literal directive, such as `@@if` → `@if`.
- [x] **Supported:** `@verbatim` / `@endverbatim`.

## Conditionals and state checks

- [x] **Supported:** `@if`, `@elseif`, `@else`, and `@endif`. `@else` and `@elseif` also work inside `@isset`, `@empty(...)` and `@unless`, as in Blade.
- [x] **Supported:** `@unless` / `@endunless` use Sword truthiness.
- [x] **Supported:** `@isset` / `@endisset` check for a defined, non-null value. An evaluated missing base in a nested lookup remains an error.
- [x] **Supported:** standalone `@empty` / `@endempty` checks missing or false values under Sword truthiness; `@empty` also serves as the `@forelse` branch.
- [x] **Supported:** `@switch(expr)`, `@case(value)`, `@default`, and `@endswitch`, with Blade's fallthrough and `@break` / `@break(condition)`. Cases compare with Sword equality (`1` does not equal `"1"`), `@default` must be last, and `@break` must be directly inside a case. `@continue` inside a switch continues the enclosing loop, where PHP treats it as `break`.
- [x] **Supported (data-driven):** `@auth` / `@elseauth` / `@endauth` and `@guest` / `@elseguest` / `@endguest`, with an optional quoted guard, matching Blade byte for byte in the `access` fixture. They read the `auth` view data, an `AuthContext` the handler fills; see the README's Authentication and authorization section. A missing `auth` or unrecorded guard is a render error.
- [x] **Supported (data-driven):** `@can` / `@elsecan` / `@endcan`. `@can('ability')` and `@can('ability', subject)` look up an outcome the handler recorded with `AuthContext::ability` or `ability_for`; the subject is a string or integer such as a record id, not a model. Unrecorded checks are render errors, never allow or deny.
- [x] **Supported (data-driven):** `@cannot` / `@elsecannot` / `@endcannot`, the negation of `@can` with the same recorded outcomes.
- [x] **Supported (data-driven):** `@canany([...])` / `@elsecanany` / `@endcanany`, true when any listed ability is allowed; every listed ability must be recorded.
- [x] **Supported:** `@env('name', ...)` / `@env([...])` with `*` wildcards, `@production`, and their closers, with `@else` and `@elseif` branches, matching Blade byte for byte in the `host` fixture. The environment is `Config::environment()` (builder, or `SWORD_ENVIRONMENT`, default `production`), and the Laravel adapter uses the application's `APP_ENV`.
- [x] **Supported (Laravel adapter only):** `@session('key')` / `@endsession` and `@context('key')` / `@endcontext` bind `value` for their body when the key is present and not null, and restore the outer `value` afterwards, as Blade does. The standalone engine has no session or context, so they are render errors there. `@else` is not supported inside them.

```html
@if(user is defined and user != none)
    Hello, {{ user.name }}
@endif
```

## Loops and iteration

- [x] **Intentionally unsupported, replaced by ranges:** `@for` / `@endfor`. Use `@foreach(0..5 as i)` or `@foreach(1..=5 as i)` (see the README's Ranges section); `@forelse` and `@each` accept ranges too.
- [x] **Supported:** `@foreach(items as item)` / `@endforeach`.
- [x] **Supported:** `@forelse(items as item)` / `@empty` / `@endforelse`.
- [x] **Intentionally unsupported:** `@while` / `@endwhile`. Sword has no mutable state in templates and an unbounded loop has no termination guarantee; use a bounded range or `@foreach`.
- [x] **Supported:** `@continue`, including conditional forms.
- [x] **Supported:** loop `@break`, including conditional forms.
- [x] **Supported:** loop metadata `loop.index` (zero-based), `iteration` (one-based), `remaining`, `count`, `first`, `last`, `even`, `odd`, `depth` (one-based) and `parent`, matching Blade's `$loop` in the `loops-meta` fixtures, including nested loops, `@forelse` empty branches and included views. `parent` is `none` in a top-level loop, so `loop.parent.index` there is an error. Blade's `null` counts for uncountable iterables do not occur, because Sword loops only over sequences and maps. `loop.length` and `loop.index0` are not part of the contract.

Nested loops restore the outer loop's metadata. In an `@empty` branch, `loop` refers to the enclosing loop, when present.

```html
@foreach(orders as order)
    <p>{{ loop.iteration }}. {{ order.reference }}</p>
@endforeach
```

## Layouts, sections, stacks, and subviews

- [x] **Supported:** `@extends('layout')`.
- [x] **Supported:** `@section('name')` ... `@endsection`, the inline `@section('name', content)` (content is escaped), and the closers `@stop`, `@show`, `@append` and `@overwrite`. Definitions combine in Blade's order: a layout's section wraps or is replaced by the child's, `@append` adds after what exists, and `@overwrite` replaces it.
- [x] **Supported:** `@yield('name')` and `@yield('name', default)`; the default is an expression and is escaped when printed.
- [x] **Supported:** `@parent` inside a section, including chains through several layouts. An unresolved `@parent` prints nothing.
- [x] **Supported:** `@hasSection('name')` and `@sectionMissing('name')`, closed by `@endif` and accepting `@else`. A section that holds only whitespace counts as missing, as in Blade.
- [ ] **Partial:** `@include('view')` and `@include('view', {'key': value})` take a quoted literal name, inherit caller scope, and add the data object for the included view only. Values are evaluated in the caller's scope before binding. Variable view names are not supported.
- [x] **Supported:** `@includeIf`, `@includeWhen`, `@includeUnless`, and `@includeFirst` follow Blade's output and lazy-lookup behavior; `@includeFirst` fails with a clear error when no view exists.
- [ ] **Partial:** `@each('view', items, 'item', 'empty')` matches Blade for sequences, maps (`key` is bound), empty views and `raw|` text. It shares the caller's scope instead of starting an empty one, and `items` must be a sequence or a map.
- [x] **Supported:** `@push('scripts')` / `@endpush`.
- [x] **Supported:** `@prepend('scripts')` / `@endprepend`. Prepended content prints newest first, before pushed content, grouped by render depth exactly as in Blade.
- [x] **Supported:** `@stack('scripts')` and `@stack('scripts', 'default')`. The default is a quoted literal, printed raw as in Blade, and is used only when nothing was pushed or prepended (an empty push counts).
- [x] **Supported:** `@pushOnce('stack')` / `@endPushOnce` and `@pushOnce('stack', 'key')`. A skipped block never evaluates its body.
- [x] **Supported:** `@prependOnce('stack')` / `@endPrependOnce`, with the same keys as `@pushOnce`.
- [x] **Supported:** `@once` / `@endonce` runs each block once per render, keyed by template and position. `@once('key')` shares one key across the whole render; keys are quoted literals (letters, digits, `_`, `-`, `.`, `:`) rather than expressions.
- [x] **Supported:** `@fragment('name')` / `@endfragment` prints its body in place, as in Blade, and records it. `Sword::render_fragment` and `render_source_fragment` return one fragment, and with the `laravel` feature `View::fragment` / `fragment_if` do the same. The whole template still runs, so layouts, sections and stacks take effect and an error elsewhere still fails the request. A repeated name keeps its last capture, and a fragment that never ran is `Error::FragmentNotFound`.

```html
@once
    @push('scripts')
        <script src="/widget.js"></script>
    @endpush
@endonce

@stack('scripts')
```

## Components, forms, and assets

- [ ] **Partial:** anonymous-style `<x-component-name>` components, default slots, and named slots are supported. Class-based Blade components are not supported. Named slots support both `<x-slot name="header">` and `<x-slot:header>`.
- [x] **Supported:** `@props([...])` declares accepted props and defaults within Sword's component subset.
- [x] **Supported:** `@aware(['color' => 'gray', 'size'])` in a component reads each prop from the nearest enclosing component that was passed it, including components that wrap this one in their slot or render it in their template, and falls back to the default, or to `none` when there is none (Blade gives `null`). Defaults are evaluated only when needed. Keys use Sword's snake_case prop names, so `show-all="x"` is read as `'show_all'` where Blade reads `'showAll'`. Where several ancestors supply a key, the nearest by nesting wins; Blade can prefer a rendering ancestor over a nearer slot ancestor, which Sword does not copy.
- [x] **Supported:** `<x-dynamic-component :component="name" ...>` (or `component="badge"`) renders the component named at render time, with attributes, props, slots, named slots and `@aware` working as for a normal component, and matches Blade byte for byte for props and attributes. The name must be a string of identifiers joined by dots; it is always looked up as `components.<name>`, so view data can only choose a component, never another view or a path. Blade's own dynamic component does not support `<x-slot name="...">` slots; Sword does. `@dynamicComponent` is not a Blade directive. If the name comes from user input, validate it against your own list first.
- [x] **Supported (Rust-native, no Blade equivalent):** typed components. A serde props struct registered with `Sword::with_component::<T>("name")` replaces Blade's PHP component classes: required fields, defaults, enums, `prepare`, `Html` trusted markup and opt-in strict attributes. Literal attributes are strings (`:size="3"` for numbers); `@props` is rejected for a typed component. See the README.
- [x] **Supported:** `@csrf` uses the current Laravel session token through the adapter. It emits the hidden `_token` input with `autocomplete="off"`, as Blade does. Rendering outside a session fails with an error that says how to supply a token.
- [x] **Supported:** `@method('PUT')` generates method spoofing input.
- [x] **Supported:** `@error('field')` / `@enderror` exposes `message`; named bags such as `@error('email', 'login')` are also supported.
- [x] **Supported:** `@class([...])` and `@style([...])` take quoted literals, each optionally followed by `=> condition`, and render a complete, escaped `class="..."` or `style="..."` attribute. Styles end with `;` and are space-separated, as in Blade. Component attribute merging is available through `attributes.merge(...)`.
- [x] **Supported:** `@checked`, `@selected`, `@disabled`, `@readonly`, and `@required` output their attribute when the condition is truthy.
- [x] **Supported (Laravel adapter only):** `@vite('entry')`, `@vite([...])` and `@viteReactRefresh` print the framework's trusted asset tags (dev server through `public/hot`, otherwise the built manifest). Not supported: Blade's second argument, a build directory, and the CSP nonce helper. Standalone engines have no Vite integration; `@vite` there is a render error.
- [ ] **Not applicable:** `@use` imports of PHP classes, functions, or constants. A Rust-native integration would use typed Rust APIs or a separately designed compile-time mechanism.
- [x] **Intentionally unsupported:** `@inject('name', Service)`. Sword expressions cannot call methods, so an injected service object would have nothing to offer a template, and laravel-rust's `resolve::<T>()` is asynchronous and typed, so the synchronous engine cannot call it. Resolve services in the handler and pass the results as view data, or as an `AuthContext` or typed component props. See the roadmap's decision.
- [x] **Intentionally unsupported:** `@php` / `@endphp` and inline `@php(...)`. Sword does not execute PHP and will not execute Rust from a template; compute in the handler. The evaluation is in `RUST_EXECUTION_DESIGN.md`.
- [x] **Supported, development only:** `@dump(value, ['field', ...])` behind the opt-in `dump` Cargo feature, `Config::dump(true)` (or `SWORD_DUMP=1`, `SwordServiceProvider::dump(true)`) and a `local` or `testing` environment; otherwise it renders nothing and never evaluates its argument. Maps show only the fields you list. **Intentionally unsupported:** `@dd`, a syntax error, because stopping a render halfway has no useful meaning with sections, fragments and stacks.

```html
<x-panel title="Orders">
    <x-slot name="header"><h2>Your orders</h2></x-slot>
    <p>Default slot content</p>
</x-panel>

@error('email', 'login')
    <p>{{ message }}</p>
@enderror

<input @if(is_disabled)disabled@endif>
```
