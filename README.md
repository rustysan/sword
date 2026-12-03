# rust-avel-sword

Blade-inspired HTML templates for Rust. Templates are `.sword.html` files that Sword translates to MiniJinja, which it uses privately, and renders against `serde` data. It is not a full Blade port; [BLADE_FEATURE_CHECKLIST.md](BLADE_FEATURE_CHECKLIST.md) lists what is covered, and where behavior differs from Blade it is documented below.

## Installation

```toml
[dependencies]
rust-avel-sword = "0.1"
# With Laravel Rust (needs Rust 1.99):
# rust-avel-sword = { version = "0.1", features = ["laravel"] }
```

| Feature | Enables |
| --- | --- |
| *(none)* | The standalone engine; no Laravel dependency |
| `laravel` | `rust_avel_sword::laravel::SwordServiceProvider` for Laravel Rust `>=0.1.0, <0.1.5` |
| `dump` | Development-only `@dump` (also needs `Config::dump(true)` and a `local`/`testing` environment) |

Import the engine as `rust_avel_sword::Sword`. The minimum supported Rust version is 1.95 (1.99 with `laravel`). Tested against Laravel PHP 12.75.0 for Blade parity and Laravel Rust 0.1.0 and 0.1.4.


```rust
use rust_avel_sword::Sword;
use serde_json::json;

let html = Sword::default().render_source(
    "greeting", "Hello {{ name }}", &json!({"name": "<Ada>"})
)?;
assert_eq!(html, "Hello &lt;Ada&gt;");
# Ok::<(), rust_avel_sword::Error>(())
```

`Sword::render` resolves dotted names to `.sword.html` under ordered template roots, defaulting to `resources/views`; see [Configuration](#configuration). Rendering reads each visited source on every call and uses a bounded in-memory artifact cache; there is no persistent template cache. Includes, components, and layouts are loaded when execution reaches them, so an include in an untaken branch is not resolved. Visited cycles return a typed error, and visited dependency chains are limited to 64 templates. Lookup rejects path separators and traversal in names.

Sword supports `<x-name>` and `<x-name />` components looked up as `components.name`, with quoted literal props, `:prop` expression bindings, a default `slot`, and `<x-slot name="header">` or `<x-slot:header>` named slots. Props and slots are local to the component invocation; the caller’s variables remain visible, and slot bodies evaluate in the caller’s scope before component props are applied. Slot markup is rendered as trusted HTML after interpolation is escaped. Components may declare defaults with `@props(['type' => 'button'])`. Render `{{ attributes }}` or merge defaults with `{{ attributes.merge(['class' => 'base']) }}`; declared props are excluded, caller attributes override defaults, and classes are combined. Attribute names and values are escaped or validated. This initial merge syntax accepts a comma-separated list of `'name' => expression` pairs; commas inside quoted strings or brackets belong to the expression, and a trailing comma is allowed.

It also supports escaped interpolation, Blade comments, `@@`, escaped echoes (`@{{ ... }}`), `@verbatim` / `@endverbatim`, `@if` / `@elseif` / `@else`, `@unless` / `@endunless`, `@switch` / `@case` / `@default` / `@endswitch`, `@isset` / `@endisset`, standalone `@empty` / `@endempty`, conditional attributes (`@checked`, `@selected`, `@disabled`, `@readonly`, `@required`), `@class` and `@style`, `@foreach`, loop `@break` / `@continue`, `@forelse` / `@empty`, `@include`, `@includeIf`, `@includeWhen`, `@includeUnless`, `@includeFirst`, `@each`, `@extends`, `@section` / `@endsection` / `@stop` / `@show` / `@append` / `@overwrite`, `@yield`, `@parent`, `@hasSection` / `@sectionMissing`, `@csrf`, `@method`, `@error` / `@enderror`, `@fragment` / `@endfragment`, `@push` / `@endpush`, `@prepend` / `@endprepend`, `@pushOnce` / `@prependOnce` and their closers, `@stack`, and `@once` / `@endonce`. Includes inherit their caller’s scope. View names are quoted literals. An optional data object such as `@include('card', {'title': page.title})` adds names to that scope for the included view only; its keys are quoted literals and its values are expressions evaluated in the caller’s scope before any key is bound, as in Blade. `@includeIf` skips a missing view, `@includeWhen(condition, ...)` and `@includeUnless(condition, ...)` include on a condition, `@includeFirst(['a', 'b'])` takes the first view that exists and fails with a clear error if none does, and `@each('row', items, 'item', 'empty')` renders a view per element of a sequence or map with `item` and `key` bound, then the empty view or, for `'raw|text'`, that text unescaped. Conditions and data are not evaluated, and views not opened, in a branch that does not run. Unlike Blade, `@each` shares the caller’s scope rather than starting an empty one. Sections follow Blade: `@yield('name', default)` prints the section or the escaped default; `@section('name', content)` is the inline form; `@parent` marks where the layout's version goes, and a marker nothing resolves prints nothing; `@append` and `@overwrite` act on what an earlier definition left; `@hasSection` ignores whitespace-only sections. Parent markers carry a per-render token, so view data cannot forge one. `@else` and `@elseif` also work inside `@isset`, `@empty(...)` and `@unless`. Layouts and includes search roots in order; Laravel resolves them through its view finder. Section names must be identifiers. The supported expression contract is described below. Function calls, filters, raw backend control tags, raw output (`{!! !!}`), and whitespace-control markers (`{{-`, `-}}`) are rejected with a syntax error that names the line and column; a spaced minus such as `{{ -x }}` is ordinary arithmetic. Top-level data keys beginning with `__sword_` are reserved and dropped before rendering, except `__sword_csrf`, which supplies the `@csrf` token when rendering without Laravel. `<x-` and `</x-` start a component tag only when followed by a letter, so text such as `a<x-1` in inline scripts stays literal. Template whitespace is retained except that a newline immediately following a directive or component tag is consumed, as in the covered Blade fixtures. Sword maps backend failures to the original template and reports nested call sites when available. Parser syntax errors include the original line and column. Only trusted template authors should supply templates while the expression contract and parser are still under development.

## Conditional attributes, classes and styles

`@checked(cond)`, `@selected(cond)`, `@disabled(cond)`, `@readonly(cond)` and `@required(cond)` output their attribute name when the Sword condition is truthy. `@class([...])` and `@style([...])` render a whole attribute from a list of quoted literals, each optionally followed by `=> condition`; an item is kept when it has no condition or its condition is truthy. Values are HTML-escaped, a style that does not end in `;` gets one, and styles are separated by a space. An empty list renders `class=""`. Conditions use the expression contract; function calls are rejected. Literals must not contain backslashes. Without an argument list these names are ordinary text, so `me@required.dev` is unchanged. The Blade reference suite covers `@class` and `@style` for the unescaped cases; Sword's escaping of special characters in literals is covered by Sword-only tests.

## Switch

```html
@switch(order.status)
    @case('new')
    @case('pending')
        Waiting
        @break
    @case('shipped')
        On its way
        @break
    @default
        Unknown
@endswitch
```

As in Blade, a matching case runs and execution falls through into the following cases until `@break`; `@break(condition)` leaves the switch only when the condition is truthy. The subject is evaluated once and each `@case` is compared with Sword's `==`, so `1` does not match `"1"`; a missing value is an error. `@default` runs when reached, so it must be the last case. Only whitespace may appear between `@switch(...)` and the first `@case`, and that whitespace is not rendered. `@case`, `@default` and a switch-level `@break` must be directly inside the switch, not inside another directive; a `@break` inside a `@foreach` within a case ends that loop. `@continue` inside a switch continues the enclosing loop, whereas PHP and Blade treat `continue` in a switch as `break`; it is an error outside a loop. Without an argument list `@switch` and `@case` are text, and `@default` or `@endswitch` glued to a word and followed by an identifier character or dot (`me@default.org`) stay text.

## Configuration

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

## Typed components

A component can have its props declared as a Rust struct that serde fills from the tag, so a missing, misspelled or mistyped prop is an error at the tag instead of a blank in the output:

```rust
use rust_avel_sword::{Component, ComponentError, Html, Sword};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind { Info, Warning }

#[derive(Deserialize, Serialize)]
struct Alert {
    kind: Kind,                // required
    #[serde(default)]
    dismissible: bool,
    #[serde(default)]
    label: String,
    message: Option<Html>,     // trusted markup, printed unescaped
}

impl Component for Alert {
    fn prepare(mut self) -> Result<Self, ComponentError> {
        if self.label.is_empty() {
            self.label = format!("{:?} alert", self.kind);
        }
        Ok(self)
    }
}

let sword = Sword::new(config).with_component::<Alert>("alert")?;
```

`components/alert.sword.html` stays an ordinary template and reads each field as a variable; `<x-alert kind="warning" :dismissible="true" class="mt-4">…</x-alert>` fills the struct. A component with no registration is the anonymous component it always was.

- **Registration** happens while building the engine, returns a typed `ComponentError` (invalid or duplicate name, a type that is not a struct with named fields, `#[serde(flatten)]`, a field that cannot be a variable such as `slot`), and starts a fresh cache. Field names come from serde's own field list, so renames and defaults are honoured; use snake_case field names, because an attribute `kind-label` is matched as `kind_label`.
- **Input**: literal attributes are strings and `:name="expr"` keeps its type, with no coercion, so `size="3"` for a `u32` is an error that tells you to write `:size="3"`. Serde's message can quote the value, so keep it out of logs; Sword's own tracing records only the error kind.
- **Unknown attributes** are not passed to the struct; they become the `attributes` bag, as for anonymous components. Set `const STRICT_ATTRIBUTES: bool = true;` in the `Component` impl to make them a syntax error naming the attribute.
- **`prepare(self)`** runs after deserialization and may fill or reject values. It is synchronous and must not block.
- **`Html`** marks a field as trusted markup. A plain `String` is always escaped. Data cannot pose as trusted markup: the marker is a per-process random key.
- **`@props` is rejected** in a typed component's template; the struct is the single source of truth. `@aware` is unchanged and sees the attributes passed to the tag. Slots stay untyped template variables.
- **Dynamic components**: `<x-dynamic-component component="alert">` with a literal name is typed; a runtime name (`:component="name"`) that resolves to a typed component is an error, because the field list must be known when the template is translated.
- **Errors** read like other render errors, located at the tag: `page:12: <x-alert>: missing field `kind``.
- With the `laravel` feature, `SwordServiceProvider::new().component::<Alert>("alert")?` registers the same components. Each provider now owns its cache (128 entries by default, `with_cache_capacity` to change it, `cache_stats()` to read it), so applications in one process share nothing. The old process-wide `laravel::cache_stats()` function is gone.

Request data does not reach a component, so it cannot read the session or database; pass what it needs as props.

## Authentication and authorization

`@auth`, `@guest`, `@can`, `@cannot` and `@canany`, with `@elseauth`, `@elseguest`, `@elsecan`, `@elsecannot`, `@elsecanany` and the matching `@end...` closers, follow Blade's shapes:

```html
@auth('admin') Welcome back @elseauth Hello @else <a href="/login">Log in</a> @endauth
@can('update-post', post.id) <a href="/edit">Edit</a> @endcan
@canany(['edit', 'delete'], post.id) Manage @endcanany
```

Sword runs no policies. In laravel-rust 0.1.0 and 0.1.4 a view engine receives no user, guard or gate, and policy checks are asynchronous typed calls, so they cannot run inside a template. Make the decisions in the handler with the application's own authorization and record the answers in an `AuthContext`, passed as the view data `auth`:

```rust
let auth = AuthContext::authenticated()
    .guard("admin", false)
    .ability("create-post", true)
    .ability_for("update-post", post.id, post.user_id == user.id);
view("posts.show", data! { post => post, auth => auth })
```

- `@auth` and `@guest` read the default guard, or the quoted guard name (`@auth('admin')`, recorded with `guard`).
- `@can('ability')` reads a result recorded with `ability`; `@can('ability', subject)` reads one recorded with `ability_for`. The subject is a string or an integer, usually a record id; any other value is an error. Only one ability and one subject are accepted, and `@canany` takes a list of abilities and the same optional subject.
- Anything the template asks about that was not recorded, a missing `auth`, or a value that is not an `AuthContext` is a render error that names what is missing. It is never treated as allowed or denied, so a forgotten check cannot open or close a section silently. For `@canany`, every listed ability must be recorded.
- `auth` is an ordinary view data name; do not use it for anything else in views that use these directives. `@else` and `@elseif` can follow any of these openers, and each opener must end with its own closer.
- Authorization stays enforced in the handler. These directives only choose markup; a hidden link is not access control.

## Environment, session and context

`@env`, `@production`, `@session` and `@context` read values only the host application knows.

```html
@production <script src="/analytics.js"></script> @endproduction
@env('local', 'review-*') <div class="debug-bar"></div> @else <!-- live --> @endenv
@session('status') <p class="flash">{{ value }}</p> @endsession
@context('trace') <meta name="trace" content="{{ value }}"> @endcontext
```

- `@env` takes names, lists of names, or several arguments, and `*` matches any run of characters, as in Laravel's `environment()`. `@production` is `@env('production')`. Both accept `@else` and `@elseif`. Standalone, the environment is `Config::environment()`, set with `ConfigBuilder::environment`, read from `SWORD_ENVIRONMENT` by `Config::from_env()`, and `production` by default; a name is 1 to 64 letters, digits, `_`, `-` or `.`. With the `laravel` feature the application's `APP_ENV` is used and the setting is ignored.
- `@session('key')` and `@context('key')` run their body only when the key exists and is not null, with `value` bound to it (escaped when printed). Nested blocks restore the outer `value` afterwards, so a template's own variable named `value` is hidden inside them, as in Blade. `@else` is not supported inside them.
- `@vite('resources/js/app.js')`, `@vite([...])` and `@viteReactRefresh` print the framework's asset tags as trusted markup: from the Vite dev server while `public/hot` exists (with the framework's reload script in debug mode), otherwise from `public/build/manifest.json`. The framework's helper takes only entries, so Blade's build-directory argument is a syntax error, and there is no standalone Vite integration (a render error).

Session and context work only with the Laravel adapter, which reads the request's session and the framework context. A route outside the `web` group has no session, which is a render error that says so. The standalone engine has neither, and `@session` or `@context` there is a render error; pass flash data as view data instead. The key is read at render time and any session key can be read, so only trusted template authors should write these directives.

## Dumping a value while developing

`@dump(value, ['field', ...])` prints a value in an escaped `<pre class="sword-dump">` so a template can be debugged without leaving the page. It is development tooling with several independent switches, all of which must be on:

- the `dump` Cargo feature, which is off by default and compiles the collector out of normal builds;
- `Config::builder().dump(true)` (or `SWORD_DUMP=1` with `Config::from_env()`, or `SwordServiceProvider::new().dump(true)` under Laravel);
- an environment of `local` or `testing`.

Otherwise `@dump(...)` renders nothing and its argument is not evaluated, so a forgotten `@dump(user.password)` in a production build neither shows nor reads the value. Enabling the feature through feature unification therefore changes nothing at runtime.

Redaction is by allowlist, at capture. Scalars and sequences show as they are; a map shows only the fields named in the second argument, applied at every depth, and the rest are counted as `… N fields not listed`, never named or shown:

```html
@dump(user, ['id', 'name'])
```

Output is bounded: six levels, 50 entries per list or map, 200 characters per string and 8 KiB in all. Values are never logged. `@dd` is a syntax error, because stopping a render halfway has no useful meaning with sections, fragments and stacks. For anything else use Rust debugging or `tracing`.

## Tracing

Sword emits `tracing` spans and events at `DEBUG` level and never initializes a subscriber; the host owns filtering and export. Every render opens a `sword.render` span with `view` (the logical template name) and `source` (`string`, `file`, or `laravel`). Events inside it carry only these fields:

| Event message | Fields |
| --- | --- |
| `sword render finished` | `bytes`, `elapsed_us` |
| `sword render failed` | `error` (`invalid_name`, `not_found`, `io`, `syntax`, `render`, `cycle`, `dependency_depth`, or `data`), `elapsed_us` |
| `sword cache` | `view`, `cache` (`translation` or `root`), `hit` |
| `sword dependency lookup` | `view`, `found` |

Sword records no render data, template text, file paths, or error messages, and tests check that secrets in data and templates never reach any field.

## Async use

`Sword::render` and `render_source` read files and render on the calling thread. From async code, run them on a blocking thread. `Sword` is `Clone + Send + Sync` and clones share one cache, so move a clone into the task:

```rust
let sword = sword.clone();
let html = tokio::task::spawn_blocking(move || sword.render("orders.index", &data)).await??;
```

Request-scoped state does not follow into the blocking task; pass what the view needs in `data`.

## In-memory template cache

Each `Sword` instance has a 128-entry least-recently-used cache shared by its clones. Configure the entry bound or disable the cache with zero:

```rust
use rust_avel_sword::{Config, Sword};
let sword = Sword::new(Config::default()).with_cache_capacity(64);
let stats = sword.cache_stats();
assert_eq!(stats.capacity, 64);
```

The Laravel adapter shares a process-local 128-entry cache across every application in the process (entries are keyed by name, resolved path, and full source, so applications never see each other's templates, but they do share the capacity), exposed for inspection by `rust_avel_sword::laravel::cache_stats()`. The limit counts templates, not bytes; application template sizes remain relevant to memory use. Entries are keyed by logical name and resolved path, with the entire source compared for freshness. `render_source` uses its supplied name and source. Root resolution and all visited files are read on every render, in development and production, so an edit or lookup-precedence change is observed on the next render even when timestamps or lengths do not change. Untaken dependencies are not opened. Failed parses and compilations are not cached.

A warm root avoids Sword parsing and MiniJinja compilation; a warm include, layout, or component avoids Sword parsing and translation. MiniJinja still compiles dependencies for each render because its public environment loader caches them inside a render-specific environment. This keeps lazy lookup and the request-local callbacks independent. Request data, rendered slots, section contents, stacks, and once markers are never stored in the cache. No artifacts persist to disk, and the cache does not prevent in-flight renders from temporarily retaining evicted artifacts.

A reproducible local benchmark uses `cargo run --release --example cache_bench -- /path/to/showcase/resources/views`. It renders the showcase page with the data in that example, averages 30 newly constructed renderers for cold results, then 200 renders on one warmed renderer. On the development Mac, before caching the means were 0.889 ms cold and 0.590 ms repeated; after caching they were 0.678 ms and 0.226 ms. These are single local runs with filesystem and OS caches in effect, not a production throughput guarantee.

## Stacks and once

```html
{{-- Component, rendered as many times as needed --}}
@once
    @push('scripts')
        <script src="/widget.js"></script>
    @endpush
@endonce

{{-- Layout, after its content --}}
@stack('scripts')
```

Stack names are quoted literal identifiers (letters, digits, `_`, and `-`). A push captures its rendered body, including escaped interpolation; `@stack` outputs the captured HTML without escaping it again, or nothing for an empty stack. A stack shows the pushes completed when it is reached and can be rendered multiple times. Untaken branches perform no push and load no dependencies. In inherited layouts, child sections are captured before the parent renders, so a stack in the parent can see those pushes even if it appears before the section. Following the covered Blade behavior, pushes are grouped by active view-render depth in the order each depth first contributes; pushes at the same depth retain their execution order. A component's push can therefore appear after a later push from its caller.

Each `@once` block is identified by its template and source position: repeated visits to the same block run it once per render, while separate blocks remain independent. Stacks, sections and once markers are isolated between consecutive and concurrent renders. `@once('key')` uses an explicit quoted key that is shared by every template in the render, and `@pushOnce('stack')`, `@pushOnce('stack', 'key')`, `@prependOnce` and their closers do the same around a push or prepend. A skipped once block evaluates nothing. `@prepend('stack')` / `@endprepend` adds content that prints newest first, before pushed content, and `@stack('stack', 'default')` prints a quoted literal default, raw, when nothing was pushed or prepended. Keys must be literals, not expressions. Blade and Sword expressions and whitespace retain the differences documented elsewhere in this README.

## Fragments

```html
<ul id="results">
    @fragment('results')
        @foreach(users as user)<li>{{ user.name }}</li>@endforeach
    @endfragment
</ul>
```

`@fragment('name')` ... `@endfragment` prints its body where it stands and also records it. Names are quoted literals (letters, digits, `_`, `-`) and fragments may nest. Ask for one fragment with `sword.render_fragment("users.index", "results", &data)` or `render_source_fragment`, or, through Laravel Rust, `view("users.index", data).fragment("results")` or `fragment_if(partial, "results")`.

The whole template still renders, as in Blade, so layouts, sections and stacks take effect and an error anywhere on the page fails the request; only the recorded fragment is returned. If a name is rendered more than once, for example in a loop, the last capture is returned. A name that never rendered, such as one in a branch that did not run, is `Error::FragmentNotFound` (a template error through Laravel). `Error` gained that variant, so exhaustive matches on it need a new arm.

## Validation bags and loops

`@error('email')` reads the first message from the default `errors` map; `@error('email', 'login')` reads `form_errors.login.email`. `@error('email', 'default')` selects the default bag. Both arguments must be quoted literal names. Inside the block `message` is the first message and interpolation escapes it. A missing bag, field, or empty message list skips the block.

Laravel Rust 0.1.0 exposes named forms through `InvalidInput::for_form` and `form_errors`. Flashed errors from `Redirect::with_errors` are available to normal `view()` rendering. `View::with_errors` replaces the view's `form_errors` map on each call, so calling it repeatedly does not combine named bags; use the flashed session or supply the complete `form_errors` map explicitly. Standalone data uses the same maps, for example `{"errors":{"email":["Required"]},"form_errors":{"login":{"email":["Invalid"]}}}`.

In `@foreach` and `@forelse` bodies, `loop` has Blade's `$loop` fields: `loop.index` (zero-based), `loop.iteration` (one-based), `loop.remaining`, `loop.count`, `loop.first`, `loop.last`, `loop.even`, `loop.odd`, `loop.depth` (one-based) and `loop.parent`, the enclosing loop's own `loop` (`none` at the top level, so `loop.parent.index` there is an error). Nested loops have their own metadata and restore the outer loop after completion, and `loop.depth` counts loops in views reached by `@include` too. In an `@empty` branch, `loop` refers to the enclosing loop, if any; without an enclosing loop a missing `loop` produces the usual strict missing-value error. Outside any loop, `loop` is ordinary view data and its fields are read unchanged. These dot-access fields are supported; other loop properties and bracket-based lookup of these names are outside the contract. Blade calls the same values `$loop->index` and so on; Sword's boolean interpolation uses its documented expression formatting.

### Ranges

`@foreach`, `@forelse` and the items of `@each` accept an integer range in place of a collection, written as in Rust: `@foreach(0..5 as i)` runs for 0 to 4 and `@foreach(1..=5 as i)` for 1 to 5. Each end is an ordinary expression, so `@foreach(1..count - 1 as i)` works, and a bound may be negative. A range whose start is not below its end is empty, so `@forelse(0..n as i)` reaches `@empty` when `n` is 0. Loop metadata, `@break` and `@continue` behave as for any sequence. Both ends are required (`..5` and `0..` are syntax errors, as are `...` and a second `..`) and must be integers; MiniJinja refuses ranges of more than 100,000 elements, which bounds a runaway value. Dots inside quotes or brackets, and `a.b` access, are not ranges. There is no `@for` or `@while`: a range covers counted loops, and an unbounded `@while` has no termination guarantee.

`<x-dynamic-component :component="name" ...>` renders the component whose name is computed at render time. The name must be a string of identifiers joined by dots and is always looked up as `components.<name>`, so view data can choose a component but never another view or a path; a bad name is an error and an unknown one is `Error::NotFound`. The `component` attribute is consumed by the tag; every other attribute, slot and `@aware` chain behaves as for a static component. Validate names that come from user input against your own list.

`@aware(['color' => 'gray', 'size'])` in a component reads those props from the nearest enclosing component that received them, falling back to the default or to `none`. Keys are Sword prop names, so `show-all="x"` is `'show_all'`.

## Template diagnostics

Sword carries source spans through translation. For a broken nested view, a standalone error can look like:

```text
orders.row:2: undefined value (column 7)
  source: resources/views/orders/row.sword.html:2:7
  called from resources/views/orders/index.sword.html:5:1
```

The `Error::Render` fields retain the logical template name and original line. The message includes the original file path when the view was loaded from a root, an exact column when it can be mapped reliably, and include, layout, component, or caller-slot context when available. `render_source` uses the supplied name because it has no file path. Laravel's `TemplateError` exposes the failing file and line; any column and call sites are in its message.

Copied expressions and supported translated constructs have source-span mappings. An error in generated code without a reliable exact mapping is attributed to its original directive or tag without an invented column; that location can be approximate within a multiline construct. If the backend supplies no mappable location, Sword returns `Error::RenderUnlocated` rather than guessing a line. Caller traces depend on the information available at the failure. Source mappings are per render and contain template source, not request data.

## Expression contract

These rules apply to escaped `{{ expression }}` interpolation, `@if` / `@elseif` conditions, and bound component props such as `:total="order.total"`. They operate on serializable JSON-like values. Identifiers and dot or bracket lookup are supported; `none`, `true`, and `false` are literals. For example:

```html
@if(order.total)<p>{{ order.customer.name }}</p>@endif
<x-order-row :order="order" />
```

| Operation | Sword behavior | Blade/PHP relationship |
| --- | --- | --- |
| Truthiness | `false`, null, numeric zero, an empty string, an empty array, and an empty object are false. `"0"` and all other nonempty strings are true; nonempty arrays and objects are true. | The common scalar and array cases match. PHP treats `"0"` as false and an empty object as true. |
| Missing and null | An evaluated missing variable, field, or index produces `Error::Render` in these contexts. An explicit null is a value: it is false and equals `none`. Accessing a field on null is an error. A bound prop is checked even if its component never uses it. | Sword's strict missing-value errors deliberately differ from PHP warning/coercion behavior. |
| Defined test | `x is defined` is false for a missing `x`; `obj.field is defined` is false for a missing field when `obj` exists, and true for an explicit null field. Accessing a field on a missing base still errors. | Sword syntax; this is not PHP syntax. |
| Equality | `==` and `!=` compare null only equal to null; arrays and objects compare structurally within their own types. Numbers compare numerically, with `false == 0` and `true == 1`; strings do not coerce to numbers. | PHP's loose equality performs additional coercions: for example, `1 == "1"` and `null == false` are true in PHP and false in Sword. |
| Ordering | `<`, `<=`, `>`, and `>=` compare numbers numerically and strings lexicographically. | Matches the covered same-type Blade comparisons. Mixed-type ordering is outside this contract. |
| Boolean operators | `not` returns a boolean. `and` and `or` short-circuit left to right and return the selected operand, rather than forcing a boolean: `"0" or "fallback"` returns `"0"`. The skipped operand is not evaluated. | Short-circuiting matches PHP; operand-returning `and` / `or` results and spelling differ from PHP's boolean operators. |
| Interpolation | Strings are HTML-escaped. Null formats as `None`, and booleans as `True` or `False`. | Null and boolean text differs from Blade/PHP, which renders null and false as empty strings and true as `1`. |

For example, `false and missing.field` succeeds without looking up `missing`; `true and missing.field` returns `Error::Render`. Null is not missing: `{{ order.note }}` renders `None` when the supplied field is null, but errors if the field is absent. In a bound prop, the error occurs when the prop is evaluated, including when the component ignores it.

Other currently accepted expressions—including arithmetic, `in`, tests other than `is defined`, mixed-type ordering, and values formatted as arrays or objects—remain dependent on the private MiniJinja backend and are outside the supported contract. Expressions in other directive positions, including loop iterables, prop defaults, and attribute defaults, are also not yet covered by this contract. These restrictions do not execute PHP.

With the optional `laravel` feature, `rust_avel_sword::laravel::SwordServiceProvider` registers the `sword.html` extension through `Engine`, the view-engine API that Laravel Rust documents for other template languages. Laravel tries the most recently registered extension first, so this provider gives Sword precedence over an existing `.html` engine when registered later. A Laravel bootstrap fixture verifies mixed views, precedence, and session-backed CSRF fields. Markup attached with `View::with_html` is displayed unescaped, and every other value is still escaped. `View::fragment` and `fragment_if` render one `@fragment` block (see below); plain-text rendering returns a template error. A template without a session cannot render `@csrf`, and says so.

**Compatibility.** The standalone crate declares Rust 1.95 as its minimum (`rust-version`); the whole suite passes on 1.95 and on the current stable release. The `laravel` feature needs Rust 1.99, which Laravel Rust itself requires. The adapter accepts Laravel Rust `>=0.1.0, <0.1.5`; its tests pass against 0.1.0, which this workspace locks, and against 0.1.4. The `Engine` and `Template` API that the adapter uses is identical in both. Releases 0.1.1 to 0.1.3 are not tested.

The Blade reference suite uses Laravel PHP **12.75.0** (`laravel/framework`), pinned with its transitive dependencies in `tests/fixtures/blade/composer.lock`. It compares exact bytes for a page with a layout, a component, default and named slots, and escaping; focused fixtures cover caller/component slot scope, prop defaults and bound overrides, attribute and class merge order, sections, an include in an untaken branch, expression truthiness, comparison, short-circuiting, named validation bags, nested loop metadata including empty branches, and stack/once behavior across nested layouts and components. Separate reference cases demonstrate the documented `"0"`, empty-object, and mixed-equality differences. The Blade templates use PHP expressions and the Sword templates use the corresponding Sword expressions. The checked-in HTML is generated by Blade, never by Sword; normal Rust tests do not require PHP.

To regenerate the reference HTML from the package directory, install PHP 8.4.1 or newer with the extensions required by the lock file, and Composer, then run:

```sh
cd tests/fixtures/blade
composer install --no-interaction --prefer-dist
php render.php
```

The generator clears its local compiled-view cache before rendering. Review the resulting changes to `expected/*.html`; run `cargo test --test blade_compat` from the package directory to compare them. The Composer installation is only a local reference-fixture dependency.

Parity is claimed only for these fixture cases. Blade's full component and attribute semantics, other loop metadata, coverage beyond this expression contract, and exact mappings for every generated construct remain unfinished. MiniJinja implements the contract today, and the conformance tests must pass if the backend changes. Blade's PHP expression syntax and arbitrary PHP execution are outside Sword's language. See [SPEC.md](SPEC.md) for the full target.
