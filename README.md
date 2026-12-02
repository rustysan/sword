# rust-avel-sword

Unpublished, incomplete prototype of a Blade-inspired HTML renderer. Do not rely on it for Blade compatibility yet. The standalone crate uses MiniJinja 2 privately and has no Laravel dependency in its default feature graph.

```rust
use rust_avel_sword::Sword;
use serde_json::json;

let html = Sword::default().render_source(
    "greeting", "Hello {{ name }}", &json!({"name": "<Ada>"})
)?;
assert_eq!(html, "Hello &lt;Ada&gt;");
# Ok::<(), rust_avel_sword::Error>(())
```

`Sword::render` resolves dotted names to `.sword.html` under ordered `Config::roots`, defaulting to `resources/views`. `Config::from_env()` reads `SWORD_VIEWS` at startup. Rendering reads source on every call; there is no persistent template cache. Literal includes and layouts are loaded and checked before rendering, even inside branches that are not taken. Cycles return a typed error, and dependency chains are limited to 64 templates. Lookup rejects path separators and traversal in names.

The prototype supports experimental `<x-name>` and `<x-name />` components looked up as `components.name`, with quoted literal props, `:prop` expression bindings, a default `slot`, and `<x-slot name="header">` named slots. Props and slots are local to the component invocation; the caller’s variables remain visible, and slot bodies currently evaluate with component props in scope. Slot markup is rendered as trusted HTML after interpolation is escaped. Components may declare defaults with `@props(['type' => 'button'])`. Render `{{ attributes }}` or merge defaults with `{{ attributes.merge(['class' => 'base']) }}`; declared props are excluded, caller attributes override defaults, and classes are combined. Attribute names and values are escaped or validated. This initial merge syntax accepts a comma-separated list of simple expressions.

The prototype also supports escaped interpolation, Blade comments, `@@`, `@if` / `@elseif` / `@else`, `@foreach`, `@forelse` / `@empty`, literal-name `@include`, `@extends`, `@section` / `@endsection`, `@yield`, `@csrf`, `@method`, and `@error` / `@enderror`. Includes inherit their caller’s scope. Layouts and includes search roots in order; Laravel resolves them through its view finder. Section names must be identifiers. Expressions support field and index lookup, literals, parentheses, arithmetic, comparisons, and boolean operators; missing values are errors. Function calls, filters, and raw backend control tags are rejected. Truthiness and operator details currently follow MiniJinja 2. Whitespace is retained except for directives and comments. This is not yet a backend-independent expression contract. The translator preserves line counts for backend errors; locations within rewritten multiline expressions can still be approximate. Syntax errors include original source line and column. Only trusted template authors should supply templates while the expression contract and parser are still under development.

With the optional `laravel` feature, `rust_avel_sword::laravel::SwordServiceProvider` registers the `sword.html` extension with Laravel Rust 0.1.0. Laravel tries the most recently registered extension first, so this provider gives Sword precedence over an existing `.html` engine when registered later. A Laravel bootstrap fixture verifies mixed views, precedence, and session-backed CSRF fields. It currently rejects fragments, plain-text rendering, and trusted view markup. Laravel Rust 0.1.0 requires Rust 1.99 or newer; standalone was checked with Rust 1.98. An independent MSRV has not been established.

Full Blade component and attribute compatibility, named validation bags, loop metadata, complete expression conformance, source maps, and Blade comparison fixtures remain unimplemented. See [SPEC.md](SPEC.md) for the full target.
