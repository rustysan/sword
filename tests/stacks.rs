use rust_avel_sword::{Config, Error, Sword};
use serde_json::json;
use std::path::PathBuf;

fn engine() -> Sword {
    Sword::new(
        Config::builder()
            .roots(vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blade/sword"),
            ])
            .build()
            .unwrap(),
    )
}

#[test]
fn once_blocks_are_independent_and_reset_between_renders() {
    let template = "@foreach(items as item)@once<A>{{ item }}</A>@endonce @once<B>{{ item }}</B>@endonce @endforeach";
    let expected = "<A>&lt;x&gt;</A> <B>&lt;x&gt;</B>   ";
    let engine = Sword::default();
    for _ in 0..2 {
        assert_eq!(
            engine
                .render_source("once", template, &json!({"items":["<x>","other"]}))
                .unwrap(),
            expected
        );
    }
}

#[test]
fn concurrent_renders_have_isolated_stacks_and_once_markers() {
    let shared = std::sync::Arc::new(engine());
    let threads: Vec<_> = (0..12)
        .map(|i| {
            let engine = std::sync::Arc::clone(&shared);
            std::thread::spawn(move || {
                let data = json!({"name":format!("request-{i}"),"show":false});
                let output = engine.render("stacks-page", &data).unwrap();
                assert_eq!(output.matches(&format!("before:request-{i}")).count(), 2);
                assert_eq!(output.matches("widget:one").count(), 2);
                assert!(!output.contains("widget:two"));
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

#[test]
fn push_is_lazy_and_errors_preserve_original_location() {
    let source = "@if(show)@push('scripts')@include('missing')@endpush@endif@stack('scripts')";
    assert_eq!(
        Sword::default()
            .render_source("lazy", source, &json!({"show":false}))
            .unwrap(),
        ""
    );
    assert!(matches!(
        Sword::default().render_source("lazy", source, &json!({"show":true})),
        Err(Error::NotFound(_))
    ));
    let error = Sword::default()
        .render_source(
            "broken",
            "@push('scripts')\n{{ user.missing }}\n@endpush",
            &json!({"user":{}}),
        )
        .unwrap_err();
    assert!(error.to_string().contains("broken:2:"), "{error}");
}

#[test]
fn unmatched_directives_are_typed_syntax_errors() {
    for source in [
        "@once(\"key\")x@endonce",
        "@endonce",
        "@endpush",
        "@once text",
        "@push('x') text",
        "@push('x')@endonce",
    ] {
        assert!(
            matches!(
                Sword::default().render_source("syntax", source, &json!({})),
                Err(Error::Syntax { .. })
            ),
            "{source}"
        );
    }
}

#[test]
fn same_position_in_different_templates_is_independent() {
    let source = "@include('once-a')@include('once-b')@include('once-a')@include('once-b')";
    assert_eq!(
        engine().render_source("page", source, &json!({})).unwrap(),
        "<b>A</b><b>B</b>"
    );
}

#[test]
fn cycle_detection_is_kept_inside_push_blocks() {
    let error = engine()
        .render_source("page", "@push('s')@include('page')@endpush", &json!({}))
        .unwrap_err();
    assert!(matches!(error, Error::Cycle(_)), "{error}");
}

#[test]
fn nested_push_error_reports_dependency_and_call_site() {
    let error = engine()
        .render_source("page", "\n@include('push-broken')", &json!({"user":{}}))
        .unwrap_err();
    let text = error.to_string();
    assert!(text.contains("push-broken:2:"), "{text}");
    assert!(text.contains("called from page:2:1"), "{text}");
}
