//! Tests for fragments.
use rust_avel_sword::{Error, Sword};
use serde_json::json;

const PAGE: &str = "<h1>{{ title }}</h1>@fragment('card')<b>{{ name }}</b>@endfragment!";

fn data() -> serde_json::Value {
    json!({"title": "T", "name": "<N>"})
}

#[test]
fn a_fragment_prints_in_place_and_can_be_rendered_alone() {
    let engine = Sword::default();
    assert_eq!(
        engine.render_source("page", PAGE, &data()).unwrap(),
        "<h1>T</h1><b>&lt;N&gt;</b>!"
    );
    assert_eq!(
        engine
            .render_source_fragment("page", PAGE, "card", &data())
            .unwrap(),
        "<b>&lt;N&gt;</b>"
    );
}

#[test]
fn a_fragment_that_never_rendered_is_a_typed_error() {
    let engine = Sword::default();
    for (source, fragment) in [
        (PAGE, "other"),
        ("@if(false)@fragment('card')x@endfragment@endif", "card"),
    ] {
        let error = engine
            .render_source_fragment("page", source, fragment, &data())
            .unwrap_err();
        assert!(
            matches!(&error, Error::FragmentNotFound { template, fragment: f } if template == "page" && f == fragment),
            "{error:?}"
        );
        assert!(error.to_string().contains("was not rendered"), "{error}");
    }
}

#[test]
fn the_whole_template_runs_so_errors_elsewhere_still_fail_the_request() {
    let error = Sword::default()
        .render_source_fragment(
            "page",
            "{{ missing }}@fragment('card')x@endfragment",
            "card",
            &data(),
        )
        .unwrap_err();
    assert!(matches!(error, Error::Render { .. }), "{error:?}");
}

#[test]
fn fragments_nest_and_repeats_keep_the_last_capture() {
    let engine = Sword::default();
    let source = "@fragment('a')[@fragment('b')x@endfragment]@endfragment@foreach(items as item)@fragment('r'){{ item }}@endfragment@endforeach";
    let data = json!({"items": [1, 2, 3]});
    assert_eq!(
        engine
            .render_source_fragment("p", source, "a", &data)
            .unwrap(),
        "[x]"
    );
    assert_eq!(
        engine
            .render_source_fragment("p", source, "b", &data)
            .unwrap(),
        "x"
    );
    assert_eq!(
        engine
            .render_source_fragment("p", source, "r", &data)
            .unwrap(),
        "3"
    );
}

#[test]
fn a_fragment_inside_a_layout_section_is_reachable_through_a_file_view() {
    let engine = Sword::new(
        rust_avel_sword::Config::builder()
            .roots(vec![
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/blade/sword"),
            ])
            .build()
            .unwrap(),
    );
    let data = json!({"items": ["x"], "name": "n"});
    assert_eq!(
        engine.render_fragment("fragments", "list", &data).unwrap(),
        "<li>x</li>\n"
    );
    assert!(matches!(
        engine.render_fragment("fragments", "absent", &data),
        Err(Error::FragmentNotFound { .. })
    ));
    assert!(matches!(
        engine.render_fragment("missing-view", "list", &data),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn malformed_fragment_directives_are_rejected() {
    for (source, expected) in [
        (
            "@fragment(card)x@endfragment",
            "expected a quoted fragment name",
        ),
        ("@fragment('a b')x@endfragment", "invalid fragment name"),
        ("@fragment('')x@endfragment", "invalid fragment name"),
        ("@endfragment", "unexpected @endfragment"),
        ("@fragment('a')x", "unclosed directive"),
        (
            "@fragment('a')x@endif",
            "unexpected or incomplete closing directive",
        ),
        (
            "@section('a')@endfragment@endsection",
            "unexpected @endfragment",
        ),
    ] {
        let error = Sword::default()
            .render_source("page", source, &json!({}))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{source}: {error}");
    }
}

#[test]
fn fragment_without_an_argument_list_is_plain_text() {
    assert_eq!(
        Sword::default()
            .render_source("p", "me@fragment.dev @fragment", &json!({}))
            .unwrap(),
        "me@fragment.dev @fragment"
    );
}

#[test]
fn concurrent_renders_keep_their_own_fragments() {
    let engine = std::sync::Arc::new(Sword::default());
    let threads: Vec<_> = (0..12)
        .map(|i| {
            let engine = std::sync::Arc::clone(&engine);
            std::thread::spawn(move || {
                let output = engine
                    .render_source_fragment(
                        "p",
                        "@fragment('f'){{ n }}@endfragment",
                        "f",
                        &json!({"n": i}),
                    )
                    .unwrap();
                assert_eq!(output, i.to_string());
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}
