---
title: Validation bags and loops
weight: 13
---

`@error('email')` reads the first message from the default `errors` map; `@error('email', 'login')` reads `form_errors.login.email`. `@error('email', 'default')` selects the default bag. Both arguments must be quoted literal names. Inside the block `message` is the first message and interpolation escapes it. A missing bag, field, or empty message list skips the block.

Laravel Rust 0.1.0 exposes named forms through `InvalidInput::for_form` and `form_errors`. Flashed errors from `Redirect::with_errors` are available to normal `view()` rendering. `View::with_errors` replaces the view's `form_errors` map on each call, so calling it repeatedly does not combine named bags; use the flashed session or supply the complete `form_errors` map explicitly. Standalone data uses the same maps, for example `{"errors":{"email":["Required"]},"form_errors":{"login":{"email":["Invalid"]}}}`.

In `@foreach` and `@forelse` bodies, `loop` has Blade's `$loop` fields: `loop.index` (zero-based), `loop.iteration` (one-based), `loop.remaining`, `loop.count`, `loop.first`, `loop.last`, `loop.even`, `loop.odd`, `loop.depth` (one-based) and `loop.parent`, the enclosing loop's own `loop` (`none` at the top level, so `loop.parent.index` there is an error). Nested loops have their own metadata and restore the outer loop after completion, and `loop.depth` counts loops in views reached by `@include` too. In an `@empty` branch, `loop` refers to the enclosing loop, if any; without an enclosing loop a missing `loop` produces the usual strict missing-value error. Outside any loop, `loop` is ordinary view data and its fields are read unchanged. These dot-access fields are supported; other loop properties and bracket-based lookup of these names are outside the contract. Blade calls the same values `$loop->index` and so on; Sword's boolean interpolation uses its documented expression formatting.

### Ranges

`@foreach`, `@forelse` and the items of `@each` accept an integer range in place of a collection, written as in Rust: `@foreach(0..5 as i)` runs for 0 to 4 and `@foreach(1..=5 as i)` for 1 to 5. Each end is an ordinary expression, so `@foreach(1..count - 1 as i)` works, and a bound may be negative. A range whose start is not below its end is empty, so `@forelse(0..n as i)` reaches `@empty` when `n` is 0. Loop metadata, `@break` and `@continue` behave as for any sequence. Both ends are required (`..5` and `0..` are syntax errors, as are `...` and a second `..`) and must be integers; MiniJinja refuses ranges of more than 100,000 elements, which bounds a runaway value. Dots inside quotes or brackets, and `a.b` access, are not ranges. There is no `@for` or `@while`: a range covers counted loops, and an unbounded `@while` has no termination guarantee.

`<x-dynamic-component :component="name" ...>` renders the component whose name is computed at render time. The name must be a string of identifiers joined by dots and is always looked up as `components.<name>`, so view data can choose a component but never another view or a path; a bad name is an error and an unknown one is `Error::NotFound`. The `component` attribute is consumed by the tag; every other attribute, slot and `@aware` chain behaves as for a static component. Validate names that come from user input against your own list.

`@aware(['color' => 'gray', 'size'])` in a component reads those props from the nearest enclosing component that received them, falling back to the default or to `none`. Keys are Sword prop names, so `show-all="x"` is `'show_all'`.
