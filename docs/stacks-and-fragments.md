---
title: Stacks, once and fragments
weight: 12
---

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
