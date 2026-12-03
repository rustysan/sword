//! Tests for cache.
use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Views(PathBuf);
impl Views {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "sword-cache-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(format!("{name}.sword.html"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn sword(&self) -> Sword {
        Sword::new(
            Config::builder()
                .roots(vec![self.0.clone()])
                .build()
                .unwrap(),
        )
    }
}
impl Drop for Views {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn warm_renders_reuse_root_compilation_and_dependency_translation() {
    let views = Views::new();
    views.write("page", "@include('part')");
    views.write("part", "Hi {{ name }}");
    let sword = views.sword();
    assert_eq!(
        sword.render("page", &json!({"name":"Ada"})).unwrap(),
        "Hi Ada"
    );
    let cold = sword.cache_stats();
    assert_eq!(
        (cold.entries, cold.translations, cold.root_compilations),
        (2, 2, 1)
    );
    assert_eq!(
        sword.render("page", &json!({"name":"Sam"})).unwrap(),
        "Hi Sam"
    );
    let warm = sword.cache_stats();
    assert_eq!(warm.root_compilations, 1);
    assert_eq!(warm.translations, 2);
    assert_eq!(warm.compiled_root_hits, 1);
    assert_eq!(warm.translation_hits, 2);
}

#[test]
fn edited_nested_source_invalidates_output_and_diagnostics() {
    let views = Views::new();
    views.write("page", "@include('part')");
    views.write("part", "old");
    let sword = views.sword();
    assert_eq!(sword.render("page", &json!({})).unwrap(), "old");
    views.write("part", "new");
    assert_eq!(sword.render("page", &json!({})).unwrap(), "new");
    views.write("part", "line one\n{{ missing }}");
    let error = sword.render("page", &json!({})).unwrap_err().to_string();
    assert!(error.contains("part:2:"), "{error}");
    assert!(error.contains("part.sword.html:2:"), "{error}");
    views.write("page", "changed");
    assert_eq!(sword.render("page", &json!({})).unwrap(), "changed");
}

#[test]
fn bounds_eviction_and_disabled_cache_are_observable() {
    let views = Views::new();
    for i in 0..5 {
        views.write(&format!("page{i}"), &format!("page{i}"));
    }
    let sword = views.sword().with_cache_capacity(2);
    for i in 0..5 {
        sword.render(&format!("page{i}"), &json!({})).unwrap();
        assert!(sword.cache_stats().entries <= 2);
    }
    assert_eq!(sword.cache_stats().entries, 2);
    sword.render("page0", &json!({})).unwrap();
    assert_eq!(sword.cache_stats().root_compilations, 6);
    let disabled = views.sword().with_cache_capacity(0);
    for _ in 0..2 {
        disabled.render("page0", &json!({})).unwrap();
    }
    assert_eq!(
        (
            disabled.cache_stats().entries,
            disabled.cache_stats().root_compilations
        ),
        (0, 2)
    );
}

#[test]
fn branch_lookup_remains_lazy_after_a_warm_render() {
    let views = Views::new();
    views.write("page", "@if(show)@include('missing')@endif");
    let sword = views.sword();
    for _ in 0..2 {
        assert_eq!(sword.render("page", &json!({"show":false})).unwrap(), "");
    }
    assert!(matches!(
        sword.render("page", &json!({"show":true})),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn concurrent_cache_hits_do_not_share_request_state() {
    let views = Views::new();
    views.write(
        "page",
        "@once@push('s'){{ name }}@endpush@endonce@stack('s')",
    );
    let sword = std::sync::Arc::new(views.sword());
    sword.render("page", &json!({"name":"warm"})).unwrap();
    let handles: Vec<_> = (0..16)
        .map(|i| {
            let sword = sword.clone();
            std::thread::spawn(move || {
                for _ in 0..10 {
                    assert_eq!(
                        sword
                            .render("page", &json!({"name":format!("user-{i}")}))
                            .unwrap(),
                        format!("user-{i}")
                    );
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    assert!(sword.cache_stats().compiled_root_hits >= 160);
}

#[test]
fn edited_layout_and_component_are_reloaded() {
    let views = Views::new();
    views.write(
        "page",
        "@extends('layout')@section('body')<x-card />@endsection",
    );
    views.write("layout", "<main>@yield('body')</main>");
    views.write("components/card", "<b>old</b>");
    let sword = views.sword();
    assert_eq!(
        sword.render("page", &json!({})).unwrap(),
        "<main><b>old</b></main>"
    );
    views.write("components/card", "<b>new</b>");
    views.write("layout", "<article>@yield('body')</article>");
    assert_eq!(
        sword.render("page", &json!({})).unwrap(),
        "<article><b>new</b></article>"
    );
}

#[test]
fn lookup_precedence_changes_invalidate_cached_identity() {
    let high = Views::new();
    let low = Views::new();
    low.write("page", "low");
    let sword = Sword::new(
        Config::builder()
            .roots(vec![high.0.clone(), low.0.clone()])
            .build()
            .unwrap(),
    );
    assert_eq!(sword.render("page", &json!({})).unwrap(), "low");
    high.write("page", "high");
    assert_eq!(sword.render("page", &json!({})).unwrap(), "high");
    std::fs::remove_file(high.0.join("page.sword.html")).unwrap();
    assert_eq!(sword.render("page", &json!({})).unwrap(), "low");
}
