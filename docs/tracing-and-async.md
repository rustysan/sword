---
title: Tracing and async use
weight: 10
---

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

```rust,ignore
let sword = sword.clone();
let html = tokio::task::spawn_blocking(move || sword.render("orders.index", &data)).await??;
```

Request-scoped state does not follow into the blocking task; pass what the view needs in `data`.
